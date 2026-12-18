use indexmap::IndexMap;

use crate::runtime::StateStore;
use crate::value::{ActionPlan, ActionStep, ElementNode, Value};

use super::{ControlRole, ControlSnapshot};

/// Internal record capturing both the public `ControlSnapshot` and runtime invocation metadata.
pub(super) struct IndexedControl {
    pub(super) snapshot: ControlSnapshot,
    pub(super) component: String,
    pub(super) form_name: Option<String>,
    pub(super) field_name: Option<String>,
    pub(super) action_plan: Option<ActionPlan>,
    pub(super) option_pairs: Vec<(String, String)>, // (value, label)
    pub(super) multi_mode: bool,
    pub(super) disabled_options: Vec<String>,
    pub(super) slider_bounds: Option<(f64, f64, bool)>, // (min, max, is_scalar)
    pub(super) default_map: Option<IndexMap<String, Value>>,
}

pub(super) fn collect_controls(
    root: Option<&ElementNode>,
    store: &StateStore,
) -> Vec<IndexedControl> {
    let mut out = Vec::new();
    if let Some(node) = root {
        walk_node(node, "root", None, store, &mut out, 0);
    }
    out
}

fn walk_node(
    node: &ElementNode,
    path: &str,
    form_name: Option<&str>,
    store: &StateStore,
    out: &mut Vec<IndexedControl>,
    depth: usize,
) {
    if depth > 48 {
        return;
    }

    // Respect visibility gating for Modal and Callout so hidden controls are not exposed.
    if node.component == "Modal" {
        let is_open = node
            .prop_binding("open")
            .and_then(|k| store.get(k).and_then(Value::as_bool))
            .or_else(|| node.prop_bool("open"))
            .unwrap_or(true);
        if !is_open {
            return;
        }
    }
    if node.component == "Callout" && node.prop_bool("visible") == Some(false) {
        return;
    }

    let id = node.id.clone().unwrap_or_else(|| path.to_string());
    let mut child_form_name: Option<String> = form_name.map(str::to_string);
    let mut active_panel_value: Option<String> = None;

    match node.component.as_str() {
        "Form" => {
            let fname = node.prop_str("name").unwrap_or_else(|| "form".into());
            child_form_name = Some(fname.clone());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Form,
                    label: fname,
                    value: None,
                    state_key: None,
                    enabled: true,
                    options: Vec::new(),
                    actions: Vec::new(),
                    path: path.to_string(),
                },
                component: "Form".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: None,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "Button" => {
            let label = node.prop_str("label").unwrap_or_else(|| "Action".into());
            let plan = node.prop_action("action").cloned();
            let actions = summarize_plan(plan.as_ref());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Button,
                    label,
                    value: None,
                    state_key: None,
                    enabled: true,
                    options: Vec::new(),
                    actions,
                    path: path.to_string(),
                },
                component: "Button".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: plan,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "IconButton" => {
            let label = node
                .prop_str("name")
                .or_else(|| node.prop_str("icon"))
                .unwrap_or_else(|| "IconButton".into());
            let plan = node.prop_action("action").cloned();
            let actions = summarize_plan(plan.as_ref());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Button,
                    label,
                    value: None,
                    state_key: None,
                    enabled: true,
                    options: Vec::new(),
                    actions,
                    path: path.to_string(),
                },
                component: "IconButton".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: plan,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "ListItem" if node.prop_action("action").is_some() => {
            let label = node.prop_str("title").unwrap_or_else(|| "Open".into());
            let plan = node.prop_action("action").cloned();
            let actions = summarize_plan(plan.as_ref());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Button,
                    label,
                    value: None,
                    state_key: None,
                    enabled: true,
                    options: Vec::new(),
                    actions,
                    path: path.to_string(),
                },
                component: "ListItem".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: plan,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "Switch" | "Checkbox" => {
            let is_switch = node.component == "Switch";
            let label = node.prop_str("label").unwrap_or_default();
            let prefix = if is_switch { "sw" } else { "chk" };
            let key = node
                .prop_binding("checked")
                .map(str::to_string)
                .unwrap_or_else(|| format!("__{prefix}_{}", node.id.as_deref().unwrap_or(&label)));
            let val = store
                .get(&key)
                .and_then(Value::as_bool)
                .or_else(|| node.prop_bool("checked"))
                .unwrap_or(false);
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: if is_switch {
                        ControlRole::Switch
                    } else {
                        ControlRole::Checkbox
                    },
                    label,
                    value: Some(Value::Bool(val)),
                    state_key: Some(key.clone()),
                    enabled: true,
                    options: Vec::new(),
                    actions: vec!["toggle".into()],
                    path: path.to_string(),
                },
                component: node.component.clone(),
                form_name: form_name.map(str::to_string),
                field_name: Some(key),
                action_plan: None,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "CheckBoxGroup" | "SwitchGroup" => {
            let is_switch = node.component == "SwitchGroup";
            let name = node
                .prop_str("name")
                .unwrap_or_else(|| if is_switch { "switches" } else { "checks" }.into());
            let key = node
                .prop_binding("value")
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            let mut pairs = Vec::new();
            let mut defaults = IndexMap::new();
            if let Some(items) = node.prop_array("items") {
                for item in items {
                    if let Value::Element(el) = item {
                        let item_name = el
                            .prop_str("name")
                            .unwrap_or_else(|| el.prop_str("label").unwrap_or_default());
                        let item_label = el.prop_str("label").unwrap_or_else(|| item_name.clone());
                        let def = el.prop_bool("defaultChecked").unwrap_or(false);
                        defaults.insert(item_name.clone(), Value::Bool(def));
                        pairs.push((item_name, item_label));
                    }
                }
            }
            let cur = store
                .get(&key)
                .cloned()
                .unwrap_or_else(|| Value::Object(defaults.clone()));
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: if is_switch {
                        ControlRole::Switch
                    } else {
                        ControlRole::Checkbox
                    },
                    label: name.clone(),
                    value: Some(cur),
                    state_key: Some(key),
                    enabled: true,
                    options: pairs.iter().map(|(v, _)| v.clone()).collect(),
                    actions: vec!["select".into(), "toggle".into()],
                    path: path.to_string(),
                },
                component: node.component.clone(),
                form_name: form_name.map(str::to_string),
                field_name: Some(name),
                action_plan: None,
                option_pairs: pairs,
                multi_mode: true,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: Some(defaults),
            });
        }
        "Input" | "TextArea" | "DatePicker" => {
            let role = match node.component.as_str() {
                "TextArea" => ControlRole::TextArea,
                "DatePicker" => ControlRole::DatePicker,
                _ => ControlRole::Input,
            };
            let name = node.prop_str("name").unwrap_or_else(|| "field".into());
            let key = node
                .prop_binding("value")
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            let val = store
                .get(&key)
                .cloned()
                .or_else(|| node.prop("value").map(|v| v.unwrap_binding().clone()))
                .unwrap_or(Value::String(String::new()));
            let label = node.prop_str("placeholder").unwrap_or_else(|| name.clone());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role,
                    label,
                    value: Some(val),
                    state_key: Some(key),
                    enabled: true,
                    options: Vec::new(),
                    actions: vec!["set_value".into()],
                    path: path.to_string(),
                },
                component: node.component.clone(),
                form_name: form_name.map(str::to_string),
                field_name: Some(name),
                action_plan: None,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "Slider" => {
            let name = node.prop_str("name").unwrap_or_else(|| "slider".into());
            let label = node.prop_str("label").unwrap_or_else(|| name.clone());
            let key = node
                .prop_binding("value")
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            let min = node
                .prop_f64("min")
                .filter(|v| v.is_finite())
                .unwrap_or(0.0);
            let raw_max = node
                .prop_f64("max")
                .filter(|v| v.is_finite())
                .unwrap_or(min + 100.0);
            let max = if raw_max > min { raw_max } else { min + 1.0 };
            let raw_state = store
                .get(&key)
                .or_else(|| node.prop("value"))
                .or_else(|| node.prop("defaultValue"));
            let is_scalar = matches!(raw_state.map(Value::unwrap_binding), Some(Value::Number(_)));
            let cur = raw_state
                .map(|v| v.unwrap_binding().clone())
                .unwrap_or_else(|| Value::Number(min * 0.5 + max * 0.5));
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Slider,
                    label,
                    value: Some(cur),
                    state_key: Some(key),
                    enabled: true,
                    options: Vec::new(),
                    actions: vec!["set_value".into()],
                    path: path.to_string(),
                },
                component: "Slider".into(),
                form_name: form_name.map(str::to_string),
                field_name: Some(name),
                action_plan: None,
                option_pairs: Vec::new(),
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: Some((min, max, is_scalar)),
                default_map: None,
            });
        }
        "Select" | "RadioGroup" | "Chips" | "OptionCards" => {
            let role = match node.component.as_str() {
                "Select" => ControlRole::Select,
                "RadioGroup" => ControlRole::RadioGroup,
                "Chips" => ControlRole::Chips,
                _ => ControlRole::OptionCards,
            };
            let name = node.prop_str("name").unwrap_or_else(|| "select".into());
            let key = node
                .prop_binding("value")
                .map(str::to_string)
                .unwrap_or_else(|| name.clone());
            let multi_mode = node.prop_str("mode").as_deref() == Some("multi");
            let mut pairs = Vec::new();
            let mut disabled = Vec::new();
            if let Some(items) = node.prop_array("items") {
                for item in items {
                    match item {
                        Value::Element(el) => {
                            let v = el.prop_str("value").unwrap_or_default();
                            let l = el
                                .prop_str("label")
                                .or_else(|| el.prop_str("title"))
                                .unwrap_or_else(|| v.clone());
                            if el.prop_bool("disabled").unwrap_or(false) {
                                disabled.push(v.clone());
                            }
                            pairs.push((v, l));
                        }
                        Value::String(s) => pairs.push((s.clone(), s.clone())),
                        _ => {}
                    }
                }
            }
            let cur = store
                .get(&key)
                .cloned()
                .or_else(|| node.prop("value").map(|v| v.unwrap_binding().clone()))
                .or_else(|| node.prop_str("defaultValue").map(Value::String));
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role,
                    label: name.clone(),
                    value: cur,
                    state_key: Some(key),
                    enabled: true,
                    options: pairs.iter().map(|(v, _)| v.clone()).collect(),
                    actions: vec!["select".into()],
                    path: path.to_string(),
                },
                component: node.component.clone(),
                form_name: form_name.map(str::to_string),
                field_name: Some(name),
                action_plan: None,
                option_pairs: pairs,
                multi_mode,
                disabled_options: disabled,
                slider_bounds: None,
                default_map: None,
            });
        }
        "Tabs" => {
            let key = node
                .prop_binding("active")
                .map(str::to_string)
                .unwrap_or_else(|| format!("__tabs_{}", node.id.as_deref().unwrap_or("default")));
            let mut pairs = Vec::new();
            if let Some(items) = node.prop_array("items") {
                for item in items {
                    if let Value::Element(el) = item {
                        let v = el.prop_str("value").unwrap_or_default();
                        let l = el.prop_str("trigger").unwrap_or_else(|| v.clone());
                        pairs.push((v, l));
                    }
                }
            }
            let cur = store
                .get(&key)
                .and_then(Value::as_opt_string)
                .or_else(|| node.prop_str("active"))
                .or_else(|| pairs.first().map(|(v, _)| v.clone()))
                .unwrap_or_default();
            active_panel_value = Some(cur.clone());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id: id.clone(),
                    role: ControlRole::Tabs,
                    label: node.id.clone().unwrap_or_else(|| "Tabs".into()),
                    value: Some(Value::String(cur)),
                    state_key: Some(key),
                    enabled: true,
                    options: pairs.iter().map(|(v, _)| v.clone()).collect(),
                    actions: vec!["select".into()],
                    path: path.to_string(),
                },
                component: "Tabs".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: None,
                option_pairs: pairs,
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        "Accordion" => {
            let key = format!("__acc_{}", node.id.as_deref().unwrap_or("default"));
            let mut pairs = Vec::new();
            if let Some(items) = node.prop_array("items") {
                for (idx, item) in items.iter().enumerate() {
                    if let Value::Element(el) = item {
                        let v = el.prop_str("value").unwrap_or_else(|| idx.to_string());
                        let l = el.prop_str("trigger").unwrap_or_else(|| v.clone());
                        pairs.push((v, l));
                    }
                }
            }
            let cur = store
                .get(&key)
                .and_then(Value::as_opt_string)
                .or_else(|| pairs.first().map(|(v, _)| v.clone()))
                .unwrap_or_default();
            active_panel_value = Some(cur.clone());
            out.push(IndexedControl {
                snapshot: ControlSnapshot {
                    id,
                    role: ControlRole::Accordion,
                    label: node.id.clone().unwrap_or_else(|| "Accordion".into()),
                    value: Some(Value::String(cur)),
                    state_key: Some(key),
                    enabled: true,
                    options: pairs.iter().map(|(v, _)| v.clone()).collect(),
                    actions: vec!["select".into()],
                    path: path.to_string(),
                },
                component: "Accordion".into(),
                form_name: form_name.map(str::to_string),
                field_name: None,
                action_plan: None,
                option_pairs: pairs,
                multi_mode: false,
                disabled_options: Vec::new(),
                slider_bounds: None,
                default_map: None,
            });
        }
        _ => {}
    }

    // For Tabs and Accordion, only walk the active/expanded item's content.
    if (node.component == "Tabs" || node.component == "Accordion")
        && let Some(active_val) = active_panel_value
    {
        if let Some(items) = node.prop_array("items") {
            for (idx, item) in items.iter().enumerate() {
                if let Value::Element(el) = item {
                    let item_val = el.prop_str("value").unwrap_or_else(|| idx.to_string());
                    if !active_val.is_empty() && item_val == active_val {
                        walk_node(
                            el,
                            &format!("{path}.items[{idx}]"),
                            child_form_name.as_deref(),
                            store,
                            out,
                            depth + 1,
                        );
                    }
                }
            }
        }
        return;
    }

    // Recurse into all child `ElementNode`s across props.
    for (prop_name, val) in &node.props {
        walk_value(
            val,
            &format!("{path}.{prop_name}"),
            child_form_name.as_deref(),
            store,
            out,
            depth + 1,
        );
    }
}

fn walk_value(
    val: &Value,
    path: &str,
    form_name: Option<&str>,
    store: &StateStore,
    out: &mut Vec<IndexedControl>,
    depth: usize,
) {
    match val {
        Value::Element(el) => walk_node(el, path, form_name, store, out, depth),
        Value::Array(items) => {
            for (idx, item) in items.iter().enumerate() {
                walk_value(
                    item,
                    &format!("{path}[{idx}]"),
                    form_name,
                    store,
                    out,
                    depth,
                );
            }
        }
        Value::Object(map) => {
            for (k, v) in map {
                walk_value(v, &format!("{path}.{k}"), form_name, store, out, depth);
            }
        }
        Value::StateBinding(b) => walk_value(&b.value, path, form_name, store, out, depth),
        _ => {}
    }
}

fn summarize_plan(plan: Option<&ActionPlan>) -> Vec<String> {
    let Some(plan) = plan else {
        return Vec::new();
    };
    plan.steps
        .iter()
        .map(|s| match s {
            ActionStep::SetState { target, .. } => format!("@Set(${target})"),
            ActionStep::ResetState { targets } => format!("@Reset({})", targets.join(",")),
            ActionStep::ToAssistant { message, .. } => format!("@ToAssistant({message})"),
            ActionStep::OpenUrl { url, .. } => format!("@OpenUrl({url})"),
            ActionStep::Run { statement_id } => format!("@Run({statement_id})"),
            ActionStep::Custom { name, .. } => format!("@{name}"),
        })
        .collect()
}
