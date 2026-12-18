use std::collections::{HashMap, HashSet};

use indexmap::IndexMap;

use crate::ast::{BinaryOp, ErrorCode, Expr, ParseError, Program, UnaryOp};
use crate::functions::{compare_values, is_builtin_action, values_equal};
use crate::parser::{analyze_references_for_entry, collect_referenced_state_vars};
use crate::registry::ComponentRegistry;
use crate::runtime::EvalResult;
use crate::runtime::store::{StateStore, ToolProvider};
use crate::validation::{LibrarySchema, schema_error, statement_has_unresolved_root};
use crate::value::{ActionPlan, ActionStep, ElementNode, LazyActionExprs, StateBinding, Value};

/// Maximum evaluation recursion depth before halting with a structured `RuntimeError`.
pub const MAX_EVAL_DEPTH: usize = 128;
/// Maximum cumulative materialized nodes/values per evaluation pass (prevents DAG OOM).
pub const MAX_EVAL_NODES: usize = 10_000;
/// Maximum expression evaluation steps per evaluation pass (prevents CPU DoS / `@Each` blowup).
pub const MAX_EVAL_STEPS: usize = 100_000;
/// Maximum byte size allowed for any single string produced during evaluation (1 MiB).
pub const MAX_EVAL_STRING_BYTES: usize = 1024 * 1024;
/// Maximum number of action steps flattened into a single composite `Action([...])`.
pub const MAX_ACTION_STEPS: usize = 256;

/// Unified evaluation policy controlling strict JSON Schema validation vs permissive GPUI rendering.
#[derive(Clone, Copy)]
pub struct EvalPolicy<'a> {
    pub schema: Option<&'a LibrarySchema>,
}

impl<'a> EvalPolicy<'a> {
    pub fn permissive() -> Self {
        Self { schema: None }
    }

    pub fn strict(schema: &'a LibrarySchema) -> Self {
        Self {
            schema: Some(schema),
        }
    }

    pub fn is_strict(&self) -> bool {
        self.schema.is_some()
    }
}

pub(crate) fn evaluate_internal(
    program: &Program,
    registry: &ComponentRegistry,
    policy: EvalPolicy<'_>,
    store: &mut StateStore,
    tools: &ToolProvider,
    run_queries: bool,
) -> EvalResult {
    // 1. Evaluate declared `$state` defaults + auto-declare referenced `$vars` as `null`.
    let mut declared_defaults = IndexMap::new();
    {
        let mut ctx = EvalCtx::new(program, registry, policy, store);
        for (name, expr) in &program.state_declarations {
            let val = ctx.eval_expr(expr, false);
            declared_defaults.insert(name.clone(), val);
        }
        for referenced in collect_referenced_state_vars(program) {
            declared_defaults.entry(referenced).or_insert(Value::Null);
        }
    }
    store.sync_defaults(declared_defaults);

    // 2. Execute registered `Query` tools when `run_queries` is enabled and args changed.
    if run_queries {
        let mut fresh_queries: Vec<(String, IndexMap<String, Value>, Value)> = Vec::new();
        {
            let mut ctx = EvalCtx::new(program, registry, policy, store);
            for (id, q) in &program.queries {
                if let Value::String(tool_name) = ctx.eval_expr(&q.tool_name, false) {
                    let args_val = ctx.eval_expr(&q.args, false);
                    let args_map = match args_val {
                        Value::Object(m) => m,
                        _ => IndexMap::new(),
                    };
                    let needs_run = store.query_last_args.get(id) != Some(&args_map);
                    if needs_run && let Some(Ok(res)) = tools.call(&tool_name, &args_map) {
                        fresh_queries.push((id.clone(), args_map, res));
                    }
                }
            }
        }
        for (id, args_map, val) in fresh_queries {
            store.query_last_args.insert(id.clone(), args_map);
            store.set_query_result(&id, val);
        }
    }

    // 3. Resolve entry point per OpenUI Lang 1.0 Entry Statement rules.
    let mut errors = Vec::new();
    let root_comp = policy
        .schema
        .map(|s| s.root.as_str())
        .unwrap_or_else(|| registry.root_component());

    let entry_id = if program.statements.contains_key("root") {
        Some("root".to_string())
    } else {
        let fallback = program.statements.iter().find_map(|(id, s)| {
            matches!(&s.expr, Expr::ComponentCall { name, .. } if name == root_comp)
                .then(|| id.clone())
        });
        if let Some(found) = fallback {
            errors.push(ParseError::simple(
                ErrorCode::NoRoot,
                format!(
                    "Missing `root` statement; falling back to first `{root_comp}` statement `{found}`"
                ),
                Some(found.clone()),
                program.statements.get(&found).map(|s| s.line),
            ));
            Some(found)
        } else {
            if !program.statements.is_empty() {
                errors.push(ParseError::simple(
                    ErrorCode::NoRoot,
                    "No `root` statement found",
                    None,
                    None,
                ));
            }
            None
        }
    };

    let (mut unresolved, orphaned) = analyze_references_for_entry(program, entry_id.as_deref());

    let Some(entry) = entry_id else {
        return EvalResult {
            root: None,
            entry_statement: None,
            errors,
            unresolved,
            orphaned,
            component_count: 0,
        };
    };

    let mut ctx = EvalCtx::new(program, registry, policy, store);
    ctx.errors = errors;
    ctx.current_stmt = Some(entry.clone());

    let val = ctx.eval_statement(&entry);
    for cyc in ctx.cycle_refs {
        if !unresolved.contains(&cyc) {
            unresolved.push(cyc);
        }
    }

    let root = match val {
        Value::Element(el) => Some(el),
        Value::Null => {
            if !ctx.budget_exceeded && entry == "root" && statement_has_unresolved_root(program) {
                ctx.errors.push(ParseError::simple(
                    ErrorCode::NoRoot,
                    "Entry statement `root` references an unresolved identifier",
                    Some("root".into()),
                    program.statements.get("root").map(|s| s.line),
                ));
            }
            None
        }
        _ => {
            let code = if policy.is_strict() {
                ErrorCode::NoRoot
            } else {
                ErrorCode::RootNotComponent
            };
            ctx.errors.push(ParseError::simple(
                code,
                format!("Entry statement `{entry}` did not evaluate to a component"),
                Some(entry.clone()),
                program.statements.get(&entry).map(|s| s.line),
            ));
            None
        }
    };

    let component_count = root.as_ref().map(ElementNode::count_elements).unwrap_or(0);

    EvalResult {
        root,
        entry_statement: Some(entry),
        errors: ctx.errors,
        unresolved,
        orphaned,
        component_count,
    }
}

pub(crate) struct EvalCtx<'a> {
    pub(super) program: &'a Program,
    pub(super) registry: &'a ComponentRegistry,
    policy: EvalPolicy<'a>,
    store: &'a StateStore,
    visiting: HashSet<String>,
    /// Per-statement memoization storing `(evaluated_value, materialized_node_weight)` for pure refs.
    memo: HashMap<String, (Value, usize)>,
    pub(crate) loop_scope: HashMap<String, Value>,
    pub(super) errors: Vec<ParseError>,
    cycle_refs: Vec<String>,
    pub(super) current_stmt: Option<String>,
    depth: usize,
    steps: usize,
    nodes_materialized: usize,
    budget_exceeded: bool,
}

impl<'a> EvalCtx<'a> {
    pub(crate) fn new(
        program: &'a Program,
        registry: &'a ComponentRegistry,
        policy: EvalPolicy<'a>,
        store: &'a StateStore,
    ) -> Self {
        Self {
            program,
            registry,
            policy,
            store,
            visiting: HashSet::new(),
            memo: HashMap::new(),
            loop_scope: HashMap::new(),
            errors: Vec::new(),
            cycle_refs: Vec::new(),
            current_stmt: None,
            depth: 0,
            steps: 0,
            nodes_materialized: 0,
            budget_exceeded: false,
        }
    }

    fn record_budget_exceeded(&mut self, msg: String) {
        if !self.budget_exceeded {
            self.budget_exceeded = true;
            self.errors.push(
                ParseError::simple(
                    ErrorCode::RuntimeError,
                    msg,
                    self.current_stmt.clone(),
                    None,
                )
                .with_source("runtime"),
            );
        }
    }

    fn charge_step(&mut self) -> bool {
        if self.budget_exceeded {
            return false;
        }
        self.steps += 1;
        if self.steps > MAX_EVAL_STEPS {
            self.record_budget_exceeded(format!(
                "Evaluation step budget ({MAX_EVAL_STEPS}) exceeded"
            ));
            return false;
        }
        true
    }

    fn charge_nodes(&mut self, count: usize) -> bool {
        if self.budget_exceeded {
            return false;
        }
        self.nodes_materialized = self.nodes_materialized.saturating_add(count);
        if self.nodes_materialized > MAX_EVAL_NODES {
            self.record_budget_exceeded(format!(
                "Evaluation node budget ({MAX_EVAL_NODES}) exceeded (possible DAG amplification)"
            ));
            return false;
        }
        true
    }

    pub(crate) fn eval_statement(&mut self, id: &str) -> Value {
        if self.budget_exceeded {
            return Value::Null;
        }
        if self.depth >= MAX_EVAL_DEPTH {
            self.record_budget_exceeded(format!(
                "Maximum evaluation recursion depth ({MAX_EVAL_DEPTH}) exceeded at `{id}`"
            ));
            return Value::Null;
        }

        if let Some(q) = self.program.queries.get(id) {
            if let Some(cached) = self.store.query_result(id) {
                return cached.clone();
            }
            if let Some(defaults) = &q.defaults {
                return self.eval_expr(defaults, false);
            }
            return Value::Null;
        }
        if self.program.mutations.contains_key(id) {
            return self.store.mutation_status(id);
        }

        // Fast-path DAG memoization when outside `@Each` loop scopes.
        // Check the node budget BEFORE cloning so oversized DAG subtrees are never duplicated.
        if self.loop_scope.is_empty()
            && let Some((_, weight)) = self.memo.get(id)
        {
            let weight = *weight;
            if !self.charge_nodes(weight) {
                return Value::Null;
            }
            if let Some((cached, _)) = self.memo.get(id) {
                return cached.clone();
            }
        }

        let Some(stmt) = self.program.statements.get(id) else {
            return Value::Null;
        };

        if !self.visiting.insert(id.to_string()) {
            self.cycle_refs.push(id.to_string());
            if !self.policy.is_strict() {
                self.errors.push(ParseError::simple(
                    ErrorCode::CycleDetected,
                    format!("Reference cycle detected involving `{id}`"),
                    Some(id.to_string()),
                    Some(stmt.line),
                ));
            }
            return Value::Null;
        }

        self.depth += 1;
        let nodes_before = self.nodes_materialized;
        let errors_before = self.errors.len();
        let cycles_before = self.cycle_refs.len();
        let prev_stmt = self.current_stmt.replace(id.to_string());

        let mut val = self.eval_expr(&stmt.expr, false);

        self.current_stmt = prev_stmt;
        self.depth = self.depth.saturating_sub(1);
        self.visiting.remove(id);

        if let Value::Element(ref mut el) = val {
            el.id = Some(id.to_string());
            el.partial = el.partial || stmt.incomplete;
        }

        // Memoize pure, cycle-free, error-free statements so DAG re-references are O(1)
        // while charging the exact materialized subtree weight on every reuse.
        if self.loop_scope.is_empty()
            && !self.budget_exceeded
            && self.errors.len() == errors_before
            && self.cycle_refs.len() == cycles_before
        {
            let weight = value_weight(&val, MAX_EVAL_NODES + 1).max(1);
            if weight > MAX_EVAL_NODES {
                self.record_budget_exceeded(format!(
                    "Evaluation node budget ({MAX_EVAL_NODES}) exceeded at `{id}`"
                ));
                return Value::Null;
            }
            let _ = nodes_before;
            self.memo.insert(id.to_string(), (val.clone(), weight));
        }

        val
    }

    pub(crate) fn eval_expr(&mut self, expr: &Expr, as_reactive_binding: bool) -> Value {
        if !self.charge_step() {
            return Value::Null;
        }
        if self.depth >= MAX_EVAL_DEPTH {
            self.record_budget_exceeded(format!(
                "Maximum expression evaluation depth ({MAX_EVAL_DEPTH}) exceeded"
            ));
            return Value::Null;
        }

        self.depth += 1;
        let out = match expr {
            Expr::Null => Value::Null,
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Number(n) => Value::Number(*n),
            Expr::String(s) => Value::String(s.clone()),
            Expr::Array(items) => {
                let mut evaluated = Vec::with_capacity(items.len());
                for item in items {
                    if !self.charge_nodes(1) {
                        break;
                    }
                    evaluated.push(self.eval_expr(item, false));
                }
                Value::Array(evaluated)
            }
            Expr::Object(entries) => {
                let mut map = IndexMap::with_capacity(entries.len());
                for (k, v) in entries {
                    if !self.charge_nodes(1) {
                        break;
                    }
                    map.insert(k.clone(), self.eval_expr(v, false));
                }
                Value::Object(map)
            }
            Expr::StateRef(name) => {
                let full_key = format!("${name}");
                if self.program.queries.contains_key(&full_key)
                    || self.program.mutations.contains_key(&full_key)
                {
                    self.eval_statement(&full_key)
                } else {
                    let current = self.store.get(name).cloned().unwrap_or(Value::Null);
                    if as_reactive_binding {
                        Value::StateBinding(StateBinding {
                            name: name.clone(),
                            value: Box::new(current),
                        })
                    } else {
                        current
                    }
                }
            }
            Expr::Ref(name) => {
                if let Some(loop_val) = self.loop_scope.get(name) {
                    loop_val.clone()
                } else if self.program.statements.contains_key(name) {
                    self.eval_statement(name)
                } else {
                    Value::Null
                }
            }
            Expr::Member { object, field } => {
                let base = self.eval_expr(object, false);
                eval_member(&base, field)
            }
            Expr::Index { object, index } => {
                let base = self.eval_expr(object, false);
                let idx = self.eval_expr(index, false);
                eval_index(&base, &idx)
            }
            Expr::Unary { op, operand } => {
                let val = self.eval_expr(operand, false);
                match op {
                    UnaryOp::Not => Value::Bool(!val.is_truthy()),
                    UnaryOp::Neg => Value::Number(-coerce_number(&val)),
                }
            }
            Expr::Binary { op, left, right } => self.eval_binary(*op, left, right),
            Expr::Ternary {
                condition,
                then_branch,
                else_branch,
            } => {
                let cond = self.eval_expr(condition, false).is_truthy();
                if cond {
                    self.eval_expr(then_branch, as_reactive_binding)
                } else {
                    self.eval_expr(else_branch, as_reactive_binding)
                }
            }
            Expr::ComponentCall { name, args } => self.eval_component_call(name, args),
            Expr::AtCall { name, args } => self.eval_at_call(name, args),
        };
        self.depth = self.depth.saturating_sub(1);
        out
    }

    fn eval_binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr) -> Value {
        if op == BinaryOp::And {
            let l = self.eval_expr(left, false);
            return if !l.is_truthy() {
                l
            } else {
                self.eval_expr(right, false)
            };
        }
        if op == BinaryOp::Or {
            let l = self.eval_expr(left, false);
            return if l.is_truthy() {
                l
            } else {
                self.eval_expr(right, false)
            };
        }

        let l = self.eval_expr(left, false);
        let r = self.eval_expr(right, false);

        match op {
            BinaryOp::Add => {
                if matches!(l.unwrap_binding(), Value::String(_))
                    || matches!(r.unwrap_binding(), Value::String(_))
                {
                    let ls = l.to_display_string();
                    let rs = r.to_display_string();
                    let total_len = ls.len().saturating_add(rs.len());
                    if total_len > MAX_EVAL_STRING_BYTES {
                        self.record_budget_exceeded(format!(
                            "String byte budget ({MAX_EVAL_STRING_BYTES} bytes) exceeded during concatenation"
                        ));
                        return Value::Null;
                    }
                    if !self.charge_nodes(1 + total_len / 64) {
                        return Value::Null;
                    }
                    let mut out = String::with_capacity(total_len);
                    out.push_str(&ls);
                    out.push_str(&rs);
                    Value::String(out)
                } else {
                    Value::Number(coerce_number(&l) + coerce_number(&r))
                }
            }
            BinaryOp::Sub => Value::Number(coerce_number(&l) - coerce_number(&r)),
            BinaryOp::Mul => Value::Number(coerce_number(&l) * coerce_number(&r)),
            BinaryOp::Div => {
                let denom = coerce_number(&r);
                if denom == 0.0 {
                    Value::Number(0.0)
                } else {
                    Value::Number(coerce_number(&l) / denom)
                }
            }
            BinaryOp::Mod => {
                let denom = coerce_number(&r);
                if denom == 0.0 {
                    Value::Number(0.0)
                } else {
                    Value::Number(coerce_number(&l) % denom)
                }
            }
            BinaryOp::Eq => Value::Bool(values_equal(&l, &r)),
            BinaryOp::Neq => Value::Bool(!values_equal(&l, &r)),
            BinaryOp::Lt => Value::Bool(compare_values(&l, &r).is_lt()),
            BinaryOp::Lte => Value::Bool(compare_values(&l, &r).is_le()),
            BinaryOp::Gt => Value::Bool(compare_values(&l, &r).is_gt()),
            BinaryOp::Gte => Value::Bool(compare_values(&l, &r).is_ge()),
            BinaryOp::And | BinaryOp::Or => unreachable!(),
        }
    }

    fn eval_component_call(&mut self, name: &str, args: &[Expr]) -> Value {
        if !self.charge_nodes(1) {
            return Value::Null;
        }
        if name == "Query" || name == "Mutation" {
            return Value::Null;
        }

        if name == "Action" {
            let mut steps = Vec::new();
            let list = match args.first() {
                Some(Expr::Array(items)) => items.as_slice(),
                _ => args,
            };
            for item in list {
                if self.budget_exceeded {
                    return Value::Null;
                }
                if let Value::Action(sub) = self.eval_expr(item, false) {
                    let next_len = steps.len().saturating_add(sub.steps.len());
                    if next_len > MAX_ACTION_STEPS {
                        self.record_budget_exceeded(format!(
                            "Composite Action step budget ({MAX_ACTION_STEPS}) exceeded"
                        ));
                        return Value::Null;
                    }
                    if !self.charge_nodes(sub.steps.len()) {
                        return Value::Null;
                    }
                    steps.extend(sub.steps);
                }
            }
            return Value::Action(ActionPlan { steps });
        }

        if let Some(lib) = self.policy.schema {
            return self.eval_component_strict(name, args, lib);
        }

        let schema = self.registry.schema(name);
        let mut props = IndexMap::new();

        for (idx, arg_expr) in args.iter().enumerate() {
            if self.budget_exceeded {
                return Value::Null;
            }
            let prop_schema = schema.and_then(|s| s.props.get(idx));
            let is_reactive = prop_schema.map(|p| p.reactive).unwrap_or(false);
            let evaluated = self.eval_expr(arg_expr, is_reactive);

            if let Some(ps) = prop_schema {
                if !evaluated.is_null() {
                    props.insert(ps.name.clone(), evaluated);
                } else if let Some(default_val) = &ps.default {
                    props.insert(ps.name.clone(), default_val.clone());
                }
            } else if !evaluated.is_null() {
                props.insert(format!("arg{idx}"), evaluated);
            }
        }

        if let Some(s) = schema {
            for ps in s.props.iter().skip(args.len()) {
                if let Some(default_val) = &ps.default {
                    props.insert(ps.name.clone(), default_val.clone());
                }
            }
        }

        Value::Element(ElementNode {
            component: name.to_string(),
            id: None,
            props,
            partial: false,
        })
    }

    fn eval_at_call(&mut self, name: &str, args: &[Expr]) -> Value {
        if name == "Each" {
            if args.len() < 3 {
                return Value::Array(Vec::new());
            }
            let array_val = self.eval_expr(&args[0], false);
            let var_name = match self.eval_expr(&args[1], false) {
                Value::String(s) => s,
                _ => return Value::Array(Vec::new()),
            };
            let Value::Array(items) = array_val else {
                return Value::Array(Vec::new());
            };
            let prev = self.loop_scope.get(&var_name).cloned();
            let mut results = Vec::with_capacity(items.len());
            for item in items {
                if !self.charge_step() {
                    break;
                }
                self.loop_scope.insert(var_name.clone(), item);
                results.push(self.eval_expr(&args[2], false));
            }
            if let Some(old) = prev {
                self.loop_scope.insert(var_name, old);
            } else {
                self.loop_scope.remove(&var_name);
            }
            return Value::Array(results);
        }

        if is_builtin_action(name) {
            return self.eval_builtin_action(name, args);
        }

        if let Some(lib) = self.policy.schema {
            return self.eval_strict_at_call(name, args, lib);
        }

        if self.registry.functions().has(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            return self.invoke_function(name, &eval_args);
        }

        if let Some(action_schema) = self.registry.action_schema(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            let mut params = IndexMap::new();
            for (idx, p) in action_schema.params.iter().enumerate() {
                if let Some(v) = eval_args.get(idx) {
                    if !v.is_null() {
                        params.insert(p.name.clone(), v.clone());
                    } else if let Some(def) = &p.default {
                        params.insert(p.name.clone(), def.clone());
                    }
                } else if let Some(def) = &p.default {
                    params.insert(p.name.clone(), def.clone());
                }
            }
            return Value::Action(ActionPlan {
                steps: vec![ActionStep::Custom {
                    name: name.to_string(),
                    params,
                    raw_args: eval_args,
                    lazy: Some(self.capture_lazy_exprs(args)),
                }],
            });
        }

        self.errors.push(ParseError::simple(
            ErrorCode::UnknownFunction,
            format!("Unknown function or action `@{name}`"),
            self.current_stmt.clone(),
            None,
        ));
        Value::Null
    }

    pub(super) fn invoke_function(&mut self, name: &str, eval_args: &[Value]) -> Value {
        match self.registry.functions().call(name, eval_args) {
            Some(Ok(v)) => v,
            Some(Err(err)) => {
                self.errors.push(schema_error(
                    ErrorCode::RuntimeError,
                    format!("@{name} threw: {err}"),
                    self.current_stmt.clone(),
                    None,
                    None,
                ));
                Value::Null
            }
            None => Value::Null,
        }
    }

    pub(super) fn capture_lazy_exprs(&self, args: &[Expr]) -> LazyActionExprs {
        let mut scope = IndexMap::new();
        for (k, v) in &self.loop_scope {
            scope.insert(k.clone(), v.clone());
        }
        LazyActionExprs {
            args: args.to_vec(),
            loop_scope: scope,
        }
    }

    fn eval_builtin_action(&mut self, name: &str, args: &[Expr]) -> Value {
        let lazy = Some(self.capture_lazy_exprs(args));
        let step = match name {
            "ToAssistant" => {
                let message = args
                    .first()
                    .map(|a| self.eval_expr(a, false).to_display_string())
                    .unwrap_or_default();
                let context = args.get(1).map(|a| self.eval_expr(a, false));
                ActionStep::ToAssistant {
                    message,
                    context,
                    lazy,
                }
            }
            "OpenUrl" => {
                let url = args
                    .first()
                    .map(|a| self.eval_expr(a, false).to_display_string())
                    .unwrap_or_default();
                ActionStep::OpenUrl { url, lazy }
            }
            "Set" | "SetState" => {
                let target = match args.first() {
                    Some(Expr::StateRef(var)) => var.clone(),
                    Some(Expr::String(var)) => var.trim_start_matches('$').to_string(),
                    Some(Expr::Ref(var)) => var.clone(),
                    _ => return Value::Action(ActionPlan::default()),
                };
                let value = args
                    .get(1)
                    .map(|a| self.eval_expr(a, false))
                    .unwrap_or(Value::Null);
                ActionStep::SetState {
                    target,
                    value,
                    lazy,
                }
            }
            "Reset" => {
                let targets = args
                    .iter()
                    .filter_map(|a| match a {
                        Expr::StateRef(var) => Some(var.clone()),
                        Expr::String(var) => Some(var.trim_start_matches('$').to_string()),
                        Expr::Ref(var) => Some(var.clone()),
                        _ => None,
                    })
                    .collect();
                ActionStep::ResetState { targets }
            }
            "Run" => {
                let statement_id = match args.first() {
                    Some(Expr::Ref(id)) => id.clone(),
                    Some(Expr::StateRef(id)) => format!("${id}"),
                    Some(Expr::String(id)) => id.clone(),
                    _ => return Value::Action(ActionPlan::default()),
                };
                ActionStep::Run { statement_id }
            }
            _ => return Value::Null,
        };
        Value::Action(ActionPlan { steps: vec![step] })
    }
}

fn value_weight(val: &Value, cap: usize) -> usize {
    fn walk(v: &Value, acc: &mut usize, cap: usize) {
        if *acc >= cap {
            return;
        }
        *acc += 1;
        match v {
            Value::Array(items) => {
                for item in items {
                    walk(item, acc, cap);
                    if *acc >= cap {
                        return;
                    }
                }
            }
            Value::Object(map) => {
                for item in map.values() {
                    walk(item, acc, cap);
                    if *acc >= cap {
                        return;
                    }
                }
            }
            Value::Element(el) => {
                for item in el.props.values() {
                    walk(item, acc, cap);
                    if *acc >= cap {
                        return;
                    }
                }
            }
            Value::String(s) => {
                *acc = acc.saturating_add(s.len() / 64).min(cap);
            }
            Value::Action(plan) => {
                *acc = acc.saturating_add(plan.steps.len()).min(cap);
                for step in &plan.steps {
                    if *acc >= cap {
                        return;
                    }
                    match step {
                        ActionStep::ToAssistant {
                            message, context, ..
                        } => {
                            *acc = acc.saturating_add(message.len() / 64).min(cap);
                            if let Some(ctx) = context {
                                walk(ctx, acc, cap);
                            }
                        }
                        ActionStep::SetState { value, .. } => walk(value, acc, cap),
                        ActionStep::Custom { raw_args, .. } => {
                            for arg in raw_args {
                                walk(arg, acc, cap);
                                if *acc >= cap {
                                    return;
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            Value::StateBinding(b) => walk(&b.value, acc, cap),
            _ => {}
        }
    }
    let mut acc = 0;
    walk(val, &mut acc, cap);
    acc
}

fn coerce_number(val: &Value) -> f64 {
    match val.unwrap_binding() {
        Value::Number(n) if n.is_finite() => *n,
        Value::Bool(true) => 1.0,
        Value::Bool(false) | Value::Null => 0.0,
        Value::String(s) => s
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|n| n.is_finite())
            .unwrap_or(0.0),
        _ => 0.0,
    }
}

fn eval_member(base: &Value, field: &str) -> Value {
    match base.unwrap_binding() {
        Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
        Value::Array(items) => {
            if field == "length" {
                return Value::Number(items.len() as f64);
            }
            let plucked: Vec<Value> = items
                .iter()
                .map(|item| match item {
                    Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
                    Value::Array(sub) => field
                        .parse::<usize>()
                        .ok()
                        .and_then(|i| sub.get(i).cloned())
                        .unwrap_or(Value::Null),
                    _ => Value::Null,
                })
                .collect();
            Value::Array(plucked)
        }
        Value::String(s) if field == "length" => Value::Number(s.chars().count() as f64),
        _ => Value::Null,
    }
}

fn eval_index(base: &Value, idx: &Value) -> Value {
    if idx.is_null() {
        return Value::Null;
    }
    match base.unwrap_binding() {
        Value::Array(items) => idx
            .as_f64()
            .filter(|n| *n >= 0.0)
            .and_then(|n| items.get(n as usize).cloned())
            .unwrap_or(Value::Null),
        Value::Object(map) => {
            let key = idx.to_display_string();
            map.get(&key).cloned().unwrap_or(Value::Null)
        }
        _ => Value::Null,
    }
}
