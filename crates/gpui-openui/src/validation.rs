use std::sync::OnceLock;

use indexmap::IndexMap;
use regex::Regex;
use serde_json::Value as JsonValue;

use crate::ast::{ErrorCode, Expr, ParseError, Program};
use crate::registry::ComponentRegistry;
use crate::value::{ActionStep, ElementNode, Value, format_number};

fn bindable_prop_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"(\w+)\??:\s*\$binding<").expect("valid static regex"))
}

fn email_regex() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("valid static regex"))
}

/// OpenUI Lang 1.0 JSON Schema wrapper (e.g. loaded from `spec/fixtures/1.0/library.json`).
#[derive(Debug, Clone)]
pub struct LibrarySchema {
    pub root: String,
    pub defs: IndexMap<String, JsonValue>,
    pub functions: IndexMap<String, JsonValue>,
    pub actions: IndexMap<String, JsonValue>,
    pub bindable_props: IndexMap<String, Vec<String>>,
}

impl LibrarySchema {
    /// Parse an upstream OpenUI Lang 1.0 `library.json` specification.
    pub fn from_library_json(spec: &JsonValue) -> Result<Self, String> {
        let root = spec
            .get("root")
            .and_then(JsonValue::as_str)
            .unwrap_or("Stack")
            .to_string();

        let schema = spec
            .get("schema")
            .ok_or_else(|| "missing `schema` object".to_string())?;

        let mut defs = IndexMap::new();
        if let Some(obj) = schema.get("$defs").and_then(JsonValue::as_object) {
            for (k, v) in obj {
                defs.insert(k.clone(), v.clone());
            }
        }

        let mut functions = IndexMap::new();
        if let Some(obj) = schema.get("functions").and_then(JsonValue::as_object) {
            for (k, v) in obj {
                functions.insert(k.clone(), v.clone());
            }
        }

        let mut actions = IndexMap::new();
        if let Some(obj) = schema.get("actions").and_then(JsonValue::as_object) {
            for (k, v) in obj {
                actions.insert(k.clone(), v.clone());
            }
        }

        let mut bindable_props = IndexMap::new();
        let re = bindable_prop_regex();
        if let Some(comps) = spec.get("components").and_then(JsonValue::as_object) {
            for (cname, info) in comps {
                let sig = info
                    .get("signature")
                    .and_then(JsonValue::as_str)
                    .unwrap_or("");
                let mut props = Vec::new();
                for cap in re.captures_iter(sig) {
                    if let Some(m) = cap.get(1) {
                        props.push(m.as_str().to_string());
                    }
                }
                if !props.is_empty() {
                    bindable_props.insert(cname.clone(), props);
                }
            }
        }

        Ok(Self {
            root,
            defs,
            functions,
            actions,
            bindable_props,
        })
    }

    pub fn has_component(&self, name: &str) -> bool {
        self.defs.contains_key(name)
    }

    pub fn is_bindable(&self, component: &str, prop: &str) -> bool {
        self.bindable_props
            .get(component)
            .is_some_and(|list| list.iter().any(|p| p == prop))
    }

    pub fn component_prop_entries(&self, name: &str) -> Vec<(String, JsonValue, bool)> {
        self.defs
            .get(name)
            .map(extract_object_schema_entries)
            .unwrap_or_default()
    }

    pub fn function_param_entries(&self, name: &str) -> Option<Vec<(String, JsonValue, bool)>> {
        let params = self.functions.get(name)?.get("params")?;
        Some(extract_object_schema_entries(params))
    }

    pub fn action_param_names(&self, name: &str) -> Vec<String> {
        self.actions
            .get(name)
            .and_then(|a| a.get("params"))
            .and_then(|p| p.get("properties"))
            .and_then(JsonValue::as_object)
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }
}

fn extract_object_schema_entries(obj: &JsonValue) -> Vec<(String, JsonValue, bool)> {
    let required_set: Vec<&str> = obj
        .get("required")
        .and_then(JsonValue::as_array)
        .map(|a| a.iter().filter_map(JsonValue::as_str).collect())
        .unwrap_or_default();

    let mut out = Vec::new();
    if let Some(props) = obj.get("properties").and_then(JsonValue::as_object) {
        for (k, v) in props {
            let req = required_set.iter().any(|r| r == k);
            out.push((k.clone(), v.clone(), req));
        }
    }
    out
}

fn json_values_match(a: &JsonValue, b: &JsonValue) -> bool {
    match (a, b) {
        (JsonValue::Number(na), JsonValue::Number(nb)) => match (na.as_f64(), nb.as_f64()) {
            (Some(fa), Some(fb)) => fa == fb,
            _ => na == nb,
        },
        _ => a == b,
    }
}

/// Validate a value against a JSON Schema prop descriptor (used by strict OpenUI 1.0 conformance).
pub fn value_matches_schema(val: &Value, prop_schema: &JsonValue, lib: &LibrarySchema) -> bool {
    if val.is_null() {
        return false;
    }

    // State binding satisfies the underlying type of bindable props.
    if matches!(val, Value::StateBinding(_)) {
        return true;
    }

    // `$ref`
    if let Some(r) = prop_schema.get("$ref").and_then(JsonValue::as_str) {
        let target = r.trim_start_matches("#/$defs/");
        if target == "ActionExpression" {
            return matches!(val, Value::Action(_));
        }
        if lib.has_component(target) {
            return matches!(val, Value::Element(el) if el.component == target);
        }
        return true;
    }

    // `anyOf` / `oneOf`
    for key in ["anyOf", "oneOf"] {
        if let Some(variants) = prop_schema.get(key).and_then(JsonValue::as_array) {
            // Action-restricted slots accept any ActionExpression at runtime per OpenUI 1.0 spec.
            let is_action_union = variants.iter().any(|v| {
                v.get("$ref").and_then(JsonValue::as_str).is_some_and(|r| {
                    let t = r
                        .trim_start_matches("#/$defs/")
                        .trim_start_matches("#/actions/");
                    r.contains("/actions/")
                        || r.ends_with("ActionExpression")
                        || lib.actions.contains_key(t)
                        || crate::functions::is_builtin_action(t)
                })
            });
            if is_action_union && matches!(val, Value::Action(_)) {
                return true;
            }
            return variants.iter().any(|v| value_matches_schema(val, v, lib));
        }
    }

    // `enum`
    if let Some(enum_vals) = prop_schema.get("enum").and_then(JsonValue::as_array) {
        let j = val.to_json();
        return enum_vals.iter().any(|e| json_values_match(e, &j));
    }

    // `const`
    if let Some(c) = prop_schema.get("const") {
        return json_values_match(&val.to_json(), c);
    }

    match prop_schema.get("type").and_then(JsonValue::as_str) {
        Some("string") => matches!(val, Value::String(_)),
        Some("number") => matches!(val, Value::Number(n) if n.is_finite()),
        Some("integer") => matches!(val, Value::Number(n) if n.is_finite() && n.fract() == 0.0),
        Some("boolean") => matches!(val, Value::Bool(_)),
        Some("array") => matches!(val, Value::Array(_)),
        Some("object") => matches!(val, Value::Object(_)),
        _ => true,
    }
}

/// True if a JSON schema node expects a component (`$ref` to `$defs/<Component>` or union of components).
pub fn schema_expects_component(schema: &JsonValue, lib: &LibrarySchema) -> bool {
    if let Some(r) = schema.get("$ref").and_then(JsonValue::as_str) {
        let target = r.trim_start_matches("#/$defs/");
        return lib.has_component(target);
    }
    for key in ["anyOf", "oneOf"] {
        if let Some(variants) = schema.get(key).and_then(JsonValue::as_array)
            && !variants.is_empty()
            && variants.iter().all(|v| schema_expects_component(v, lib))
        {
            return true;
        }
    }
    false
}

/// OpenUI Lang 1.0 form field validation (`state/005-validation-rules`).
/// Returns `None` when valid, or `Some(error_message)` when invalid.
pub fn validate_field(value: &JsonValue, rules: &JsonValue) -> Option<String> {
    let obj = rules.as_object()?;

    let is_empty = match value {
        JsonValue::Null => true,
        JsonValue::String(s) => s.trim().is_empty(),
        JsonValue::Array(a) => a.is_empty(),
        _ => false,
    };

    if obj.get("required").and_then(JsonValue::as_bool) == Some(true) && is_empty {
        return Some("This field is required".into());
    }

    // Non-required empty values pass format/range checks.
    if is_empty {
        return None;
    }

    let as_str = match value {
        JsonValue::String(s) => Some(s.as_str()),
        _ => None,
    };

    if obj.get("email").and_then(JsonValue::as_bool) == Some(true) {
        let s = as_str.unwrap_or("");
        if !email_regex().is_match(s) {
            return Some("Invalid email address".into());
        }
    }

    if obj.get("url").and_then(JsonValue::as_bool) == Some(true) {
        let s = as_str.unwrap_or("");
        let ok = (s.starts_with("http://") || s.starts_with("https://"))
            && !s.contains(char::is_whitespace);
        if !ok {
            return Some("Invalid URL".into());
        }
    }

    if obj.get("numeric").and_then(JsonValue::as_bool) == Some(true) {
        let ok = match value {
            JsonValue::Number(_) => true,
            JsonValue::String(s) => parse_js_float_prefix(s).is_some(),
            _ => false,
        };
        if !ok {
            return Some("Must be numeric".into());
        }
    }

    if let Some(min_len) = obj.get("minLength").and_then(JsonValue::as_u64) {
        if let Some(s) = as_str
            && (s.chars().count() as u64) < min_len
        {
            return Some(format!("Minimum length is {min_len}"));
        }
        if let JsonValue::Array(a) = value
            && !a.is_empty()
            && (a.len() as u64) < min_len
        {
            return Some(format!("Minimum length is {min_len}"));
        }
    }

    if let Some(max_len) = obj.get("maxLength").and_then(JsonValue::as_u64) {
        if let Some(s) = as_str
            && (s.chars().count() as u64) > max_len
        {
            return Some(format!("Maximum length is {max_len}"));
        }
        if let JsonValue::Array(a) = value
            && (a.len() as u64) > max_len
        {
            return Some(format!("Maximum length is {max_len}"));
        }
    }

    if let Some(min_val) = obj.get("min").and_then(JsonValue::as_f64) {
        let num = match value {
            JsonValue::Number(n) => n.as_f64(),
            JsonValue::String(s) => parse_js_float_prefix(s),
            _ => None,
        };
        if let Some(n) = num
            && n < min_val
        {
            return Some(format!("Must be at least {min_val}"));
        }
    }

    if let Some(max_val) = obj.get("max").and_then(JsonValue::as_f64) {
        let num = match value {
            JsonValue::Number(n) => n.as_f64(),
            JsonValue::String(s) => parse_js_float_prefix(s),
            _ => None,
        };
        if let Some(n) = num
            && n > max_val
        {
            return Some(format!("Must be at most {max_val}"));
        }
    }

    if let Some(pat) = obj.get("pattern").and_then(JsonValue::as_str)
        && let Ok(re) = Regex::new(pat)
    {
        let s = as_str.unwrap_or("");
        if !re.is_match(s) {
            return Some("Value does not match pattern".into());
        }
    }

    None
}

fn parse_js_float_prefix(s: &str) -> Option<f64> {
    let trimmed = s.trim_start();
    let mut end = 0usize;
    let bytes = trimmed.as_bytes();
    if end < bytes.len() && (bytes[end] == b'+' || bytes[end] == b'-') {
        end += 1;
    }
    let mut saw_digit = false;
    while end < bytes.len() && bytes[end].is_ascii_digit() {
        saw_digit = true;
        end += 1;
    }
    if end < bytes.len() && bytes[end] == b'.' {
        end += 1;
        while end < bytes.len() && bytes[end].is_ascii_digit() {
            saw_digit = true;
            end += 1;
        }
    }
    if !saw_digit {
        return None;
    }
    trimmed[..end].parse::<f64>().ok()
}

/// Serialize an evaluated `ElementNode` tree back into canonical OpenUI Lang 1.0 text
/// (supports `grammar/010-roundtrip-tree`).
pub fn serialize_to_openui(root: &ElementNode, registry: &ComponentRegistry) -> String {
    format!("root = {}\n", serialize_element(root, registry))
}

fn serialize_element(node: &ElementNode, registry: &ComponentRegistry) -> String {
    let prop_names: Vec<String> = if let Some(schema) = registry.schema(&node.component) {
        schema.props.iter().map(|p| p.name.clone()).collect()
    } else {
        node.props.keys().cloned().collect()
    };

    let mut args: Vec<String> = prop_names
        .iter()
        .map(|k| match node.props.get(k) {
            Some(v) => serialize_value(v, registry),
            None => "null".to_string(),
        })
        .collect();

    while args.last().is_some_and(|a| a == "null") {
        args.pop();
    }

    format!("{}({})", node.component, args.join(", "))
}

fn serialize_value(val: &Value, registry: &ComponentRegistry) -> String {
    match val {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => format_number(*n),
        Value::String(s) => serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into()),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(|i| serialize_value(i, registry)).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| {
                    let key = serde_json::to_string(k).unwrap_or_else(|_| format!("\"{k}\""));
                    format!("{key}: {}", serialize_value(v, registry))
                })
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        Value::Element(el) => serialize_element(el, registry),
        Value::StateBinding(b) => format!("${}", b.name),
        Value::Action(plan) => {
            let parts: Vec<String> = plan
                .steps
                .iter()
                .map(|s| match s {
                    ActionStep::ToAssistant {
                        message, context, ..
                    } => {
                        let m = serde_json::to_string(message).unwrap_or_default();
                        match context {
                            Some(c) if !c.is_null() => {
                                format!("@ToAssistant({m}, {})", serialize_value(c, registry))
                            }
                            _ => format!("@ToAssistant({m})"),
                        }
                    }
                    ActionStep::OpenUrl { url, .. } => {
                        format!(
                            "@OpenUrl({})",
                            serde_json::to_string(url).unwrap_or_default()
                        )
                    }
                    ActionStep::SetState { target, value, .. } => {
                        format!("@Set(${target}, {})", serialize_value(value, registry))
                    }
                    ActionStep::ResetState { targets } => {
                        let ts: Vec<String> = targets.iter().map(|t| format!("${t}")).collect();
                        format!("@Reset({})", ts.join(", "))
                    }
                    ActionStep::Run { statement_id } => {
                        format!("@Run({statement_id})")
                    }
                    ActionStep::Custom { name, raw_args, .. } => {
                        let a: Vec<String> = raw_args
                            .iter()
                            .map(|v| serialize_value(v, registry))
                            .collect();
                        format!("@{name}({})", a.join(", "))
                    }
                })
                .collect();
            format!("Action([{}])", parts.join(", "))
        }
    }
}

/// Check if an AST expression is a literal (contains no `$state`, `Ref`, or `@Call`),
/// used for compile-time validation of custom function literal arguments (`errors/014`).
pub fn is_literal_expr(expr: &Expr) -> bool {
    is_literal_expr_bounded(expr, 0)
}

fn is_literal_expr_bounded(expr: &Expr, depth: usize) -> bool {
    if depth >= 128 {
        return false;
    }
    match expr {
        Expr::Null | Expr::Bool(_) | Expr::Number(_) | Expr::String(_) => true,
        Expr::Array(_) | Expr::Object(_) | Expr::Unary { .. } | Expr::Binary { .. } => {
            let mut all_ok = true;
            expr.for_each_child(|child| {
                if all_ok && !is_literal_expr_bounded(child, depth + 1) {
                    all_ok = false;
                }
            });
            all_ok
        }
        _ => false,
    }
}

/// Collect diagnostic errors for inline reserved `Query`/`Mutation` calls inside component arrays.
pub fn has_inline_reserved(expr: &Expr) -> bool {
    matches!(expr, Expr::ComponentCall { name, .. } if name == "Query" || name == "Mutation")
}

/// Helper to create a structured OpenUI 1.0 schema error object.
pub fn schema_error(
    code: ErrorCode,
    msg: impl Into<String>,
    statement_id: Option<String>,
    component: Option<&str>,
    path: Option<String>,
) -> ParseError {
    let mut err = ParseError::simple(code, msg, statement_id, None).with_source("parser");
    if let Some(c) = component {
        err = err.with_component(c);
    }
    if let Some(p) = path {
        err = err.with_path(p);
    }
    err
}

/// Determine whether a `Program` has any inline reserved error in a component-slot expression.
pub fn statement_has_unresolved_root(program: &Program) -> bool {
    matches!(
        program.statements.get("root").map(|s| &s.expr),
        Some(Expr::Ref(r)) if !program.statements.contains_key(r)
    )
}
