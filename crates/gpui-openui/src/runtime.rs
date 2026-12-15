use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use indexmap::IndexMap;

use crate::ast::{BinaryOp, ErrorCode, Expr, ParseError, Program, UnaryOp};
use crate::functions::{compare_values, is_builtin_action, is_core_builtin_function, values_equal};
use crate::parser::{analyze_references_for_entry, collect_referenced_state_vars};
use crate::registry::ComponentRegistry;
use crate::validation::{
    LibrarySchema, has_inline_reserved, is_literal_expr, schema_error, schema_expects_component,
    statement_has_unresolved_root, value_matches_schema,
};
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
    /// Form field values grouped by form name (or `"__page__"` for top-level inputs), storing `(value, componentType)`.
    form_values: IndexMap<String, IndexMap<String, (Value, String)>>,
    /// Cached `Query` outputs keyed by statement id.
    query_cache: HashMap<String, Value>,
    /// Last evaluated args snapshot for each `Query` so Queries only re-run when their args change.
    query_last_args: HashMap<String, IndexMap<String, Value>>,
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
        self.defaults.retain(|k, _| declared.contains_key(k));
        self.values
            .retain(|k, _| declared.contains_key(k) || self.user_modified.contains(k));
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
        self.query_last_args.clear();
        self.mutation_status.clear();
    }

    pub fn set_form_field(&mut self, form: Option<&str>, field: &str, value: Value) {
        self.set_form_field_typed(form, field, value, "input");
    }

    pub fn set_form_field_typed(
        &mut self,
        form: Option<&str>,
        field: &str,
        value: Value,
        component_type: &str,
    ) {
        let form_key = form.unwrap_or("__page__").to_string();
        self.form_values
            .entry(form_key)
            .or_default()
            .insert(field.to_string(), (value, component_type.to_string()));
    }

    /// Form state snapshot matching OpenUI Lang 1.0 `ActionEvent.formState`:
    /// - Reactive `$vars` appear as `"$var": value`
    /// - Scoped form fields appear under `formName: { fieldName: { value, componentType } }`
    /// - Page-level unbound fields appear at top-level `fieldName: { value, componentType }`
    pub fn form_snapshot(&self, form: Option<&str>) -> IndexMap<String, Value> {
        let mut out = IndexMap::new();
        for (k, v) in &self.values {
            out.insert(format!("${k}"), v.clone());
        }
        if let Some(form_name) = form {
            if let Some(fields) = self.form_values.get(form_name)
                && !fields.is_empty()
            {
                let mut scoped = IndexMap::new();
                for (field, (val, ctype)) in fields {
                    let mut entry = IndexMap::new();
                    entry.insert("value".into(), val.clone());
                    entry.insert("componentType".into(), Value::String(ctype.clone()));
                    scoped.insert(field.clone(), Value::Object(entry));
                }
                out.insert(form_name.to_string(), Value::Object(scoped));
            }
        } else if let Some(fields) = self.form_values.get("__page__") {
            for (field, (val, ctype)) in fields {
                let mut entry = IndexMap::new();
                entry.insert("value".into(), val.clone());
                entry.insert("componentType".into(), Value::String(ctype.clone()));
                out.insert(field.clone(), Value::Object(entry));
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
    pub unresolved: Vec<String>,
    pub orphaned: Vec<String>,
    pub component_count: usize,
}

/// Evaluate a parsed `Program` permissively against `ComponentRegistry` (for native GPUI rendering).
pub fn evaluate_program(
    program: &Program,
    registry: &ComponentRegistry,
    store: &mut StateStore,
    tools: &ToolProvider,
) -> EvalResult {
    evaluate_internal(program, registry, None, store, tools, true)
}

/// Evaluate a parsed `Program` with strict OpenUI Lang 1.0 JSON Schema validation (for official
/// conformance testing and strict host validation).
pub fn evaluate_program_with_schema(
    program: &Program,
    registry: &ComponentRegistry,
    schema: &LibrarySchema,
    store: &mut StateStore,
    tools: &ToolProvider,
    run_queries: bool,
) -> EvalResult {
    evaluate_internal(program, registry, Some(schema), store, tools, run_queries)
}

fn evaluate_internal(
    program: &Program,
    registry: &ComponentRegistry,
    strict_schema: Option<&LibrarySchema>,
    store: &mut StateStore,
    tools: &ToolProvider,
    run_queries: bool,
) -> EvalResult {
    // 1. Evaluate declared `$state` defaults + auto-declare referenced `$vars` as `null`.
    let mut declared_defaults = IndexMap::new();
    {
        let mut ctx = EvalCtx {
            program,
            registry,
            strict_schema,
            store,
            visiting: HashSet::new(),
            loop_scope: HashMap::new(),
            errors: Vec::new(),
            cycle_refs: Vec::new(),
            current_stmt: None,
        };
        for (name, expr) in &program.state_declarations {
            let val = ctx.eval_expr(expr, false);
            declared_defaults.insert(name.clone(), val);
        }
        for referenced in collect_referenced_state_vars(program) {
            declared_defaults.entry(referenced).or_insert(Value::Null);
        }
    }
    store.sync_defaults(declared_defaults);

    // 2. Execute registered `Query` tools when `run_queries` is enabled and args changed (or first run).
    if run_queries {
        let mut fresh_queries: Vec<(String, IndexMap<String, Value>, Value)> = Vec::new();
        {
            let mut ctx = EvalCtx {
                program,
                registry,
                strict_schema,
                store,
                visiting: HashSet::new(),
                loop_scope: HashMap::new(),
                errors: Vec::new(),
                cycle_refs: Vec::new(),
                current_stmt: None,
            };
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
    let root_comp = strict_schema
        .map(|s| s.root.as_str())
        .unwrap_or_else(|| registry.root_component());

    let entry_id = if program.statements.contains_key("root") {
        Some("root".to_string())
    } else {
        let fallback = program.order.iter().find(|id| {
            program.statements.get(*id).is_some_and(
                |s| matches!(&s.expr, Expr::ComponentCall { name, .. } if name == root_comp),
            )
        });
        if let Some(found) = fallback {
            errors.push(ParseError::simple(
                ErrorCode::NoRoot,
                format!(
                    "Missing `root` statement; falling back to first `{root_comp}` statement `{found}`"
                ),
                Some(found.clone()),
                program.statements.get(found).map(|s| s.line),
            ));
            Some(found.clone())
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

    let mut ctx = EvalCtx {
        program,
        registry,
        strict_schema,
        store,
        visiting: HashSet::new(),
        loop_scope: HashMap::new(),
        errors,
        cycle_refs: Vec::new(),
        current_stmt: Some(entry.clone()),
    };

    let val = ctx.eval_statement(&entry);
    for cyc in ctx.cycle_refs {
        if !unresolved.contains(&cyc) {
            unresolved.push(cyc);
        }
    }

    let root = match val {
        Value::Element(el) => Some(el),
        Value::Null => {
            if entry == "root" && statement_has_unresolved_root(program) {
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
            let code = if strict_schema.is_some() {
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

/// Execute an `ActionPlan` sequentially against `StateStore` and `ToolProvider`,
/// returning all emitted `ActionEvent`s.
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
                                Some(err),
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
                        store.query_last_args.insert(statement_id.clone(), args_map);
                        store.set_query_result(statement_id, data);
                    }
                }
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
                    message: String::new(),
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
                    message: String::new(),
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
        strict_schema: None,
        store,
        visiting: HashSet::new(),
        loop_scope: HashMap::new(),
        errors: Vec::new(),
        cycle_refs: Vec::new(),
        current_stmt: None,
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
    strict_schema: Option<&'a LibrarySchema>,
    store: &'a StateStore,
    visiting: HashSet<String>,
    loop_scope: HashMap<String, Value>,
    errors: Vec<ParseError>,
    cycle_refs: Vec<String>,
    current_stmt: Option<String>,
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
            // Per evaluation/003-ref-cycle: in strict mode record cycle target in `unresolved`;
            // in permissive mode also report `CycleDetected`.
            self.cycle_refs.push(id.to_string());
            if self.strict_schema.is_none() {
                self.errors.push(ParseError::simple(
                    ErrorCode::CycleDetected,
                    format!("Reference cycle detected involving `{id}`"),
                    Some(id.to_string()),
                    Some(stmt.line),
                ));
            }
            return Value::Null;
        }

        let prev_stmt = self.current_stmt.replace(id.to_string());
        let mut val = self.eval_expr(&stmt.expr, false);
        self.current_stmt = prev_stmt;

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
                let full_key = format!("${name}");
                // Support `$items = Query(...)` per `evaluation/012-kind-query-dollar-name`.
                if self.program.queries.contains_key(&full_key)
                    || self.program.mutations.contains_key(&full_key)
                {
                    return self.eval_statement(&full_key);
                }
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
        }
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
                if matches!(l, Value::String(_)) || matches!(r, Value::String(_)) {
                    Value::String(format!(
                        "{}{}",
                        l.to_display_string(),
                        r.to_display_string()
                    ))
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
        // Inline Query / Mutation inside an expression evaluates to `null` (`evaluation/001`).
        if name == "Query" || name == "Mutation" {
            return Value::Null;
        }

        // `Action([...])` wrapper flattens nested actions into a single `ActionPlan`.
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

        // Strict OpenUI Lang 1.0 schema validation mode (`tests/official_conformance.rs`).
        if let Some(lib) = self.strict_schema {
            return self.eval_component_strict(name, args, lib);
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

    fn eval_component_strict(
        &mut self,
        name: &str,
        args: &[Expr],
        lib: &'a LibrarySchema,
    ) -> Value {
        let stmt_id = self.current_stmt.clone();
        if !lib.has_component(name) {
            self.errors.push(schema_error(
                ErrorCode::UnknownComponent,
                format!("Unknown component `{name}`"),
                stmt_id,
                Some(name),
                None,
            ));
            return Value::Null;
        }

        let prop_entries = lib.component_prop_entries(name);
        if args.len() > prop_entries.len() {
            self.errors.push(schema_error(
                ErrorCode::ExcessArgs,
                format!(
                    "`{name}` accepts at most {} arguments, got {}",
                    prop_entries.len(),
                    args.len()
                ),
                stmt_id.clone(),
                Some(name),
                None,
            ));
        }

        let mut props = IndexMap::new();
        let mut raw_args = Vec::new();
        let mut dropped = false;

        for (idx, (prop_name, prop_schema, required)) in prop_entries.iter().enumerate() {
            let Some(arg_expr) = args.get(idx) else {
                if *required {
                    self.errors.push(schema_error(
                        ErrorCode::MissingRequired,
                        format!("Missing required prop `{prop_name}` on `{name}`"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    dropped = true;
                }
                continue;
            };

            let is_bindable = lib.is_bindable(name, prop_name);

            // Handle array props with element-level validation (`errors/010`, `012`, `013`).
            if prop_schema.get("type").and_then(serde_json::Value::as_str) == Some("array") {
                if matches!(arg_expr, Expr::Null) {
                    if *required {
                        self.errors.push(schema_error(
                            ErrorCode::NullRequired,
                            format!("Required prop `{prop_name}` on `{name}` is null"),
                            stmt_id.clone(),
                            Some(name),
                            Some(format!("/{prop_name}")),
                        ));
                        dropped = true;
                    }
                    continue;
                }

                let item_schema = prop_schema.get("items");
                let expects_comp_items =
                    item_schema.is_some_and(|is| schema_expects_component(is, lib));

                if let Expr::Array(item_exprs) = arg_expr {
                    let mut kept = Vec::new();
                    for item_expr in item_exprs {
                        // Detect inline Query/Mutation inside component array (`errors/010`).
                        if expects_comp_items && has_inline_reserved(item_expr) {
                            self.errors.push(schema_error(
                                ErrorCode::InlineReserved,
                                "Query/Mutation cannot appear inline inside a component array",
                                stmt_id.clone(),
                                Some(name),
                                Some(format!("/{prop_name}")),
                            ));
                            continue;
                        }
                        // Preserve explicit `null` literal elements (`errors/012`), drop unresolved refs & failed nodes.
                        if matches!(item_expr, Expr::Null) {
                            kept.push(Value::Null);
                            continue;
                        }
                        let is_unresolved_ref = matches!(item_expr, Expr::Ref(r) if !self.loop_scope.contains_key(r) && !self.program.statements.contains_key(r));
                        if is_unresolved_ref {
                            continue;
                        }
                        let evaluated = self.eval_expr(item_expr, false);
                        if evaluated.is_null() {
                            // Dropped invalid child statement or cycle — omit from component slot array.
                            if !expects_comp_items {
                                kept.push(Value::Null);
                            }
                            continue;
                        }
                        if expects_comp_items
                            && let Some(is) = item_schema
                            && !value_matches_schema(&evaluated, is, lib)
                        {
                            self.errors.push(schema_error(
                                ErrorCode::TypeMismatch,
                                format!("Invalid element in `{name}.{prop_name}`"),
                                stmt_id.clone(),
                                Some(name),
                                Some(format!("/{prop_name}")),
                            ));
                            continue;
                        }
                        kept.push(evaluated);
                    }
                    let arr_val = Value::Array(kept);
                    raw_args.push(arr_val.clone());
                    props.insert(prop_name.clone(), arr_val);
                    continue;
                }

                // Non-literal array expression (e.g. reference, `@Filter(...)`, or bare element like `Card("T", Text("a"))`).
                let evaluated = self.eval_expr(arg_expr, false);
                if matches!(evaluated, Value::Array(_)) {
                    raw_args.push(evaluated.clone());
                    props.insert(prop_name.clone(), evaluated);
                } else if evaluated.is_null() {
                    if *required {
                        self.errors.push(schema_error(
                            ErrorCode::NullRequired,
                            format!("Required prop `{prop_name}` on `{name}` evaluated to null"),
                            stmt_id.clone(),
                            Some(name),
                            Some(format!("/{prop_name}")),
                        ));
                        dropped = true;
                    }
                } else {
                    self.errors.push(schema_error(
                        ErrorCode::TypeMismatch,
                        format!("Expected array for `{name}.{prop_name}`"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    if *required {
                        dropped = true;
                    }
                }
                continue;
            }

            // Scalar / component / action prop.
            if matches!(arg_expr, Expr::Null) {
                if *required {
                    self.errors.push(schema_error(
                        ErrorCode::NullRequired,
                        format!("Required prop `{prop_name}` on `{name}` is null"),
                        stmt_id.clone(),
                        Some(name),
                        Some(format!("/{prop_name}")),
                    ));
                    dropped = true;
                }
                continue;
            }

            let evaluated = self.eval_expr(arg_expr, is_bindable);
            raw_args.push(evaluated.clone());

            if evaluated.is_null() {
                if *required {
                    dropped = true;
                }
                continue;
            }

            // Per `actions/011-action-list-is-data`: a plain list of actions passed into an action slot
            // is kept as plain data without error.
            let is_action_list_data = matches!(&evaluated, Value::Array(items) if !items.is_empty() && items.iter().all(|v| matches!(v, Value::Action(_))))
                && prop_schema.get("$ref").and_then(serde_json::Value::as_str)
                    == Some("#/$defs/ActionExpression");

            if !is_action_list_data && !value_matches_schema(&evaluated, prop_schema, lib) {
                self.errors.push(schema_error(
                    ErrorCode::TypeMismatch,
                    format!("Type mismatch on `{name}.{prop_name}`"),
                    stmt_id.clone(),
                    Some(name),
                    Some(format!("/{prop_name}")),
                ));
                if *required {
                    dropped = true;
                }
                continue;
            }

            props.insert(prop_name.clone(), evaluated);
        }

        if dropped {
            return Value::Null;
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

        if is_builtin_action(name) {
            return self.eval_builtin_action(name, args);
        }

        // Strict schema mode: validate custom function args per `errors/014-function-literal-args`
        // & `evaluation/011-function-null-required-arg`.
        if let Some(lib) = self.strict_schema {
            if is_core_builtin_function(name) {
                let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
                return self
                    .registry
                    .functions()
                    .call(name, &eval_args)
                    .and_then(Result::ok)
                    .unwrap_or(Value::Null);
            }

            if let Some(param_entries) = lib.function_param_entries(name) {
                let stmt_id = self.current_stmt.clone();
                if args.len() > param_entries.len() {
                    self.errors.push(schema_error(
                        ErrorCode::ExcessArgs,
                        format!("@{name} received excess arguments"),
                        stmt_id.clone(),
                        None,
                        None,
                    ));
                }

                let mut eval_args = Vec::new();
                for (idx, (_pname, pschema, required)) in param_entries.iter().enumerate() {
                    let Some(arg_expr) = args.get(idx) else {
                        if *required {
                            self.errors.push(schema_error(
                                ErrorCode::MissingRequired,
                                format!("@{name} missing required argument"),
                                stmt_id.clone(),
                                None,
                                None,
                            ));
                            return Value::Null;
                        }
                        eval_args.push(Value::Null);
                        continue;
                    };
                    let val = self.eval_expr(arg_expr, false);
                    if val.is_null() {
                        if *required {
                            if matches!(arg_expr, Expr::Null) {
                                self.errors.push(schema_error(
                                    ErrorCode::NullRequired,
                                    format!("@{name} required argument is null"),
                                    stmt_id.clone(),
                                    None,
                                    None,
                                ));
                            }
                            // Unset `$var` or unresolved ref at runtime -> `null` with no error (`evaluation/011`).
                            return Value::Null;
                        }
                        eval_args.push(Value::Null);
                        continue;
                    }
                    if !value_matches_schema(&val, pschema, lib) {
                        if is_literal_expr(arg_expr) {
                            self.errors.push(schema_error(
                                ErrorCode::TypeMismatch,
                                format!("@{name} argument type mismatch"),
                                stmt_id.clone(),
                                None,
                                None,
                            ));
                        } else {
                            self.errors.push(schema_error(
                                ErrorCode::RuntimeError,
                                format!("@{name} runtime argument type mismatch"),
                                stmt_id.clone(),
                                None,
                                None,
                            ));
                        }
                        if *required {
                            return Value::Null;
                        }
                        eval_args.push(Value::Null);
                        continue;
                    }
                    eval_args.push(val);
                }

                return match self.registry.functions().call(name, &eval_args) {
                    Some(Ok(v)) => v,
                    Some(Err(err)) => {
                        self.errors.push(schema_error(
                            ErrorCode::RuntimeError,
                            format!("@{name} threw: {err}"),
                            stmt_id,
                            None,
                            None,
                        ));
                        Value::Null
                    }
                    None => Value::Null,
                };
            }

            if lib.actions.contains_key(name) {
                let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
                let pnames = lib.action_param_names(name);
                let mut params = IndexMap::new();
                for (idx, pname) in pnames.iter().enumerate() {
                    if let Some(v) = eval_args.get(idx) {
                        params.insert(pname.clone(), v.clone());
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

            self.errors.push(schema_error(
                ErrorCode::UnknownFunction,
                format!("Unknown function or action `@{name}`"),
                self.current_stmt.clone(),
                None,
                None,
            ));
            return Value::Null;
        }

        // Permissive mode (standard GPUI rendering).
        if self.registry.functions().has(name) {
            let eval_args: Vec<Value> = args.iter().map(|a| self.eval_expr(a, false)).collect();
            return match self.registry.functions().call(name, &eval_args) {
                Some(Ok(v)) => v,
                Some(Err(err)) => {
                    self.errors.push(ParseError::simple(
                        ErrorCode::RuntimeError,
                        format!("@{name} threw: {err}"),
                        self.current_stmt.clone(),
                        None,
                    ));
                    Value::Null
                }
                None => Value::Null,
            };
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

fn coerce_number(val: &Value) -> f64 {
    match val {
        Value::Number(n) => {
            if n.is_nan() {
                0.0
            } else {
                *n
            }
        }
        Value::Bool(true) => 1.0,
        Value::Bool(false) | Value::Null => 0.0,
        Value::String(s) => s.trim().parse::<f64>().unwrap_or(0.0),
        _ => 0.0,
    }
}

/// Evaluate dot member access `base.field`:
/// - `rows.length` -> array length (`evaluation/006`)
/// - `o.0` on Object -> key `"0"` (`grammar/009`)
/// - `rows.name` / `m.0` on Array -> column pluck across array elements (`grammar/009`, `evaluation/006`)
fn eval_member(base: &Value, field: &str) -> Value {
    match base {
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

/// Evaluate bracket indexing `base[idx]`: `rows[1]`, `o["k"]`, `m[1][0]`, `o[null] -> null`.
fn eval_index(base: &Value, idx: &Value) -> Value {
    if idx.is_null() {
        return Value::Null;
    }
    match base {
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
