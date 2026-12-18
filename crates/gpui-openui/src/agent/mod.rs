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
        let program = self.parser.result().program.clone();
        let outcome = invoke_control_internal(
            target,
            action,
            &program,
            &self.registry,
            &mut self.store,
            &self.tools,
            &mut self.eval,
        )?;
        Ok(outcome)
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
                    ControlAction::SetValue(val) => val,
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
            let next_val = match action {
                ControlAction::Select(opt) => resolve_option(&matched.option_pairs, &opt)
                    .ok_or_else(|| AgentError::InvalidOption {
                        target: matched.snapshot.label.clone(),
                        option: opt,
                        available: matched.snapshot.options.clone(),
                    })?,
                ControlAction::SetValue(v) => v.to_display_string(),
                ControlAction::Click | ControlAction::Toggle => {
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
                    let next_idx = matched
                        .option_pairs
                        .iter()
                        .position(|(v, _)| v == &cur)
                        .map(|i| (i + 1) % matched.option_pairs.len().max(1))
                        .unwrap_or(0);
                    matched
                        .option_pairs
                        .get(next_idx)
                        .map(|(v, _)| v.clone())
                        .unwrap_or_default()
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
                ControlAction::SetValue(val) => val,
                ControlAction::Click | ControlAction::Toggle => {
                    let cur = store
                        .get(key)
                        .and_then(Value::as_opt_string)
                        .unwrap_or_default();
                    let next_idx = matched
                        .option_pairs
                        .iter()
                        .position(|(v, _)| v == &cur)
                        .map(|i| (i + 1) % matched.option_pairs.len().max(1))
                        .unwrap_or(0);
                    let chosen = matched
                        .option_pairs
                        .get(next_idx)
                        .map(|(v, _)| v.clone())
                        .unwrap_or_default();
                    Value::String(chosen)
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
                    (cur + (max - min) / 10.0).clamp(min, max)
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
