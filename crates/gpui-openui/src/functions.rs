use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;

use crate::value::{Value, format_number};

/// Signature for a custom synchronous pure `@Function` registered by the host app.
pub type CustomFn = Arc<dyn Fn(&[Value]) -> Result<Value, String> + Send + Sync>;

/// Metadata + implementation of a custom `@Function`.
#[derive(Clone)]
pub struct FunctionDef {
    pub name: String,
    pub signature: String,
    pub description: String,
    pub func: CustomFn,
}

/// Registry holding host-defined custom `@Function` implementations alongside OpenUI Lang 1.0 built-ins.
#[derive(Clone, Default)]
pub struct FunctionRegistry {
    custom: HashMap<String, FunctionDef>,
}

impl FunctionRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register a custom `@Function`. Built-in names take precedence per OpenUI Lang 1.0 spec.
    pub fn register<F>(
        &mut self,
        name: impl Into<String>,
        signature: impl Into<String>,
        description: impl Into<String>,
        f: F,
    ) where
        F: Fn(&[Value]) -> Result<Value, String> + Send + Sync + 'static,
    {
        let name = name.into();
        self.custom.insert(
            name.clone(),
            FunctionDef {
                name,
                signature: signature.into(),
                description: description.into(),
                func: Arc::new(f),
            },
        );
    }

    pub fn custom_defs(&self) -> impl Iterator<Item = &FunctionDef> {
        self.custom.values()
    }

    pub fn has(&self, name: &str) -> bool {
        is_builtin_function(name) || self.custom.contains_key(name)
    }

    pub fn has_custom(&self, name: &str) -> bool {
        self.custom.contains_key(name)
    }

    /// Call either a core built-in function (highest precedence), a registered custom function,
    /// or an extended convenience built-in function.
    pub fn call(&self, name: &str, args: &[Value]) -> Option<Result<Value, String>> {
        if let Some(res) = call_core_builtin(name, args) {
            return Some(res);
        }
        if let Some(def) = self.custom.get(name) {
            return Some((def.func)(args));
        }
        call_extended_builtin(name, args)
    }
}

/// Official OpenUI Lang 1.0 core built-in functions (cannot be shadowed by custom functions).
pub fn is_core_builtin_function(name: &str) -> bool {
    matches!(
        name,
        "Count"
            | "Sum"
            | "Avg"
            | "Min"
            | "Max"
            | "First"
            | "Last"
            | "Filter"
            | "Sort"
            | "Round"
            | "Abs"
            | "Floor"
            | "Ceil"
            | "Each"
    )
}

/// Returns true if `name` is a built-in or convenience `@Function`.
pub fn is_builtin_function(name: &str) -> bool {
    is_core_builtin_function(name)
        || matches!(
            name,
            "Format"
                | "If"
                | "Upper"
                | "Lower"
                | "Join"
                | "Length"
                | "Slice"
                | "Concat"
                | "Coalesce"
        )
}

/// Returns true if `name` is one of the OpenUI Lang 1.0 built-in actions.
pub fn is_builtin_action(name: &str) -> bool {
    matches!(
        name,
        "ToAssistant" | "OpenUrl" | "Set" | "SetState" | "Reset" | "Run"
    )
}

fn eval_count(arg: Option<&Value>) -> Value {
    match arg {
        Some(Value::Array(items)) => Value::Number(items.len() as f64),
        Some(Value::String(s)) => Value::Number(s.chars().count() as f64),
        Some(Value::Object(map)) => Value::Number(map.len() as f64),
        _ => Value::Number(0.0),
    }
}

fn call_core_builtin(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let val = match name {
        "Count" => eval_count(args.first()),
        "Sum" => {
            let nums = collect_numbers(args.first());
            Value::Number(nums.into_iter().sum())
        }
        "Avg" => {
            let nums = collect_numbers(args.first());
            if nums.is_empty() {
                Value::Number(0.0)
            } else {
                let len = nums.len() as f64;
                Value::Number(nums.into_iter().sum::<f64>() / len)
            }
        }
        "Min" => {
            let nums = collect_numbers(args.first());
            nums.into_iter()
                .reduce(f64::min)
                .map(Value::Number)
                .unwrap_or(Value::Null)
        }
        "Max" => {
            let nums = collect_numbers(args.first());
            nums.into_iter()
                .reduce(f64::max)
                .map(Value::Number)
                .unwrap_or(Value::Null)
        }
        "First" => match args.first() {
            Some(Value::Array(items)) => items.first().cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Last" => match args.first() {
            Some(Value::Array(items)) => items.last().cloned().unwrap_or(Value::Null),
            _ => Value::Null,
        },
        "Filter" => eval_filter(args),
        "Sort" => eval_sort(args),
        "Round" => {
            let decimals = args
                .get(1)
                .and_then(Value::as_f64)
                .unwrap_or(0.0)
                .clamp(0.0, 12.0) as i32;
            let factor = 10_f64.powi(decimals);
            map_numeric_or_array(args.first(), |n| {
                let r = (n * factor).round() / factor;
                if r.is_finite() { r } else { n }
            })
        }
        "Abs" => map_numeric_or_array(args.first(), f64::abs),
        "Floor" => map_numeric_or_array(args.first(), f64::floor),
        "Ceil" => map_numeric_or_array(args.first(), f64::ceil),
        _ => return None,
    };
    Some(Ok(val))
}

fn call_extended_builtin(name: &str, args: &[Value]) -> Option<Result<Value, String>> {
    let val = match name {
        "Length" => eval_count(args.first()),
        "Format" => eval_format(args),
        "If" => {
            let cond = args.first().map(Value::is_truthy).unwrap_or(false);
            if cond {
                args.get(1).cloned().unwrap_or(Value::Null)
            } else {
                args.get(2).cloned().unwrap_or(Value::Null)
            }
        }
        "Upper" => match args.first().and_then(Value::as_opt_string) {
            Some(s) => Value::String(s.to_uppercase()),
            None => Value::Null,
        },
        "Lower" => match args.first().and_then(Value::as_opt_string) {
            Some(s) => Value::String(s.to_lowercase()),
            None => Value::Null,
        },
        "Join" => {
            let sep = args
                .get(1)
                .and_then(Value::as_opt_string)
                .unwrap_or_else(|| ", ".into());
            match args.first() {
                Some(Value::Array(items)) => {
                    let mut out = String::new();
                    for (idx, item) in items.iter().enumerate() {
                        let piece = item.to_display_string();
                        let extra = piece.len() + if idx > 0 { sep.len() } else { 0 };
                        if out.len().saturating_add(extra) > crate::runtime::MAX_EVAL_STRING_BYTES {
                            return Some(Err(format!(
                                "String byte budget ({} bytes) exceeded in @Join",
                                crate::runtime::MAX_EVAL_STRING_BYTES
                            )));
                        }
                        if idx > 0 {
                            out.push_str(&sep);
                        }
                        out.push_str(&piece);
                    }
                    Value::String(out)
                }
                Some(other) => Value::String(other.to_display_string()),
                None => Value::String(String::new()),
            }
        }
        "Slice" => match args.first() {
            Some(Value::Array(items)) => {
                let start = args.get(1).and_then(Value::as_f64).unwrap_or(0.0).max(0.0) as usize;
                let end = args
                    .get(2)
                    .and_then(Value::as_f64)
                    .map(|n| n.max(0.0) as usize)
                    .unwrap_or(items.len())
                    .min(items.len());
                if start >= end {
                    Value::Array(Vec::new())
                } else {
                    Value::Array(items[start..end].to_vec())
                }
            }
            _ => Value::Array(Vec::new()),
        },
        "Concat" => {
            let mut out = String::new();
            for a in args {
                let piece = a.to_display_string();
                if out.len().saturating_add(piece.len()) > crate::runtime::MAX_EVAL_STRING_BYTES {
                    return Some(Err(format!(
                        "String byte budget ({} bytes) exceeded in @Concat",
                        crate::runtime::MAX_EVAL_STRING_BYTES
                    )));
                }
                out.push_str(&piece);
            }
            Value::String(out)
        }
        "Coalesce" => args
            .iter()
            .find(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Null),
        _ => return None,
    };

    Some(Ok(val))
}

fn collect_numbers(val: Option<&Value>) -> Vec<f64> {
    match val {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_f64).collect(),
        Some(other) => other.as_f64().into_iter().collect(),
        None => Vec::new(),
    }
}

fn map_numeric_or_array<F: Fn(f64) -> f64>(val: Option<&Value>, f: F) -> Value {
    match val {
        Some(Value::Array(items)) => Value::Array(
            items
                .iter()
                .map(|v| {
                    v.as_f64()
                        .map(|n| Value::Number(f(n)))
                        .unwrap_or(Value::Null)
                })
                .collect(),
        ),
        Some(other) => other
            .as_f64()
            .map(|n| Value::Number(f(n)))
            .unwrap_or(Value::Null),
        None => Value::Null,
    }
}

fn eval_filter(args: &[Value]) -> Value {
    let Some(Value::Array(items)) = args.first() else {
        return Value::Array(Vec::new());
    };
    let field = args
        .get(1)
        .and_then(Value::as_opt_string)
        .unwrap_or_default();
    let op = args
        .get(2)
        .and_then(Value::as_opt_string)
        .unwrap_or_else(|| "==".into());
    let target = args.get(3).cloned().unwrap_or(Value::Null);

    let filtered: Vec<Value> = items
        .iter()
        .filter(|item| {
            let actual = extract_field(item, &field);
            matches_filter(&actual, &op, &target)
        })
        .cloned()
        .collect();
    Value::Array(filtered)
}

fn eval_sort(args: &[Value]) -> Value {
    let Some(first) = args.first() else {
        return Value::Array(Vec::new());
    };
    // Per evaluation/008-builtin-sort-locale: non-array input returns unchanged.
    let Value::Array(items) = first else {
        return first.clone();
    };
    let field = args
        .get(1)
        .and_then(Value::as_opt_string)
        .unwrap_or_default();
    let desc = args
        .get(2)
        .and_then(Value::as_opt_string)
        .map(|s| s.eq_ignore_ascii_case("desc"))
        .unwrap_or(false);

    // Precompute total-ordered `SortKey`s so transitivity & reflexivity hold by construction.
    let mut keyed: Vec<(SortKey, Value)> = items
        .iter()
        .map(|item| {
            let v = if field.is_empty() {
                item.clone()
            } else {
                extract_field(item, &field)
            };
            (SortKey::from_value(&v), item.clone())
        })
        .collect();

    keyed.sort_by(|(ka, _), (kb, _)| {
        let ord = ka.cmp(kb);
        if desc { ord.reverse() } else { ord }
    });

    Value::Array(keyed.into_iter().map(|(_, v)| v).collect())
}

/// Wrapper providing a strict total order on `f64` (normalizing `-0.0` to `+0.0`).
#[derive(Debug, Clone, Copy)]
struct TotalF64(f64);

impl PartialEq for TotalF64 {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}
impl Eq for TotalF64 {}

impl PartialOrd for TotalF64 {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for TotalF64 {
    fn cmp(&self, other: &Self) -> Ordering {
        let a = if self.0 == 0.0 { 0.0 } else { self.0 };
        let b = if other.0 == 0.0 { 0.0 } else { other.0 };
        a.total_cmp(&b)
    }
}

/// Natural-sort chunk providing a strict total order across mixed digit and text runs.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum NatChunk {
    /// Digit run compared numerically: `(significant_len, significant_digits, raw_len)`.
    Num(usize, String, usize),
    /// Accent-folded lowercase non-digit run.
    Text(String),
}

/// Strict total-order sort key guaranteeing Rust 2024 `slice::sort_by` can never panic.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum SortKey {
    Null,
    Number(TotalF64),
    Text {
        chunks: Vec<NatChunk>,
        /// Secondary tie-breaker: lowercase before uppercase (`"b" < "B"`).
        secondary: Vec<(bool, char)>,
        raw: String,
    },
}

impl SortKey {
    fn from_value(v: &Value) -> Self {
        match v.unwrap_binding() {
            Value::Null => SortKey::Null,
            Value::Number(n) => SortKey::Number(TotalF64(*n)),
            other => {
                let raw = other.to_display_string();
                let chunks = tokenize_natural(&raw);
                let secondary = raw.chars().map(|c| (c.is_uppercase(), c)).collect();
                SortKey::Text {
                    chunks,
                    secondary,
                    raw,
                }
            }
        }
    }
}

fn tokenize_natural(s: &str) -> Vec<NatChunk> {
    let mut chunks = Vec::new();
    let mut chars = s.chars().peekable();
    while let Some(&ch) = chars.peek() {
        if ch.is_ascii_digit() {
            let mut digits = String::new();
            while let Some(&c) = chars.peek() {
                if c.is_ascii_digit() {
                    digits.push(c);
                    chars.next();
                } else {
                    break;
                }
            }
            let raw_len = digits.len();
            let trimmed = digits.trim_start_matches('0');
            let sig = if trimmed.is_empty() { "0" } else { trimmed };
            chunks.push(NatChunk::Num(sig.len(), sig.to_string(), raw_len));
        } else {
            let mut text = String::new();
            while let Some(&c) = chars.peek() {
                if !c.is_ascii_digit() {
                    text.push(fold_base_char(c));
                    chars.next();
                } else {
                    break;
                }
            }
            chunks.push(NatChunk::Text(text));
        }
    }
    chunks
}

fn fold_base_char(c: char) -> char {
    match c.to_lowercase().next().unwrap_or(c) {
        'á' | 'à' | 'â' | 'ä' | 'ã' | 'å' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'í' | 'ì' | 'î' | 'ï' => 'i',
        'ó' | 'ò' | 'ô' | 'ö' | 'õ' => 'o',
        'ú' | 'ù' | 'û' | 'ü' => 'u',
        'ñ' => 'n',
        'ç' => 'c',
        other => other,
    }
}

fn eval_format(args: &[Value]) -> Value {
    let Some(val) = args.first() else {
        return Value::String(String::new());
    };
    let style = args
        .get(1)
        .and_then(Value::as_opt_string)
        .unwrap_or_default();

    if let Some(n) = val.as_f64() {
        let formatted = match style.as_str() {
            "currency" | "usd" | "$" => Some(format!("${}", format_with_commas(n, 0))),
            "currency2" => Some(format!("${}", format_with_commas(n, 2))),
            "percent" | "%" => {
                let pct = if n.abs() <= 1.0 { n * 100.0 } else { n };
                Some(format!("{pct:.1}%"))
            }
            "compact" => {
                let abs = n.abs();
                Some(if abs >= 1_000_000.0 {
                    format!("{:.1}M", n / 1_000_000.0)
                } else if abs >= 1_000.0 {
                    format!("{:.1}K", n / 1_000.0)
                } else {
                    format_number(n)
                })
            }
            "number" | "comma" => Some(format_with_commas(n, 0)),
            _ => None,
        };
        if let Some(s) = formatted {
            return Value::String(s);
        }
    }

    if style.contains("{}") {
        Value::String(style.replacen("{}", &val.to_display_string(), 1))
    } else {
        Value::String(val.to_display_string())
    }
}

fn format_with_commas(n: f64, decimals: usize) -> String {
    let neg = n.is_sign_negative();
    let abs = n.abs();
    let fixed = format!("{abs:.decimals$}");
    let mut parts = fixed.split('.');
    let int_part = parts.next().unwrap_or("0");
    let frac_part = parts.next();

    let mut rev = String::new();
    for (idx, ch) in int_part.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            rev.push(',');
        }
        rev.push(ch);
    }
    let grouped: String = rev.chars().rev().collect();

    let mut res = if neg { format!("-{grouped}") } else { grouped };
    if let Some(frac) = frac_part {
        res.push('.');
        res.push_str(frac);
    }
    res
}

fn extract_field(item: &Value, field: &str) -> Value {
    if field.is_empty() {
        return item.clone();
    }
    let mut cur = item;
    for part in field.split('.') {
        match cur {
            Value::Object(map) => match map.get(part) {
                Some(v) => cur = v,
                None => return Value::Null,
            },
            Value::Array(arr) => {
                if let Ok(idx) = part.parse::<usize>()
                    && let Some(v) = arr.get(idx)
                {
                    cur = v;
                } else {
                    return Value::Null;
                }
            }
            _ => return Value::Null,
        }
    }
    cur.clone()
}

fn matches_filter(actual: &Value, op: &str, target: &Value) -> bool {
    match op {
        "==" => values_equal(actual, target),
        "!=" => !values_equal(actual, target),
        ">" => compare_values(actual, target).is_gt(),
        "<" => compare_values(actual, target).is_lt(),
        ">=" => compare_values(actual, target).is_ge(),
        "<=" => compare_values(actual, target).is_le(),
        "contains" => {
            let hay = actual.to_display_string().to_lowercase();
            let needle = target.to_display_string().to_lowercase();
            hay.contains(&needle)
        }
        _ => false,
    }
}

/// Loose equality per OpenUI Lang 1.0 (`evaluation/005-op-coerce-values`):
/// `5 == "5"` -> true, `"" == 0` -> true, `null == 0` -> false, `null == null` -> true.
pub fn values_equal(a: &Value, b: &Value) -> bool {
    match (a.unwrap_binding(), b.unwrap_binding()) {
        (Value::Null, Value::Null) => true,
        (Value::Null, _) | (_, Value::Null) => false,
        (Value::Bool(x), Value::Bool(y)) => x == y,
        (Value::Number(x), Value::Number(y)) => (x - y).abs() < 1e-9,
        (Value::String(x), Value::String(y)) => x == y,
        (Value::Number(x), Value::String(y)) | (Value::String(y), Value::Number(x)) => {
            let trimmed = y.trim();
            if trimmed.is_empty() {
                *x == 0.0
            } else {
                trimmed
                    .parse::<f64>()
                    .map(|p| (x - p).abs() < 1e-9)
                    .unwrap_or(false)
            }
        }
        (Value::Bool(x), Value::Number(y)) | (Value::Number(y), Value::Bool(x)) => {
            let bx = if *x { 1.0 } else { 0.0 };
            (bx - y).abs() < 1e-9
        }
        (x, y) => x == y,
    }
}

pub fn compare_values(a: &Value, b: &Value) -> Ordering {
    if let (Some(na), Some(nb)) = (a.as_f64(), b.as_f64()) {
        return TotalF64(na).cmp(&TotalF64(nb));
    }
    let sa = a.to_display_string().to_lowercase();
    let sb = b.to_display_string().to_lowercase();
    sa.cmp(&sb)
}
