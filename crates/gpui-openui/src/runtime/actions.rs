use indexmap::IndexMap;

use crate::ast::{Expr, Program};
use crate::registry::ComponentRegistry;
use crate::runtime::eval::{EvalCtx, EvalPolicy};
use crate::runtime::store::{StateStore, ToolProvider};
use crate::value::{ActionEvent, ActionPlan, ActionStep, LazyActionExprs, Value};

/// Validate that a URL emitted by `@OpenUrl` uses an explicit `http://` or `https://` scheme
/// with no whitespace or control characters (blocking `javascript:`, `file://`, `cmd:`, etc.).
pub fn is_allowed_url(url: &str) -> bool {
    let trimmed = url.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    (lower.starts_with("https://") && trimmed.len() > "https://".len())
        || (lower.starts_with("http://") && trimmed.len() > "http://".len())
}

/// Execute an `ActionPlan` sequentially against `StateStore` and `ToolProvider`,
/// lazily re-evaluating step arguments against live `$state` and returning all emitted `ActionEvent`s.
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
            ActionStep::SetState {
                target,
                value,
                lazy,
            } => {
                let resolved = if let Some(l) = lazy
                    && let Some(val_expr) = l.args.get(1)
                {
                    eval_lazy_expr(val_expr, &l.loop_scope, program, registry, store)
                } else {
                    value.clone()
                };
                store.set(target, resolved.clone());
                let mut params = IndexMap::new();
                params.insert("target".into(), Value::String(format!("${target}")));
                params.insert("value".into(), resolved.clone());
                events.push(ActionEvent {
                    kind: "set_state".into(),
                    message: format!("Set ${target} = {resolved}"),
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
            ActionStep::ToAssistant {
                message,
                context,
                lazy,
            } => {
                let (resolved_msg, resolved_ctx) = if let Some(l) = lazy {
                    let m = l
                        .args
                        .first()
                        .map(|e| {
                            eval_lazy_expr(e, &l.loop_scope, program, registry, store)
                                .to_display_string()
                        })
                        .unwrap_or_default();
                    let c = l
                        .args
                        .get(1)
                        .map(|e| eval_lazy_expr(e, &l.loop_scope, program, registry, store));
                    (m, c)
                } else {
                    (message.clone(), context.clone())
                };
                let mut params = IndexMap::new();
                if let Some(ctx) = resolved_ctx
                    && !ctx.is_null()
                {
                    params.insert("context".into(), ctx);
                }
                events.push(ActionEvent {
                    kind: "continue_conversation".into(),
                    message: if resolved_msg.is_empty() {
                        trigger_label.to_string()
                    } else {
                        resolved_msg
                    },
                    params,
                    form_state: store.form_snapshot(form_name),
                    form_name: form_name.map(str::to_string),
                });
            }
            ActionStep::OpenUrl { url, lazy } => {
                let resolved_url = if let Some(l) = lazy
                    && let Some(url_expr) = l.args.first()
                {
                    eval_lazy_expr(url_expr, &l.loop_scope, program, registry, store)
                        .to_display_string()
                } else {
                    url.clone()
                };
                if !is_allowed_url(&resolved_url) {
                    let mut params = IndexMap::new();
                    params.insert("url".into(), Value::String(resolved_url.clone()));
                    events.push(ActionEvent {
                        kind: "open_url_blocked".into(),
                        message: format!("Blocked disallowed URL scheme: {resolved_url}"),
                        params,
                        form_state: store.form_snapshot(form_name),
                        form_name: form_name.map(str::to_string),
                    });
                    continue;
                }
                let mut params = IndexMap::new();
                params.insert("url".into(), Value::String(resolved_url));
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
                lazy,
            } => {
                let out_params = if let Some(l) = lazy {
                    eval_lazy_custom_params(name, params, l, program, registry, store)
                } else {
                    let mut p = params.clone();
                    if p.is_empty() && !raw_args.is_empty() {
                        for (idx, arg) in raw_args.iter().enumerate() {
                            p.insert(format!("arg{idx}"), arg.clone());
                        }
                    }
                    p
                };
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

fn eval_lazy_expr(
    expr: &Expr,
    loop_scope: &IndexMap<String, Value>,
    program: &Program,
    registry: &ComponentRegistry,
    store: &StateStore,
) -> Value {
    let mut ctx = EvalCtx::new(program, registry, EvalPolicy::permissive(), store);
    for (k, v) in loop_scope {
        ctx.loop_scope.insert(k.clone(), v.clone());
    }
    ctx.eval_expr(expr, false)
}

fn eval_lazy_custom_params(
    name: &str,
    template_params: &IndexMap<String, Value>,
    lazy: &LazyActionExprs,
    program: &Program,
    registry: &ComponentRegistry,
    store: &StateStore,
) -> IndexMap<String, Value> {
    let evaluated: Vec<Value> = lazy
        .args
        .iter()
        .map(|e| eval_lazy_expr(e, &lazy.loop_scope, program, registry, store))
        .collect();

    if let Some(action_schema) = registry.action_schema(name) {
        let mut out = IndexMap::new();
        for (idx, p) in action_schema.params.iter().enumerate() {
            if let Some(v) = evaluated.get(idx) {
                if !v.is_null() {
                    out.insert(p.name.clone(), v.clone());
                } else if let Some(def) = &p.default {
                    out.insert(p.name.clone(), def.clone());
                }
            } else if let Some(def) = &p.default {
                out.insert(p.name.clone(), def.clone());
            }
        }
        return out;
    }

    if !template_params.is_empty() {
        let mut out = IndexMap::new();
        for (idx, key) in template_params.keys().enumerate() {
            if let Some(v) = evaluated.get(idx) {
                out.insert(key.clone(), v.clone());
            }
        }
        return out;
    }

    let mut out = IndexMap::new();
    for (idx, arg) in evaluated.into_iter().enumerate() {
        out.insert(format!("arg{idx}"), arg);
    }
    out
}

fn eval_tool_call(
    tool_expr: &Expr,
    args_expr: &Expr,
    program: &Program,
    registry: &ComponentRegistry,
    store: &StateStore,
) -> (String, IndexMap<String, Value>) {
    let mut ctx = EvalCtx::new(program, registry, EvalPolicy::permissive(), store);
    let tool_name = ctx.eval_expr(tool_expr, false).to_display_string();
    let args_map = match ctx.eval_expr(args_expr, false) {
        Value::Object(m) => m,
        _ => IndexMap::new(),
    };
    (tool_name, args_map)
}
