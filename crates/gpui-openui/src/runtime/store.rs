use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use indexmap::IndexMap;

use crate::value::Value;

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
    pub(crate) query_last_args: HashMap<String, IndexMap<String, Value>>,
    /// Mutation status snapshots keyed by statement id.
    mutation_status: HashMap<String, Value>,
}

impl StateStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Sync declared defaults from the latest parse pass.
    /// While streaming, partial `$var` declarations converge to their final default until
    /// explicitly modified by the user via `set()`, and stale partial prefixes are pruned.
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
