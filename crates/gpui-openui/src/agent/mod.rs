mod snapshot;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ast::Program;
use crate::parser::StreamingParser;
use crate::registry::ComponentRegistry;
use crate::runtime::{EvalResult, StateStore, ToolProvider, evaluate_program, execute_action_plan};
use crate::value::{ActionEvent, ActionPlan, ActionStep, Value};

use snapshot::{IndexedControl, collect_controls};

/// Semantic role of an interactive OpenUI control exposed to `AgentHandle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ControlRole {
    Button,
    Switch,
    Checkbox,
    Input,
    TextArea,
    Select,
    Slider,
    Tabs,
    RadioGroup,
    Chips,
    OptionCards,
    DatePicker,
    Form,
    Accordion,
}

/// Structured description of a single interactive control in the current evaluated UI tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ControlSnapshot {
    pub id: String,
    pub role: ControlRole,
    pub label: String,
    pub value: Option<Value>,
    pub state_key: Option<String>,
    pub enabled: bool,
    pub options: Vec<String>,
    pub actions: Vec<String>,
    pub path: String,
}

/// Complete semantic snapshot of the rendered OpenUI view for an embedded AI agent or test runner.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AgentSnapshot {
    pub controls: Vec<ControlSnapshot>,
    pub state: IndexMap<String, Value>,
    pub component_count: usize,
    pub errors: Vec<String>,
}

/// Programmatic operation an embedded AI agent or test runner can perform on a control.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ControlAction {
    Click,
    Toggle,
    SetValue(Value),
    Select(String),
}

/// Outcome returned by `invoke_control(...)` after applying the interaction and re-evaluating.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AgentActionOutcome {
    pub matched_control: ControlSnapshot,
    pub updated_state: IndexMap<String, Value>,
    pub emitted_actions: Vec<ActionEvent>,
    pub snapshot: AgentSnapshot,
}

/// Errors returned when an agent attempts to inspect or invoke an interactive control.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AgentError {
    #[error("no evaluated root UI tree is currently available")]
    NoRootProgram,
    #[error("no interactive control matched target `{0}`")]
    ControlNotFound(String),
    #[error("control `{0}` is disabled")]
    ControlDisabled(String),
    #[error("action `{action}` is not supported for control role `{role:?}`")]
    UnsupportedAction { role: ControlRole, action: String },
    #[error("invalid option `{option}` for `{target}` (available: {available:?})")]
    InvalidOption {
        target: String,
        option: String,
        available: Vec<String>,
    },
}

/// Headless / embeddable OpenUI Lang 1.0 runtime controller with full two-way `AgentHandle`
/// inspection and invocation (no GPUI window required — ideal for embedded agents & tests).
pub struct OpenUIRuntime {
    parser: StreamingParser,
    registry: ComponentRegistry,
    store: StateStore,
    tools: ToolProvider,
    eval: EvalResult,
}

impl OpenUIRuntime {
    pub fn new(registry: ComponentRegistry) -> Self {
        Self {
            parser: StreamingParser::new(),
            registry,
            store: StateStore::new(),
            tools: ToolProvider::new(),
            eval: EvalResult::default(),
        }
    }

    pub fn with_builtins() -> Self {
        Self::new(ComponentRegistry::with_builtins())
    }

    pub fn set_tools(&mut self, tools: ToolProvider) {
        self.tools = tools;
    }

    pub fn registry(&self) -> &ComponentRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut ComponentRegistry {
        &mut self.registry
    }

    pub fn set_source(&mut self, source: &str) -> &EvalResult {
        self.store.clear();
        self.parser.set_source(source);
        self.reevaluate();
        &self.eval
    }

    pub fn push_chunk(&mut self, chunk: &str) -> &EvalResult {
        self.parser.push(chunk);
        self.reevaluate();
        &self.eval
    }

    pub fn apply_patch(&mut self, patch: &str) -> &EvalResult {
        self.parser.apply_patch(patch);
        self.reevaluate();
        &self.eval
    }

    pub fn finish(&mut self) -> &EvalResult {
        self.parser.finish();
        self.reevaluate();
        &self.eval
    }

    pub fn reset(&mut self) {
        self.parser.reset();
        self.store.clear();
        self.eval = EvalResult::default();
    }

    pub fn source(&self) -> &str {
        self.parser.buffer()
    }

    pub fn meta(&self) -> &crate::ast::ParseMeta {
        &self.parser.result().meta
    }

    pub fn program(&self) -> &Program {
        &self.parser.result().program
    }

    pub fn eval_result(&self) -> &EvalResult {
        &self.eval
    }

    pub fn state(&self) -> &IndexMap<String, Value> {
        self.store.all_state()
    }

    pub fn set_state(&mut self, name: &str, value: Value) {
        self.store.set(name, value);
        self.reevaluate();
    }

    pub(crate) fn execute_action(
        &mut self,
        plan: &ActionPlan,
        trigger_label: &str,
        form_name: Option<&str>,
    ) -> Vec<ActionEvent> {
        let events = execute_action_plan(
            plan,
            trigger_label,
            form_name,
            &self.parser.result().program,
            &self.registry,
            &mut self.store,
            &self.tools,
        );
        self.reevaluate();
        events
    }

    pub(crate) fn update_field(
        &mut self,
        state_key: Option<&str>,
        form_name: Option<&str>,
        field_name: Option<&str>,
        value: Value,
        component_type: &str,
    ) {
        write_field_value(
            &mut self.store,
            state_key,
            form_name,
            field_name,
            value,
            component_type,
        );
        self.reevaluate();
    }

    /// Build a semantic snapshot of all interactive controls, live `$state`, and diagnostics.
    pub fn agent_snapshot(&self) -> AgentSnapshot {
        build_agent_snapshot(&self.eval, &self.store)
    }

    /// Locate a control by exact `id`, exact `state_key`, or case-insensitive `label`, execute
    /// `action` through the exact same `$state` + `@Action` pipeline as a user click, and
    /// re-evaluate the UI tree.
    pub fn invoke_control(
        &mut self,
        target: &str,
        action: ControlAction,
    ) -> Result<AgentActionOutcome, AgentError> {
        invoke_control_internal(
            target,
            action,
            &self.parser.result().program,
            &self.registry,
            &mut self.store,
            &self.tools,
            &mut self.eval,
        )
    }

    fn reevaluate(&mut self) {
        self.eval = evaluate_program(
            &self.parser.result().program,
            &self.registry,
            &mut self.store,
            &self.tools,
        );
    }
}

pub(crate) fn build_agent_snapshot(eval: &EvalResult, store: &StateStore) -> AgentSnapshot {
    let indexed = collect_controls(eval.root.as_ref(), store);
    AgentSnapshot {
        controls: indexed.into_iter().map(|c| c.snapshot).collect(),
        state: store.all_state().clone(),
        component_count: eval.component_count,
        errors: eval.errors.iter().map(|e| e.message.clone()).collect(),
    }
}

pub(crate) fn invoke_control_internal(
    target: &str,
    action: ControlAction,
    program: &Program,
    registry: &ComponentRegistry,
    store: &mut StateStore,
    tools: &ToolProvider,
    eval: &mut EvalResult,
) -> Result<AgentActionOutcome, AgentError> {
    if eval.root.is_none() {
        return Err(AgentError::NoRootProgram);
    }

    let controls = collect_controls(eval.root.as_ref(), store);
    let matched = find_matching_control(&controls, target)
        .ok_or_else(|| AgentError::ControlNotFound(target.to_string()))?;

    if !matched.snapshot.enabled {
        return Err(AgentError::ControlDisabled(matched.snapshot.label.clone()));
    }

    let matched_snapshot = matched.snapshot.clone();
    let mut emitted_actions: Vec<ActionEvent> = Vec::new();
    let form_name = matched.form_name.as_deref();
    let state_key = matched.snapshot.state_key.as_deref();
    let field_name = matched.field_name.as_deref();

    match matched.snapshot.role {
        ControlRole::Button => match action {
            ControlAction::Click => {
                let plan = matched.action_plan.clone().unwrap_or_else(|| ActionPlan {
                    steps: vec![ActionStep::ToAssistant {
                        message: matched.snapshot.label.clone(),
                        context: None,
                        lazy: None,
                    }],
                });
                emitted_actions = execute_action_plan(
                    &plan,
                    &matched.snapshot.label,
                    form_name,
                    program,
                    registry,
                    store,
                    tools,
                );
            }
            other => {
                return Err(AgentError::UnsupportedAction {
                    role: ControlRole::Button,
                    action: format!("{other:?}"),
                });
            }
        },
        ControlRole::Switch | ControlRole::Checkbox => {
            if matched.component == "CheckBoxGroup" || matched.component == "SwitchGroup" {
                let key = state_key.unwrap_or(&matched.snapshot.label);
                let mut current = matched.default_map.clone().unwrap_or_default();
                if let Some(Value::Object(m)) = store.get(key) {
                    for (k, v) in m {
                        current.insert(k.clone(), v.clone());
                    }
                }
                let next_val = match action {
                    ControlAction::Select(opt) => {
                        let resolved =
                            resolve_option(&matched.option_pairs, &opt).ok_or_else(|| {
                                AgentError::InvalidOption {
                                    target: matched.snapshot.label.clone(),
                                    option: opt,
                                    available: matched.snapshot.options.clone(),
                                }
                            })?;
                        let prev = current
                            .get(&resolved)
                            .and_then(Value::as_bool)
                            .unwrap_or(false);
                        current.insert(resolved, Value::Bool(!prev));
                        Value::Object(current)
                    }
                    ControlAction::Toggle | ControlAction::Click => {
                        if let Some((first_key, _)) = matched.option_pairs.first() {
                            let prev = current
                                .get(first_key)
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                            current.insert(first_key.clone(), Value::Bool(!prev));
                        }
                        Value::Object(current)
                    }
                    ControlAction::SetValue(Value::Object(map)) => Value::Object(map),
                    other => {
                        return Err(AgentError::UnsupportedAction {
                            role: matched.snapshot.role,
                            action: format!("{other:?}"),
                        });
                    }
                };
                write_field_value(
                    store,
                    Some(key),
                    form_name,
                    field_name,
                    next_val,
                    &matched.component,
                );
            } else {
                let key = state_key.unwrap_or(&matched.snapshot.label);
                let current_bool = store
                    .get(key)
                    .and_then(Value::as_bool)
                    .or_else(|| matched.snapshot.value.as_ref().and_then(Value::as_bool))
                    .unwrap_or(false);
                let next_bool = match action {
                    ControlAction::Toggle | ControlAction::Click => !current_bool,
                    ControlAction::SetValue(Value::Bool(b)) => b,
                    ControlAction::SetValue(v) => v.is_truthy(),
                    other => {
                        return Err(AgentError::UnsupportedAction {
                            role: matched.snapshot.role,
                            action: format!("{other:?}"),
                        });
                    }
                };
                write_field_value(
                    store,
                    Some(key),
                    form_name,
                    field_name,
                    Value::Bool(next_bool),
                    &matched.component,
                );
            }
        }
        ControlRole::Tabs | ControlRole::Accordion => {
            let key = state_key.unwrap_or(&matched.snapshot.label);
            let cur = store
                .get(key)
                .and_then(Value::as_opt_string)
                .or_else(|| {
                    matched
                        .snapshot
                        .value
                        .as_ref()
                        .and_then(Value::as_opt_string)
                })
                .unwrap_or_default();
            let next_val = match action {
                ControlAction::Select(opt) => {
                    let resolved =
                        resolve_option(&matched.option_pairs, &opt).ok_or_else(|| {
                            AgentError::InvalidOption {
                                target: matched.snapshot.label.clone(),
                                option: opt,
                                available: matched.snapshot.options.clone(),
                            }
                        })?;
                    if matched.snapshot.role == ControlRole::Accordion && cur == resolved {
                        String::new()
                    } else {
                        resolved
                    }
                }
                ControlAction::SetValue(v) => v.to_display_string(),
                ControlAction::Click | ControlAction::Toggle => {
                    if matched.option_pairs.is_empty() {
                        return Err(AgentError::InvalidOption {
                            target: matched.snapshot.label.clone(),
                            option: String::new(),
                            available: Vec::new(),
                        });
                    }
                    if matched.snapshot.role == ControlRole::Accordion {
                        if !cur.is_empty() {
                            String::new()
                        } else {
                            matched.option_pairs[0].0.clone()
                        }
                    } else {
                        let next_idx = matched
                            .option_pairs
                            .iter()
                            .position(|(v, _)| v == &cur)
                            .map(|i| (i + 1) % matched.option_pairs.len())
                            .unwrap_or(0);
                        matched.option_pairs[next_idx].0.clone()
                    }
                }
            };
            store.set(key, Value::String(next_val));
        }
        ControlRole::Select
        | ControlRole::RadioGroup
        | ControlRole::Chips
        | ControlRole::OptionCards => {
            let key = state_key.unwrap_or(&matched.snapshot.label);
            let next_val = match action {
                ControlAction::Select(opt) => {
                    let resolved =
                        resolve_option(&matched.option_pairs, &opt).ok_or_else(|| {
                            AgentError::InvalidOption {
                                target: matched.snapshot.label.clone(),
                                option: opt,
                                available: matched.snapshot.options.clone(),
                            }
                        })?;
                    if matched.disabled_options.iter().any(|d| d == &resolved) {
                        return Err(AgentError::ControlDisabled(resolved));
                    }
                    if matched.multi_mode {
                        let mut list = match store.get(key).or(matched.snapshot.value.as_ref()) {
                            Some(Value::Array(arr)) => arr
                                .iter()
                                .filter_map(Value::as_opt_string)
                                .collect::<Vec<_>>(),
                            Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
                            _ => Vec::new(),
                        };
                        if let Some(pos) = list.iter().position(|x| x == &resolved) {
                            list.remove(pos);
                        } else {
                            list.push(resolved);
                        }
                        Value::Array(list.into_iter().map(Value::String).collect())
                    } else {
                        Value::String(resolved)
                    }
                }
                ControlAction::SetValue(val) => match &val {
                    Value::String(s) => {
                        let resolved =
                            resolve_option(&matched.option_pairs, s).unwrap_or_else(|| s.clone());
                        if matched.disabled_options.iter().any(|d| d == &resolved) {
                            return Err(AgentError::ControlDisabled(resolved));
                        }
                        if matched.multi_mode {
                            Value::Array(vec![Value::String(resolved)])
                        } else {
                            Value::String(resolved)
                        }
                    }
                    Value::Array(items) => {
                        let mut cleaned = Vec::with_capacity(items.len());
                        for item in items {
                            if let Some(s) = item.as_opt_string() {
                                let resolved =
                                    resolve_option(&matched.option_pairs, &s).unwrap_or(s);
                                if matched.disabled_options.iter().any(|d| d == &resolved) {
                                    return Err(AgentError::ControlDisabled(resolved));
                                }
                                cleaned.push(Value::String(resolved));
                            }
                        }
                        Value::Array(cleaned)
                    }
                    _ => val,
                },
                ControlAction::Click | ControlAction::Toggle => {
                    let enabled_pairs: Vec<&(String, String)> = matched
                        .option_pairs
                        .iter()
                        .filter(|(v, _)| !matched.disabled_options.iter().any(|d| d == v))
                        .collect();
                    if enabled_pairs.is_empty() {
                        return Err(AgentError::ControlDisabled(matched.snapshot.label.clone()));
                    }
                    if matched.multi_mode {
                        let mut list = match store.get(key).or(matched.snapshot.value.as_ref()) {
                            Some(Value::Array(arr)) => arr
                                .iter()
                                .filter_map(Value::as_opt_string)
                                .collect::<Vec<_>>(),
                            Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
                            _ => Vec::new(),
                        };
                        let candidate = enabled_pairs
                            .iter()
                            .find(|(v, _)| !list.iter().any(|x| x == v))
                            .unwrap_or(&enabled_pairs[0])
                            .0
                            .clone();
                        if let Some(pos) = list.iter().position(|x| x == &candidate) {
                            list.remove(pos);
                        } else {
                            list.push(candidate);
                        }
                        Value::Array(list.into_iter().map(Value::String).collect())
                    } else {
                        let cur = store
                            .get(key)
                            .and_then(Value::as_opt_string)
                            .or_else(|| {
                                matched
                                    .snapshot
                                    .value
                                    .as_ref()
                                    .and_then(Value::as_opt_string)
                            })
                            .unwrap_or_default();
                        let next_idx = enabled_pairs
                            .iter()
                            .position(|(v, _)| v == &cur)
                            .map(|i| (i + 1) % enabled_pairs.len())
                            .unwrap_or(0);
                        Value::String(enabled_pairs[next_idx].0.clone())
                    }
                }
            };
            write_field_value(
                store,
                Some(key),
                form_name,
                field_name,
                next_val,
                &matched.component,
            );
        }
        ControlRole::Slider => {
            let key = state_key.unwrap_or(&matched.snapshot.label);
            let (min, max, is_scalar) = matched.slider_bounds.unwrap_or((0.0, 100.0, false));
            let target_num = match action {
                ControlAction::SetValue(Value::Number(n)) if n.is_finite() => n.clamp(min, max),
                ControlAction::SetValue(Value::Array(a)) => a
                    .first()
                    .and_then(Value::as_f64)
                    .unwrap_or(min)
                    .clamp(min, max),
                ControlAction::Click | ControlAction::Toggle => {
                    let cur = store
                        .get(key)
                        .and_then(|v| match v {
                            Value::Array(a) => a.first().and_then(Value::as_f64),
                            other => other.as_f64(),
                        })
                        .unwrap_or(min);
                    let step = if (max - min).is_finite() {
                        (max - min) / 10.0
                    } else {
                        (max * 0.5 - min * 0.5) * 0.2
                    };
                    let next = cur + step;
                    if next.is_finite() {
                        next.clamp(min, max)
                    } else {
                        max
                    }
                }
                other => {
                    return Err(AgentError::UnsupportedAction {
                        role: ControlRole::Slider,
                        action: format!("{other:?}"),
                    });
                }
            };
            let next_val = if is_scalar {
                Value::Number(target_num)
            } else {
                Value::Array(vec![Value::Number(target_num)])
            };
            write_field_value(store, Some(key), form_name, field_name, next_val, "Slider");
        }
        ControlRole::Input | ControlRole::TextArea | ControlRole::DatePicker => {
            let key = state_key.unwrap_or(&matched.snapshot.label);
            let next_val = match action {
                ControlAction::SetValue(val) => val,
                ControlAction::Select(s) => Value::String(s),
                other => {
                    return Err(AgentError::UnsupportedAction {
                        role: matched.snapshot.role,
                        action: format!("{other:?}"),
                    });
                }
            };
            write_field_value(
                store,
                Some(key),
                form_name,
                field_name,
                next_val,
                &matched.component,
            );
        }
        ControlRole::Form => {
            return Err(AgentError::UnsupportedAction {
                role: ControlRole::Form,
                action: format!("{action:?}"),
            });
        }
    }

    // Re-evaluate the program with the updated `$state` store (identical to human interaction).
    *eval = evaluate_program(program, registry, store, tools);
    let snapshot = build_agent_snapshot(eval, store);

    Ok(AgentActionOutcome {
        matched_control: matched_snapshot,
        updated_state: store.all_state().clone(),
        emitted_actions,
        snapshot,
    })
}

fn write_field_value(
    store: &mut StateStore,
    state_key: Option<&str>,
    form_name: Option<&str>,
    field_name: Option<&str>,
    value: Value,
    component_type: &str,
) {
    if let Some(k) = state_key {
        store.set(k, value.clone());
    }
    if let Some(f) = field_name {
        store.set_form_field_typed(form_name, f, value, component_type);
    }
}

fn resolve_option(pairs: &[(String, String)], query: &str) -> Option<String> {
    let q = query.trim();
    if let Some((val, _)) = pairs.iter().find(|(v, _)| v == q) {
        return Some(val.clone());
    }
    if let Some((val, _)) = pairs
        .iter()
        .find(|(v, l)| v.eq_ignore_ascii_case(q) || l.eq_ignore_ascii_case(q))
    {
        return Some(val.clone());
    }
    None
}

fn find_matching_control<'a>(
    controls: &'a [IndexedControl],
    target: &str,
) -> Option<&'a IndexedControl> {
    let q = target.trim();
    if q.is_empty() {
        return None;
    }
    let q_no_dollar = q.trim_start_matches('$');
    // 1. Exact ID match
    if let Some(c) = controls.iter().find(|c| c.snapshot.id == q) {
        return Some(c);
    }
    // 2. Exact state_key match (with or without `$`)
    if let Some(c) = controls.iter().find(|c| {
        c.snapshot
            .state_key
            .as_deref()
            .is_some_and(|k| k == q || k == q_no_dollar)
    }) {
        return Some(c);
    }
    // 3. Case-insensitive exact label match
    if let Some(c) = controls
        .iter()
        .find(|c| c.snapshot.label.eq_ignore_ascii_case(q))
    {
        return Some(c);
    }
    // 4. Case-insensitive substring label match (first match)
    let lower = q.to_ascii_lowercase();
    controls
        .iter()
        .find(|c| c.snapshot.label.to_ascii_lowercase().contains(&lower))
}
