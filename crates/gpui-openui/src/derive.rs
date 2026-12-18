use serde_json::{Value as JsonValue, json};

use crate::registry::ComponentSchema;
use crate::value::{ActionPlan, ElementNode, Value};

/// Implemented via `#[derive(OpenUIChoice)]` for Rust enums representing OpenUI string literal unions.
pub trait OpenUIChoice: Sized {
    fn openui_choices() -> &'static [&'static str];

    fn openui_type_expr() -> String {
        Self::openui_choices()
            .iter()
            .map(|c| format!("\"{c}\""))
            .collect::<Vec<_>>()
            .join(" | ")
    }

    fn openui_json_schema() -> JsonValue {
        json!({
            "type": "string",
            "enum": Self::openui_choices(),
        })
    }

    fn from_openui_value(value: &Value) -> Result<Self, String>;
}

/// Conversion trait used by `#[derive(OpenUIComponent)]` to decode typed Rust props from evaluated `Value`s.
pub trait OpenUIFromValue: Sized {
    fn openui_type_name() -> String;
    fn openui_prop_json_schema() -> JsonValue;
    fn is_openui_optional() -> bool {
        false
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String>;
}

impl OpenUIFromValue for String {
    fn openui_type_name() -> String {
        "string".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "string" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        value
            .and_then(Value::as_opt_string)
            .ok_or_else(|| "expected string".into())
    }
}

impl OpenUIFromValue for bool {
    fn openui_type_name() -> String {
        "boolean".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "boolean" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        value
            .and_then(Value::as_bool)
            .ok_or_else(|| "expected boolean".into())
    }
}

impl OpenUIFromValue for f64 {
    fn openui_type_name() -> String {
        "number".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "number" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        value
            .and_then(Value::as_f64)
            .ok_or_else(|| "expected number".into())
    }
}

impl OpenUIFromValue for i64 {
    fn openui_type_name() -> String {
        "number".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "integer" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        let n = value
            .and_then(Value::as_f64)
            .ok_or_else(|| "expected integer".to_string())?;
        if !n.is_finite() || n.fract() != 0.0 || n < (i64::MIN as f64) || n >= 9223372036854775808.0
        {
            return Err(format!("expected finite integer, got {n}"));
        }
        Ok(n as i64)
    }
}

impl OpenUIFromValue for usize {
    fn openui_type_name() -> String {
        "number".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "integer" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        let n = value
            .and_then(Value::as_f64)
            .ok_or_else(|| "expected non-negative integer".to_string())?;
        if !n.is_finite() || n.fract() != 0.0 || n < 0.0 || n >= (usize::MAX as f64) {
            return Err(format!("expected finite non-negative integer, got {n}"));
        }
        Ok(n as usize)
    }
}

impl OpenUIFromValue for Value {
    fn openui_type_name() -> String {
        "any".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({})
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        Ok(value.cloned().unwrap_or(Value::Null))
    }
}

impl OpenUIFromValue for ElementNode {
    fn openui_type_name() -> String {
        "Element".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "type": "object" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        match value.map(Value::unwrap_binding) {
            Some(Value::Element(el)) => Ok(el.clone()),
            _ => Err("expected Element".into()),
        }
    }
}

impl OpenUIFromValue for ActionPlan {
    fn openui_type_name() -> String {
        "Action".into()
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({ "$ref": "#/$defs/ActionExpression" })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        match value.map(Value::unwrap_binding) {
            Some(Value::Action(plan)) => Ok(plan.clone()),
            _ => Err("expected Action".into()),
        }
    }
}

impl<T: OpenUIFromValue> OpenUIFromValue for Option<T> {
    fn openui_type_name() -> String {
        T::openui_type_name()
    }
    fn openui_prop_json_schema() -> JsonValue {
        T::openui_prop_json_schema()
    }
    fn is_openui_optional() -> bool {
        true
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        match value.map(Value::unwrap_binding) {
            None | Some(Value::Null) => Ok(None),
            Some(v) => T::from_openui_value(Some(v)).map(Some),
        }
    }
}

impl<T: OpenUIFromValue> OpenUIFromValue for Vec<T> {
    fn openui_type_name() -> String {
        format!("{}[]", T::openui_type_name())
    }
    fn openui_prop_json_schema() -> JsonValue {
        json!({
            "type": "array",
            "items": T::openui_prop_json_schema(),
        })
    }
    fn from_openui_value(value: Option<&Value>) -> Result<Self, String> {
        match value.map(Value::unwrap_binding) {
            Some(Value::Array(items)) => items
                .iter()
                .map(|i| T::from_openui_value(Some(i)))
                .collect(),
            _ => Err("expected array".into()),
        }
    }
}

/// Implemented via `#[derive(OpenUIComponent)]` for strongly-typed custom GPUI components.
pub trait OpenUIComponentProps: Sized {
    fn component_name() -> &'static str;
    fn component_schema() -> ComponentSchema;
    fn component_json_schema() -> JsonValue;
    fn from_element_node(node: &ElementNode) -> Result<Self, String>;
}
