use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use indexmap::IndexMap;

use crate::ast::{BinaryOp, ErrorCode, Expr, ParseError, Program, UnaryOp};
use crate::functions::{compare_values, is_builtin_action, values_equal};
use crate::registry::ComponentRegistry;
use crate::value::{
    ActionEvent, ActionPlan, ActionStep, ElementNode, StateBinding, Value, ValueSnapshot,
};

/// Synchronous tool handler for `Query(...)` and `Mutation(...)` statements.
pub type ToolFn = Arc<dyn Fn(&IndexMap<String, Value>) -> Result<Value, String> + Send + Sync>;

/// Tool provider map supplying host data to OpenUI Lang `Query` and `Mutation` statements.
#[derive(Clone, Default)]
pub struct ToolProvider {
    tools: HashMap<String, ToolFn>,
}

impl ToolProvider {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register<F>(&mut self, name: impl Into<String>, handler: F)
    where
        F: Fn(&IndexMap<String, Value>) -> Result<Value, String> + Send + Sync + 'static,
    {
        self.tools.insert(name.into(), Arc::new(handler));
    }

    pub fn call(
        &self,
        name: &str,
        args: &IndexMap<String, Value>,
    ) -> Option<Result<Value, String>> {
        self.tools.get(name).map(|f| f(args))
    }
}

/// Reactive state store backing `$variables`, declared defaults, and form field state.
#[derive(Debug, Clone, Default)]
pub struct StateStore {
    defaults: IndexMap<String, Value>,
    values: IndexMap<String, Value>,
    /// Keys explicitly modified by user interaction or `@Set`, preserved across streaming re-parses.
    user_modified: HashSet<String>,
    /// Form field values grouped by form name (or `"__page__"` for top-level inputs).
    form_values: IndexMap<String, IndexMap<String, Value>>,
    /// Cached `Query` outputs keyed by statement id.
    query_cache: HashMap<String, Value>,
    /// Mutation status snapshots keyed by statement id.
    mutation_status: HashMap<String, Value>,
}

impl StateStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sync declared defaults from the latest parse pass.
    /// While streaming, partial `$var` declarations converge to their final default until
    /// explicitly modified by the user via `set()`.
    pub fn sync_defaults(&mut self, declared: IndexMap<String, Value>) {
        for (k, default_val) in declared {
            self.defaults.insert(k.clone(), default_val.clone());
            if !self.user_modified.contains(&k) {
                self.values.insert(k, default_val);
            }
        }
    }

    pub fn get(&self, name: &str) -> Option<&Value> {
        let key = name.trim_start_matches('$');
        self.values.get(key)
    }

    pub fn set(&mut self, name: &str, value: Value) {
        let key = name.trim_start_matches('$').to_string();
        self.user_modified.insert(key.clone());
        self.values.insert(key, value);
    }

    pub fn reset(&mut self, name: &str) {
        let key = name.trim_start_matches('$');
        self.user_modified.remove(key);
        if let Some(default_val) = self.defaults.get(key).cloned() {
            self.values.insert(key.to_string(), default_val);
        } else {
            self.values.shift_remove(key);
        }
    }

    pub fn reset_all(&mut self) {
        self.user_modified.clear();
        self.values = self.defaults.clone();
        self.form_values.clear();
    }

    pub fn clear(&mut self) {
        self.defaults.clear();
        self.values.clear();
        self.user_modified.clear();
        self.form_values.clear();
        self.query_cache.clear();
        self.mutation_status.clear();
    }

    pub fn set_form_field(&mut self, form: Option<&str>, field: &str, value: Value) {
        let form_key = form.unwrap_or("__page__").to_string();
        self.form_values
            .entry(form_key)
            .or_default()
            .insert(field.to_string(), value);
    }

    pub fn form_snapshot(&self, form: Option<&str>) -> IndexMap<String, Value> {
        let mut out = self.values.clone();
        let form_key = form.unwrap_or("__page__");
        if let Some(fields) = self.form_values.get(form_key) {
            for (k, v) in fields {
                out.insert(k.clone(), v.clone());
            }
        }
        out
    }

    pub fn all_state(&self) -> &IndexMap<String, Value> {
        &self.values
    }

    pub fn set_query_result(&mut self, statement_id: &str, value: Value) {
        self.query_cache.insert(statement_id.to_string(), value);
    }

    pub fn query_result(&self, statement_id: &str) -> Option<&Value> {
        self.query_cache.get(statement_id)
    }

    pub fn set_mutation_status(
        &mut self,
        statement_id: &str,
        status: &str,
        data: Value,
        error: Option<String>,
    ) {
        let mut obj = IndexMap::new();
        obj.insert("status".into(), Value::String(status.into()));
        obj.insert("data".into(), data);
        obj.insert(
            "error".into(),
            error.map(Value::String).unwrap_or(Value::Null),
        );
        self.mutation_status
            .insert(statement_id.to_string(), Value::Object(obj));
    }

    pub fn mutation_status(&self, statement_id: &str) -> Value {
        if let Some(v) = self.mutation_status.get(statement_id) {
            return v.clone();
        }
        let mut obj = IndexMap::new();
        obj.insert("status".into(), Value::String("idle".into()));
        obj.insert("data".into(), Value::Null);
        obj.insert("error".into(), Value::Null);
        Value::Object(obj)
    }
}

/// Result of evaluating a parsed OpenUI Lang 1.0 program against the current state & registry.
#[derive(Debug, Clone, Default)]
pub struct EvalResult {
    pub root: Option<ElementNode>,
    pub entry_statement: Option<String>,
    pub errors: Vec<ParseError>,
    pub component_count: usize,
}

/// Evaluate a parsed `Program` into an `ElementNode` tree ready for native GPUI rendering.
pub fn evaluate_program(
    program: &Program,
    registry: &ComponentRegistry,
    store: &mut StateStore,
    tools: &ToolProvider,
) -> EvalResult {
    // 1. Evaluate declared `$state` defaults first (only initializing unset keys).
    let mut declared_defaults = IndexMap::new();
    {
        let mut ctx = EvalCtx {
            program,
            registry,
            store,
            visiting: HashSet::new(),
            loop_scope: HashMap::new(),
            errors: Vec::new(),
        };
        for (name, expr) in &program.state_declarations {
            let val = ctx.eval_expr(expr, false);
            declared_defaults.insert(name.clone(), val);
        }
    }
    store.sync_defaults(declared_defaults);

    // 2. Execute registered `Query` tools synchronously if a tool handler is registered.
    let mut fresh_queries: Vec<(String, Value)> = Vec::new();
    {
        let mut ctx = EvalCtx {
            program,
            registry,
            store,
            visiting: HashSet::new(),
            loop_scope: HashMap::new(),
            errors: Vec::new(),
        };
        for (id, q) in &program.queries {
            if let Value::String(tool_name) = ctx.eval_expr(&q.tool_name, false) {
                let args_val = ctx.eval_expr(&q.args, false);
                let args_map = match args_val {
                    Value::Object(m) => m,
                    _ => IndexMap::new(),
                };
                if let Some(Ok(res)) = tools.call(&tool_name, &args_map) {
                    fresh_queries.push((id.clone(), res));
                }
            }
        }
    }
    for (id, val) in fresh_queries {
        store.set_query_result(&id, val);
    }

    // 3. Resolve entry point per OpenUI Lang 1.0 Entry Statement rules:
    //    - Primary: statement named `root`.
    //    - Fallback: first statement that calls the library's root component (with `no-root` warning).
    let mut errors = Vec::new();
    let entry_id = if program.statements.contains_key("root") {
        Some("root".to_string())
    } else {
        let root_comp = registry.root_component();
        let fallback = program.order.iter().find(|id| {
            program.statements.get(*id).is_some_and(
                |s| matches!(&s.expr, Expr::ComponentCall { name, .. } if name == root_comp),
            )
        });
        if let Some(found) = fallback {
            errors.push(ParseError {
                code: ErrorCode::NoRoot,
                message: format!(
                    "Missing `root` statement; falling back to first `{root_comp}` statement `{found}`"
                ),
                statement_id: Some(found.clone()),
                line: program.statements.get(found).map(|s| s.line),
            });
            Some(found.clone())
        } else {
            if !program.statements.is_empty() {
                errors.push(ParseError {
                    code: ErrorCode::NoRoot,
                    message: "No `root` statement found".into(),
                    statement_id: None,
                    line: None,
                });
            }
            None
        }
    };

    let Some(entry) = entry_id else {
        return EvalResult {
            root: None,
            entry_statement: None,
            errors,
            component_count: 0,
        };
    };

    let mut ctx = EvalCtx {
        program,
        registry,
        store,
        visiting: HashSet::new(),
        loop_scope: HashMap::new(),
        errors,
    };

    let val = ctx.eval_statement(&entry);
    let root = match val {
        Value::Element(el) => Some(el),
        Value::Null => None,
        _ => {
            ctx.errors.push(ParseError {
                code: ErrorCode::RootNotComponent,
                message: format!("Entry statement `{entry}` did not evaluate to a component"),
                statement_id: Some(entry.clone()),
                line: program.statements.get(&entry).map(|s| s.line),
            });
            None
        }
    };

    let component_count = root.as_ref().map(ElementNode::count_elements).unwrap_or(0);

    EvalResult {
        root,
        entry_statement: Some(entry),
        errors: ctx.errors,
        component_count,
    }
}

/// Execute an `ActionPlan` sequentially against the `StateStore` and `ToolProvider`,
/// returning all emitted host `ActionEvent`s.
pub fn execute_action_plan(
    plan: &ActionPlan,
    trigger_label: &str,
    form_name: Option<&str>,
    program: &Program,
    registry: &ComponentRegistry,
    store: &mut StateStore,
    tools: &ToolProvider,
) -> Vec<ActionEvent> {
    let mut events = Vec::new();

    for step in &plan.steps {
        match step {
            ActionStep::SetState { target, value } => {
                store.set(target, value.clone());
                let mut params = IndexMap::new();
                params.insert("target".into(), Value::String(format!("${target}")));
                params.insert("value".into(), value.clone());
                events.push(ActionEvent {
                    kind: "set_state".into(),
                    message: format!("Set ${target} = {value}"),
                    params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
            ActionStep::ResetState { targets } => {
                for t in targets {
                    store.reset(t);
                }
                let mut params = IndexMap::new();
                params.insert(
                    "targets".into(),
                    Value::Array(
                        targets
                            .iter()
                            .map(|t| Value::String(format!("${t}")))
                            .collect(),
                    ),
                );
                events.push(ActionEvent {
                    kind: "reset_state".into(),
                    message: format!(
                        "Reset {}",
                        targets
                            .iter()
                            .map(|t| format!("${t}"))
                            .collect::<Vec<_>>()
                            .join(", ")
                    ),
                    params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
            ActionStep::Run { statement_id } => {
                let mut failed = false;
                if let Some(m) = program.mutations.get(statement_id) {
                    let (tool_name, args_map) =
                        eval_tool_call(&m.tool_name, &m.args, program, registry, store);
                    match tools.call(&tool_name, &args_map) {
                        Some(Ok(data)) => {
                            store.set_mutation_status(statement_id, "success", data.clone(), None);
                            let mut params = IndexMap::new();
                            params
                                .insert("statementId".into(), Value::String(statement_id.clone()));
                            params.insert("tool".into(), Value::String(tool_name));
                            params.insert("data".into(), data);
                            events.push(ActionEvent {
                                kind: "run".into(),
                                message: format!("Mutation `{statement_id}` succeeded"),
                                params,
                                form_state: store.form_snapshot(form_name),
                                form_name: form_name.map(str::to_string),
                            });
                        }
                        Some(Err(err)) => {
                            store.set_mutation_status(
                                statement_id,
                                "error",
                                Value::Null,
                                Some(err.clone()),
                            );
                            failed = true;
                        }
                        None => {
                            store.set_mutation_status(
                                statement_id,
                                "error",
                                Value::Null,
                                Some(format!("Tool `{tool_name}` not found")),
                            );
                            failed = true;
                        }
                    }
                } else if let Some(q) = program.queries.get(statement_id) {
                    let (tool_name, args_map) =
                        eval_tool_call(&q.tool_name, &q.args, program, registry, store);
                    if let Some(Ok(data)) = tools.call(&tool_name, &args_map) {
                        store.set_query_result(statement_id, data);
                    }
                }
                // Per OpenUI Lang 1.0 spec: a failed mutation stops remaining steps in the plan.
                if failed {
                    break;
                }
            }
            ActionStep::ToAssistant { message, context } => {
                let mut params = IndexMap::new();
                if let Some(ctx) = context
                    && !ctx.is_null()
                {
                    params.insert("context".into(), ctx.clone());
                }
                events.push(ActionEvent {
                    kind: "continue_conversation".into(),
                    message: if message.is_empty() {
                        trigger_label.to_string()
                    } else {
                        message.clone()
                    },
                    params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
            ActionStep::OpenUrl { url } => {
                let mut params = IndexMap::new();
                params.insert("url".into(), Value::String(url.clone()));
                events.push(ActionEvent {
                    kind: "open_url".into(),
                    message: format!("Open {url}"),
                    params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
            ActionStep::Custom {
                name,
                params,
                raw_args,
            } => {
                let mut out_params = params.clone();
                if out_params.is_empty() && !raw_args.is_empty() {
                    for (idx, arg) in raw_args.iter().enumerate() {
                        out_params.insert(format!("arg{idx}"), arg.clone());
                    }
                }
                events.push(ActionEvent {
                    kind: name.clone(),
                    message: format!("@{name}({trigger_label})"),
                    params: out_params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
        }
    }

    events
}

fn eval_tool_call(
    tool_expr: &Expr,
    args_expr: &Expr,
    program: &Program,
    registry: &ComponentRegistry,
    store: &StateStore,
) -> (String, IndexMap<String, Value>) {
    let mut ctx = EvalCtx {
        program,
        registry,
        store,
        visiting: HashSet::new(),
        loop_scope: HashMap::new(),
        errors: Vec::new(),
    };
    let tool_name = ctx.eval_expr(tool_expr, false).to_display_string();
    let args_map = match ctx.eval_expr(args_expr, false) {
        Value::Object(m) => m,
        _ => IndexMap::new(),
    };
    (tool_name, args_map)
}

struct EvalCtx<'a> {
    program: &'a Program,
    registry: &'a ComponentRegistry,
    store: &'a StateStore,
    visiting: HashSet<String>,
    loop_scope: HashMap<String, Value>,
    errors: Vec<ParseError>,
}

impl<'a> EvalCtx<'a> {
    fn eval_statement(&mut self, id: &str) -> Value {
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

        let Some(stmt) = self.program.statements.get(id) else {
            return Value::Null;
        };

        if !self.visiting.insert(id.to_string()) {
            self.errors.push(ParseError {
                code: ErrorCode::CycleDetected,
                message: format!("Reference cycle detected involving `{id}`"),
                statement_id: Some(id.to_string()),
                line: Some(stmt.line),
            });
            return Value::Null;
        }

        let mut val = self.eval_expr(&stmt.expr, false);
        if let Value::Element(ref mut el) = val {
            el.id = Some(id.to_string());
            el.partial = el.partial || stmt.incomplete;
        }

        self.visiting.remove(id);
        val
    }

    fn eval_expr(&mut self, expr: &Expr, as_reactive_binding: bool) -> Value {
        match expr {
            Expr::Null => Value::Null,
            Expr::Bool(b) => Value::Bool(*b),
            Expr::Number(n) => Value::Number(*n),
            Expr::String(s) => Value::String(s.clone()),
            Expr::Array(items) => {
                let evaluated: Vec<Value> = items
                    .iter()
                    .map(|item| self.eval_expr(item, false))
                    .collect();
                Value::Array(evaluated)
            }
            Expr::Object(entries) => {
                let mut map = IndexMap::new();
                for (k, v) in entries {
                    map.insert(k.clone(), self.eval_expr(v, false));
                }
                Value::Object(map)
            }
            Expr::StateRef(name) => {
                let current = self.store.get(name).cloned().unwrap_or(Value::Null);
                if as_reactive_binding {
                    Value::StateBinding(StateBinding {
                        name: name.clone(),
                        value: Box::new(ValueSnapshot(current.to_display_string())),
                    })
                } else {
                    current
                }
            }
            Expr::Ref(name) => {
                if let Some(loop_val) = self.loop_scope.get(name) {
                    return loop_val.clone();
                }
                if self.program.statements.contains_key(name) {
                    self.eval_statement(name)
                } else {
                    Value::Null
                }
            }
            Expr::Member { object, field } => {
                let base = self.eval_expr(object, false);
                eval_member(&base, field)
            }
            Expr::Unary { op, operand } => {
                let val = self.eval_expr(operand, false);
                match op {
                    UnaryOp::Not => Value::Bool(!val.is_truthy()),
                    UnaryOp::Neg => val
                        .as_f64()
                        .map(|n| Value::Number(-n))
                        .unwrap_or(Value::Null),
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
        }
    }

    fn eval_binary(&mut self, op: BinaryOp, left: &Expr, right: &Expr) -> Value {
        // Short-circuit logical operators.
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
                if matches!(l, Value::String(_)) || matches!(r, Value::String(_)) {
                    Value::String(format!(
                        "{}{}",
                        l.to_display_string(),
                        r.to_display_string()
                    ))
                } else if let (Some(a), Some(b)) = (l.as_f64(), r.as_f64()) {
                    Value::Number(a + b)
                } else {
                    Value::String(format!(
                        "{}{}",
                        l.to_display_string(),
                        r.to_display_string()
                    ))
                }
            }
            BinaryOp::Sub => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Number(a - b),
                _ => Value::Null,
            },
            BinaryOp::Mul => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) => Value::Number(a * b),
                _ => Value::Null,
            },
            BinaryOp::Div => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) if b != 0.0 => Value::Number(a / b),
                _ => Value::Null,
            },
            BinaryOp::Mod => match (l.as_f64(), r.as_f64()) {
                (Some(a), Some(b)) if b != 0.0 => Value::Number(a % b),
                _ => Value::Null,
            },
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
        // Special `Action([...])` wrapper flattens nested actions into a single `ActionPlan`.
        if name == "Action" {
            let mut steps = Vec::new();
            if let Some(Expr::Array(items)) = args.first() {
                for item in items {
                    let val = self.eval_expr(item, false);
                    if let Value::Action(sub) = val {
                        steps.extend(sub.steps);
                    }
                }
            } else {
                for arg in args {
                    let val = self.eval_expr(arg, false);
                    if let Value::Action(sub) = val {
                        steps.extend(sub.steps);
                    }
                }
            }
            return Value::Action(ActionPlan { steps });
        }

        let schema = self.registry.schema(name);
        let mut props = IndexMap::new();
        let mut raw_args = Vec::with_capacity(args.len());

        for (idx, arg_expr) in args.iter().enumerate() {
            let prop_schema = schema.and_then(|s| s.props.get(idx));
            let is_reactive = prop_schema.map(|p| p.reactive).unwrap_or(false);
            let evaluated = self.eval_expr(arg_expr, is_reactive);
            raw_args.push(evaluated.clone());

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

        // Fill remaining defaults from schema.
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
            raw_args,
            partial: false,
        })
    }

    fn eval_at_call(&mut self, name: &str, args: &[Expr]) -> Value {
        // 1. `@Each(array, "varName", template)` lazy loop evaluation.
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

        // 2. Built-in actions (can be used standalone or inside `Action([...])`).
        if is_builtin_action(name) {
            return self.eval_builtin_action(name, args);
        }

        // 3. Built-in or custom `@Function`.
        if self.registry.functions().has(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            return match self.registry.functions().call(name, &eval_args) {
                Some(Ok(v)) => v,
                Some(Err(err)) => {
                    self.errors.push(ParseError {
                        code: ErrorCode::RuntimeError,
                        message: format!("@{name} threw: {err}"),
                        statement_id: None,
                        line: None,
                    });
                    Value::Null
                }
                None => Value::Null,
            };
        }

        // 4. Registered custom `@Action`.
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
                }],
            });
        }

        // 5. Unknown `@Name`: report diagnostic and return `null` without breaking rendering.
        self.errors.push(ParseError {
            code: ErrorCode::UnknownFunction,
            message: format!("Unknown function or action `@{name}`"),
            statement_id: None,
            line: None,
        });
        Value::Null
    }

    fn eval_builtin_action(&mut self, name: &str, args: &[Expr]) -> Value {
        let step = match name {
            "ToAssistant" => {
                let message = args
                    .first()
                    .map(|a| self.eval_expr(a, false).to_display_string())
                    .unwrap_or_default();
                let context = args.get(1).map(|a| self.eval_expr(a, false));
                ActionStep::ToAssistant { message, context }
            }
            "OpenUrl" => {
                let url = args
                    .first()
                    .map(|a| self.eval_expr(a, false).to_display_string())
                    .unwrap_or_default();
                ActionStep::OpenUrl { url }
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
                ActionStep::SetState { target, value }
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

/// Evaluate member access `base.field`, including OpenUI Lang array column plucking (`rows.title`).
fn eval_member(base: &Value, field: &str) -> Value {
    match base {
        Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
        Value::Array(items) => {
            if let Ok(idx) = field.parse::<usize>() {
                return items.get(idx).cloned().unwrap_or(Value::Null);
            }
            // OpenUI Lang array column pluck: `data.rows.title` plucks `title` from every element.
            let plucked: Vec<Value> = items
                .iter()
                .map(|item| match item {
                    Value::Object(map) => map.get(field).cloned().unwrap_or(Value::Null),
                    _ => Value::Null,
                })
                .collect();
            Value::Array(plucked)
        }
        _ => Value::Null,
    }
}
