use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map as JsonMap, Number as JsonNumber, Value as JsonValue};
use std::fmt;

/// Runtime value evaluated from an OpenUI Lang 1.0 expression.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    String(String),
    Array(Vec<Value>),
    Object(IndexMap<String, Value>),
    Element(ElementNode),
    Action(ActionPlan),
    StateBinding(StateBinding),
}

/// Two-way reactive binding to a `$variable` declared in the program.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateBinding {
    pub name: String,
    pub value: Box<ValueSnapshot>,
}

/// Serializable snapshot wrapper to keep `StateBinding` `Eq`-friendly when needed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValueSnapshot(pub String);

/// Evaluated UI component node ready for GPUI rendering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementNode {
    /// Component name as written in OpenUI Lang (e.g. `Card`, `BarChart`).
    pub component: String,
    /// Optional statement identifier if this element came from a named statement.
    pub id: Option<String>,
    /// Positional arguments mapped to named props via `ComponentRegistry` (or `arg0`, `arg1` fallback).
    pub props: IndexMap<String, Value>,
    /// Raw positional arguments preserved for custom renderers that inspect positions.
    pub raw_args: Vec<Value>,
    /// Whether this node came from an incomplete trailing statement during streaming.
    pub partial: bool,
}

impl ElementNode {
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props.get(name)
    }

    pub fn prop_str(&self, name: &str) -> Option<String> {
        self.props.get(name).and_then(Value::as_opt_string)
    }

    pub fn prop_f64(&self, name: &str) -> Option<f64> {
        self.props.get(name).and_then(Value::as_f64)
    }

    pub fn prop_bool(&self, name: &str) -> Option<bool> {
        self.props.get(name).and_then(Value::as_bool)
    }

    pub fn prop_array(&self, name: &str) -> Option<&[Value]> {
        match self.props.get(name) {
            Some(Value::Array(items)) => Some(items.as_slice()),
            _ => None,
        }
    }

    pub fn prop_action(&self, name: &str) -> Option<&ActionPlan> {
        match self.props.get(name) {
            Some(Value::Action(plan)) => Some(plan),
            _ => None,
        }
    }

    pub fn prop_binding(&self, name: &str) -> Option<&str> {
        match self.props.get(name) {
            Some(Value::StateBinding(b)) => Some(b.name.as_str()),
            _ => None,
        }
    }

    /// Recursively count all `ElementNode`s in this subtree (including self).
    pub fn count_elements(&self) -> usize {
        let mut total = 1;
        for v in self.props.values() {
            total += v.count_elements();
        }
        total
    }
}

/// Ordered sequence of actions produced by `Action([...])` or a lone `@Action(...)`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ActionPlan {
    pub steps: Vec<ActionStep>,
}

/// Individual step inside an `ActionPlan`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ActionStep {
    /// `@ToAssistant(message, context?)`
    ToAssistant {
        message: String,
        context: Option<Value>,
    },
    /// `@OpenUrl(url)`
    OpenUrl { url: String },
    /// `@Set($var, value)` — value is re-evaluated or captured as an expression/value.
    SetState { target: String, value: Value },
    /// `@Reset($var1, $var2, ...)`
    ResetState { targets: Vec<String> },
    /// `@Run(ref)` — run a `Mutation` or re-fetch a `Query`.
    Run { statement_id: String },
    /// Custom `@Name(args...)` registered by the host app or library.
    Custom {
        name: String,
        params: IndexMap<String, Value>,
        raw_args: Vec<Value>,
    },
}

/// Event delivered to the host application when an interactive action fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActionEvent {
    /// `"continue_conversation"`, `"open_url"`, `"set_state"`, `"reset_state"`, `"run"`, or custom action name.
    pub kind: String,
    /// Human-readable message or trigger label.
    pub message: String,
    /// Structured parameters (e.g. `url`, `context`, `target`, `value`, custom args).
    pub params: IndexMap<String, Value>,
    /// Current form state snapshot when the action ran.
    pub form_state: IndexMap<String, Value>,
    /// Enclosing form name, if triggered inside a `Form`.
    pub form_name: Option<String>,
}

impl Value {
    pub fn is_null(&self) -> bool {
        matches!(self, Value::Null)
    }

    pub fn is_truthy(&self) -> bool {
        match self {
            Value::Null => false,
            Value::Bool(b) => *b,
            Value::Number(n) => *n != 0.0 && !n.is_nan(),
            Value::String(s) => !s.is_empty(),
            Value::Array(a) => !a.is_empty(),
            Value::Object(o) => !o.is_empty(),
            Value::Element(_) | Value::Action(_) => true,
            Value::StateBinding(b) => {
                !b.value.0.is_empty()
                    && b.value.0 != "false"
                    && b.value.0 != "null"
                    && b.value.0 != "0"
            }
        }
    }

    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Value::Bool(b) => Some(*b),
            Value::String(s) if s.eq_ignore_ascii_case("true") => Some(true),
            Value::String(s) if s.eq_ignore_ascii_case("false") => Some(false),
            Value::Number(n) => Some(*n != 0.0),
            Value::StateBinding(b) => match b.value.0.as_str() {
                "true" => Some(true),
                "false" => Some(false),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Value::Number(n) => Some(*n),
            Value::Bool(true) => Some(1.0),
            Value::Bool(false) => Some(0.0),
            Value::String(s) => s.trim().parse::<f64>().ok(),
            Value::StateBinding(b) => b.value.0.trim().parse::<f64>().ok(),
            _ => None,
        }
    }

    pub fn as_opt_string(&self) -> Option<String> {
        match self {
            Value::Null => None,
            Value::String(s) => Some(s.clone()),
            Value::Number(n) => Some(format_number(*n)),
            Value::Bool(b) => Some(b.to_string()),
            Value::StateBinding(b) => Some(b.value.0.clone()),
            _ => None,
        }
    }

    pub fn to_display_string(&self) -> String {
        match self {
            Value::Null => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Number(n) => format_number(*n),
            Value::String(s) => s.clone(),
            Value::Array(items) => {
                let parts: Vec<String> = items.iter().map(Value::to_display_string).collect();
                parts.join(", ")
            }
            Value::Object(_) => self.to_json().to_string(),
            Value::Element(el) => format!("<{}>", el.component),
            Value::Action(plan) => format!("Action({} steps)", plan.steps.len()),
            Value::StateBinding(b) => b.value.0.clone(),
        }
    }

    pub fn count_elements(&self) -> usize {
        match self {
            Value::Element(el) => el.count_elements(),
            Value::Array(items) => items.iter().map(Value::count_elements).sum(),
            Value::Object(map) => map.values().map(Value::count_elements).sum(),
            _ => 0,
        }
    }

    pub fn to_json(&self) -> JsonValue {
        match self {
            Value::Null => JsonValue::Null,
            Value::Bool(b) => JsonValue::Bool(*b),
            Value::Number(n) => JsonNumber::from_f64(*n)
                .map(JsonValue::Number)
                .unwrap_or(JsonValue::Null),
            Value::String(s) => JsonValue::String(s.clone()),
            Value::Array(items) => JsonValue::Array(items.iter().map(Value::to_json).collect()),
            Value::Object(map) => {
                let mut obj = JsonMap::new();
                for (k, v) in map {
                    obj.insert(k.clone(), v.to_json());
                }
                JsonValue::Object(obj)
            }
            Value::Element(el) => {
                let mut obj = JsonMap::new();
                obj.insert("type".into(), JsonValue::String(el.component.clone()));
                let mut props = JsonMap::new();
                for (k, v) in &el.props {
                    props.insert(k.clone(), v.to_json());
                }
                obj.insert("props".into(), JsonValue::Object(props));
                JsonValue::Object(obj)
            }
            Value::Action(plan) => serde_json::to_value(plan).unwrap_or(JsonValue::Null),
            Value::StateBinding(b) => {
                let mut obj = JsonMap::new();
                obj.insert("$binding".into(), JsonValue::String(b.name.clone()));
                JsonValue::Object(obj)
            }
        }
    }

    pub fn from_json(value: JsonValue) -> Self {
        match value {
            JsonValue::Null => Value::Null,
            JsonValue::Bool(b) => Value::Bool(b),
            JsonValue::Number(n) => Value::Number(n.as_f64().unwrap_or(0.0)),
            JsonValue::String(s) => Value::String(s),
            JsonValue::Array(items) => {
                Value::Array(items.into_iter().map(Value::from_json).collect())
            }
            JsonValue::Object(map) => {
                let mut out = IndexMap::new();
                for (k, v) in map {
                    out.insert(k, Value::from_json(v));
                }
                Value::Object(out)
            }
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_display_string())
    }
}

/// Format numbers cleanly without trailing `.0` for integers.
pub fn format_number(n: f64) -> String {
    if n.is_nan() {
        "NaN".to_string()
    } else if n.is_infinite() {
        if n.is_sign_positive() {
            "Infinity".to_string()
        } else {
            "-Infinity".to_string()
        }
    } else if (n - n.trunc()).abs() < 1e-12 && n.abs() < 1e15 {
        format!("{}", n.trunc() as i64)
    } else {
        // Trim redundant floating-point noise while keeping precision.
        let s = format!("{n:.6}");
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}
