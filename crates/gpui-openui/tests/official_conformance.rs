use std::collections::{BTreeSet, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gpui_openui::{
    ActionEvent, ActionStep, ComponentRegistry, ElementNode, LibrarySchema, ParseError, Program,
    StateStore, StreamingParser, ToolProvider, Value, evaluate_program_with_schema,
    execute_action_plan, merge_programs, parse, serialize_to_openui, validate_field,
};
use indexmap::IndexMap;
use serde_json::{Map as JsonMap, Value as JsonValue, json};

fn fixtures_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/1.0")
}

fn load_test_library() -> (LibrarySchema, ComponentRegistry) {
    let raw = fs::read_to_string(fixtures_dir().join("library.json")).expect("read library.json");
    let spec: JsonValue = serde_json::from_str(&raw).expect("parse library.json");
    let schema = LibrarySchema::from_library_json(&spec).expect("build LibrarySchema");

    let mut reg = ComponentRegistry::empty(&schema.root);
    // Register schemas from library.json for serialization roundtrip support.
    for (cname, _) in &schema.defs {
        let mut cs = gpui_openui::ComponentSchema::new(cname.clone(), "Conformance", "");
        for (pname, _, req) in schema.component_prop_entries(cname) {
            let mut ps = if req {
                gpui_openui::PropSchema::required(pname.clone(), "any")
            } else {
                gpui_openui::PropSchema::optional(pname.clone(), "any")
            };
            if schema.is_bindable(cname, &pname) {
                ps = ps.reactive();
            }
            cs = cs.prop(ps);
        }
        reg.register_schema(cs);
    }

    // Register `library.json`'s custom `@Upper(text)` function.
    reg.register_function(
        "Upper",
        "@Upper(text: string) -> string",
        "Converts text to uppercase",
        |args| {
            let s = args
                .first()
                .map(Value::to_display_string)
                .unwrap_or_default();
            Ok(Value::String(s.to_uppercase()))
        },
    );

    (schema, reg)
}

fn summarize_action(step: &ActionStep, schema: &LibrarySchema) -> JsonValue {
    match step {
        ActionStep::ToAssistant {
            message, context, ..
        } => {
            let args = match context {
                Some(c) if !c.is_null() => vec![json!(message), summarize_value(c, schema)],
                _ => vec![json!(message)],
            };
            json!({ "action": "ToAssistant", "args": args })
        }
        ActionStep::OpenUrl { url, .. } => json!({ "action": "OpenUrl", "args": [url] }),
        ActionStep::SetState { target, value, .. } => {
            json!({ "action": "Set", "args": [format!("${target}"), summarize_value(value, schema)] })
        }
        ActionStep::ResetState { targets } => {
            let ts: Vec<String> = targets.iter().map(|t| format!("${t}")).collect();
            json!({ "action": "Reset", "args": ts })
        }
        ActionStep::Run { statement_id } => json!({ "action": "Run", "args": [statement_id] }),
        ActionStep::Custom {
            name,
            params,
            raw_args,
            ..
        } => {
            let keys = schema.action_param_names(name);
            let args: Vec<JsonValue> = if !keys.is_empty() {
                keys.iter()
                    .map(|k| {
                        params
                            .get(k)
                            .map(|v| summarize_value(v, schema))
                            .unwrap_or(JsonValue::Null)
                    })
                    .collect()
            } else {
                raw_args
                    .iter()
                    .map(|v| summarize_value(v, schema))
                    .collect()
            };
            json!({ "action": name, "args": args })
        }
    }
}

fn summarize_element(el: &ElementNode, schema: &LibrarySchema) -> JsonValue {
    let mut props = JsonMap::new();
    for (k, v) in &el.props {
        if !v.is_null() {
            props.insert(k.clone(), summarize_value(v, schema));
        }
    }
    json!({
        "type": el.component,
        "props": props,
    })
}

fn summarize_value(v: &Value, schema: &LibrarySchema) -> JsonValue {
    match v {
        Value::Null => JsonValue::Null,
        Value::Bool(b) => JsonValue::Bool(*b),
        Value::Number(n) => {
            if (*n - n.trunc()).abs() < 1e-12 && n.abs() < 1e15 {
                json!(*n as i64)
            } else {
                json!(n)
            }
        }
        Value::String(s) => JsonValue::String(s.clone()),
        Value::Array(items) => {
            JsonValue::Array(items.iter().map(|i| summarize_value(i, schema)).collect())
        }
        Value::Object(map) => {
            let mut obj = JsonMap::new();
            for (k, val) in map {
                obj.insert(k.clone(), summarize_value(val, schema));
            }
            JsonValue::Object(obj)
        }
        Value::Element(el) => summarize_element(el, schema),
        Value::Action(plan) => {
            let actions: Vec<JsonValue> = plan
                .steps
                .iter()
                .map(|s| summarize_action(s, schema))
                .collect();
            json!({ "actions": actions })
        }
        Value::StateBinding(b) => json!({ "$binding": format!("${}", b.name) }),
    }
}

fn error_code_str(err: &ParseError) -> String {
    serde_json::to_value(err.code)
        .ok()
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_default()
}

fn error_to_summary_json(err: &ParseError) -> JsonValue {
    let mut m = JsonMap::new();
    m.insert("code".into(), JsonValue::String(error_code_str(err)));
    if let Some(sid) = &err.statement_id {
        m.insert("statementId".into(), JsonValue::String(sid.clone()));
    }
    if let Some(src) = &err.source {
        m.insert("source".into(), JsonValue::String(src.clone()));
    }
    if let Some(comp) = &err.component {
        m.insert("component".into(), JsonValue::String(comp.clone()));
    }
    if let Some(path) = &err.path {
        m.insert("path".into(), JsonValue::String(path.clone()));
    }
    JsonValue::Object(m)
}

fn claims_match(expected: &[JsonValue], actual: &[JsonValue]) -> bool {
    let mut pool: Vec<JsonValue> = actual.to_vec();
    let mut sorted_exp: Vec<&JsonValue> = expected.iter().collect();
    sorted_exp.sort_by_key(|v| std::cmp::Reverse(v.as_object().map(|o| o.len()).unwrap_or(0)));

    for exp in sorted_exp {
        let Some(exp_obj) = exp.as_object() else {
            return false;
        };
        let found = pool.iter().position(|act| {
            let Some(act_obj) = act.as_object() else {
                return false;
            };
            exp_obj.iter().all(|(k, v)| {
                let av = act_obj.get(k).unwrap_or(&JsonValue::Null);
                av == v
            })
        });
        match found {
            Some(idx) => {
                pool.remove(idx);
            }
            None => return false,
        }
    }
    true
}

#[allow(clippy::too_many_arguments)]
fn check_program_case(
    id: &str,
    program: &Program,
    incomplete: bool,
    parse_errors: &[ParseError],
    expected: &JsonValue,
    statements_override: Option<Vec<String>>,
    schema: &LibrarySchema,
    reg: &ComponentRegistry,
) -> Vec<String> {
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program_with_schema(program, reg, schema, &mut store, &tools, false);

    let mut all_errors: Vec<ParseError> = parse_errors.to_vec();
    all_errors.extend(eval.errors.clone());

    let actual_root = eval
        .root
        .as_ref()
        .map(|r| summarize_element(r, schema))
        .unwrap_or(JsonValue::Null);

    let actual_errors_json: Vec<JsonValue> = all_errors.iter().map(error_to_summary_json).collect();

    let mut actual_state = JsonMap::new();
    for (k, v) in store.all_state() {
        actual_state.insert(format!("${k}"), summarize_value(v, schema));
    }

    let mut diffs = Vec::new();

    if let Some(exp_root) = expected.get("root")
        && &actual_root != exp_root
    {
        diffs.push(format!(
            "root:\n  expected: {exp_root}\n  actual:   {actual_root}"
        ));
    }

    if let Some(exp_errs) = expected.get("errors").and_then(JsonValue::as_array)
        && (exp_errs.len() != actual_errors_json.len()
            || !claims_match(exp_errs, &actual_errors_json))
    {
        diffs.push(format!(
            "errors:\n  expected: {}\n  actual:   {}",
            JsonValue::Array(exp_errs.clone()),
            JsonValue::Array(actual_errors_json.clone())
        ));
    }

    if let Some(exp_err_objs) = expected.get("errorObjects").and_then(JsonValue::as_array)
        && !claims_match(exp_err_objs, &actual_errors_json)
    {
        diffs.push(format!(
            "errorObjects:\n  expected: {}\n  actual:   {}",
            JsonValue::Array(exp_err_objs.clone()),
            JsonValue::Array(actual_errors_json.clone())
        ));
    }

    if let Some(exp_unres) = expected.get("unresolved").and_then(JsonValue::as_array) {
        let want: BTreeSet<String> = exp_unres
            .iter()
            .filter_map(JsonValue::as_str)
            .map(str::to_string)
            .collect();
        let got: BTreeSet<String> = eval.unresolved.iter().cloned().collect();
        if want != got {
            diffs.push(format!("unresolved: expected {want:?}, got {got:?}"));
        }
    }

    if let Some(exp_orph) = expected.get("orphans").and_then(JsonValue::as_array) {
        let want: BTreeSet<String> = exp_orph
            .iter()
            .filter_map(JsonValue::as_str)
            .map(str::to_string)
            .collect();
        let got: BTreeSet<String> = eval.orphaned.iter().cloned().collect();
        if want != got {
            diffs.push(format!("orphans: expected {want:?}, got {got:?}"));
        }
    }

    if let Some(exp_inc) = expected.get("incomplete").and_then(JsonValue::as_bool)
        && exp_inc != incomplete
    {
        diffs.push(format!("incomplete: expected {exp_inc}, got {incomplete}"));
    }

    if let Some(exp_state) = expected.get("state") {
        let got_state = JsonValue::Object(actual_state);
        if exp_state != &got_state {
            diffs.push(format!(
                "state:\n  expected: {exp_state}\n  actual:   {got_state}"
            ));
        }
    }

    if let Some(exp_stmts) = expected.get("statements").and_then(JsonValue::as_array) {
        let want: Vec<String> = exp_stmts
            .iter()
            .filter_map(JsonValue::as_str)
            .map(str::to_string)
            .collect();
        let got = statements_override.unwrap_or_else(|| program.statement_order());
        if want != got {
            diffs.push(format!("statements: expected {want:?}, got {got:?}"));
        }
    }

    // Roundtrip check for `*-roundtrip-*` fixtures (`grammar/010-roundtrip-tree`).
    if id.contains("-roundtrip-")
        && let Some(root_el) = &eval.root
    {
        let serialized = serialize_to_openui(root_el, reg);
        let reparsed = parse(&serialized);
        let mut rt_store = StateStore::new();
        let rt_eval = evaluate_program_with_schema(
            &reparsed.program,
            reg,
            schema,
            &mut rt_store,
            &ToolProvider::new(),
            false,
        );
        let rt_root = rt_eval
            .root
            .as_ref()
            .map(|r| summarize_element(r, schema))
            .unwrap_or(JsonValue::Null);
        if let Some(exp_root) = expected.get("root")
            && &rt_root != exp_root
        {
            diffs.push(format!(
                "roundtrip:\n  serialized: {serialized}\n  expected: {exp_root}\n  got:      {rt_root}"
            ));
        }
    }

    diffs
}

fn find_node_by_id<'a>(
    node: &'a ElementNode,
    target_id: &str,
    enclosing_form: Option<String>,
) -> Option<(&'a ElementNode, Option<String>)> {
    let next_form = if node.component == "Form" {
        node.prop_str("name").or(enclosing_form)
    } else {
        enclosing_form
    };

    if node.id.as_deref() == Some(target_id) {
        return Some((node, next_form));
    }

    for v in node.props.values() {
        if let Some(found) = find_node_in_value(v, target_id, next_form.clone()) {
            return Some(found);
        }
    }
    None
}

fn find_node_in_value<'a>(
    val: &'a Value,
    target_id: &str,
    enclosing_form: Option<String>,
) -> Option<(&'a ElementNode, Option<String>)> {
    match val {
        Value::Element(el) => find_node_by_id(el, target_id, enclosing_form),
        Value::Array(items) => {
            for item in items {
                if let Some(found) = find_node_in_value(item, target_id, enclosing_form.clone()) {
                    return Some(found);
                }
            }
            None
        }
        _ => None,
    }
}

fn action_event_to_expected_json(ev: &ActionEvent, schema: &LibrarySchema) -> JsonValue {
    let mut obj = JsonMap::new();
    obj.insert("type".into(), JsonValue::String(ev.kind.clone()));
    obj.insert(
        "humanFriendlyMessage".into(),
        JsonValue::String(ev.message.clone()),
    );
    if !ev.params.is_empty() {
        let mut pm = JsonMap::new();
        for (k, v) in &ev.params {
            pm.insert(k.clone(), summarize_value(v, schema));
        }
        obj.insert("params".into(), JsonValue::Object(pm));
    }
    if let Some(fn_name) = &ev.form_name {
        obj.insert("formName".into(), JsonValue::String(fn_name.clone()));
    } else {
        obj.insert("formName".into(), JsonValue::Null);
    }
    let mut fs = JsonMap::new();
    for (k, v) in &ev.form_state {
        fs.insert(k.clone(), summarize_value(v, schema));
    }
    obj.insert("formState".into(), JsonValue::Object(fs));
    JsonValue::Object(obj)
}

fn run_interactions_case(
    id: &str,
    program: &Program,
    interactions_json: &JsonValue,
    schema: &LibrarySchema,
    reg: &ComponentRegistry,
) -> Vec<String> {
    let interactions = interactions_json
        .get("interactions")
        .and_then(JsonValue::as_array)
        .cloned()
        .unwrap_or_default();
    let expected = interactions_json
        .get("expected")
        .cloned()
        .unwrap_or(JsonValue::Null);

    let tool_calls: Arc<Mutex<Vec<JsonValue>>> = Arc::new(Mutex::new(Vec::new()));
    let mut tools = ToolProvider::new();

    // Register any mock tools declared in interactions before mounting.
    for step in &interactions {
        if let Some(tool_name) = step.get("tool").and_then(JsonValue::as_str) {
            let result_val =
                Value::from_json(step.get("result").cloned().unwrap_or(JsonValue::Null));
            let calls_ref = tool_calls.clone();
            let tname = tool_name.to_string();
            let schema_clone = schema.clone();
            tools.register(
                tool_name.to_string(),
                move |args: &IndexMap<String, Value>| {
                    let mut args_obj = JsonMap::new();
                    for (k, v) in args {
                        args_obj.insert(k.clone(), summarize_value(v, &schema_clone));
                    }
                    calls_ref.lock().unwrap().push(json!({
                        "tool": tname,
                        "args": args_obj,
                    }));
                    Ok(result_val.clone())
                },
            );
        }
    }

    let mut store = StateStore::new();
    let mut eval = evaluate_program_with_schema(program, reg, schema, &mut store, &tools, true);
    let mut host_events: Vec<JsonValue> = Vec::new();

    for step in &interactions {
        if step.get("tool").is_some() {
            continue;
        }

        if let Some(click_id) = step.get("click").and_then(JsonValue::as_str) {
            if let Some(root) = &eval.root
                && let Some((btn, form_name)) = find_node_by_id(root, click_id, None)
            {
                let label = btn.prop_str("label").unwrap_or_default();
                if let Some(plan) = btn.prop_action("action").cloned() {
                    let fired = execute_action_plan(
                        &plan,
                        &label,
                        form_name.as_deref(),
                        program,
                        reg,
                        &mut store,
                        &tools,
                    );
                    for ev in fired {
                        // Only host-facing events (`continue_conversation`, `open_url`, custom actions)
                        // reach the host `onAction` callback per OpenUI 1.0 spec.
                        if ev.kind != "set_state" && ev.kind != "reset_state" && ev.kind != "run" {
                            host_events.push(action_event_to_expected_json(&ev, schema));
                        }
                    }
                }
            }
            eval = evaluate_program_with_schema(program, reg, schema, &mut store, &tools, true);
        } else if let Some(arr) = step.get("type").and_then(JsonValue::as_array)
            && arr.len() == 2
        {
            let target_id = arr[0].as_str().unwrap_or("");
            let typed_val = Value::from_json(arr[1].clone());
            if let Some(root) = &eval.root
                && let Some((input_el, form_name)) = find_node_by_id(root, target_id, None)
            {
                if let Some(binding) = input_el.prop_binding("value") {
                    store.set(binding, typed_val);
                } else {
                    let field_name = input_el
                        .prop_str("name")
                        .unwrap_or_else(|| target_id.to_string());
                    let ctype = input_el.component.to_lowercase();
                    store.set_form_field_typed(
                        form_name.as_deref(),
                        &field_name,
                        typed_val,
                        &ctype,
                    );
                }
            }
            eval = evaluate_program_with_schema(program, reg, schema, &mut store, &tools, true);
        }
    }

    let mut diffs = Vec::new();

    if let Some(exp_events) = expected.get("events").and_then(JsonValue::as_array) {
        if exp_events.len() != host_events.len() {
            diffs.push(format!(
                "{id} interactions events count: expected {}, got {}\n  expected: {}\n  actual:   {}",
                exp_events.len(),
                host_events.len(),
                JsonValue::Array(exp_events.clone()),
                JsonValue::Array(host_events.clone())
            ));
        } else {
            for (i, (exp, act)) in exp_events.iter().zip(host_events.iter()).enumerate() {
                if let (Some(eo), Some(ao)) = (exp.as_object(), act.as_object()) {
                    for (k, v) in eo {
                        let got = ao.get(k).unwrap_or(&JsonValue::Null);
                        if got != v {
                            diffs.push(format!(
                                "{id} interactions event[{i}].{k}: expected {v}, got {got}"
                            ));
                        }
                    }
                }
            }
        }
    }

    if let Some(exp_state) = expected.get("state") {
        let mut actual_state = JsonMap::new();
        for (k, v) in store.all_state() {
            actual_state.insert(format!("${k}"), summarize_value(v, schema));
        }
        let got_state = JsonValue::Object(actual_state);
        if exp_state != &got_state {
            diffs.push(format!(
                "{id} interactions state:\n  expected: {exp_state}\n  actual:   {got_state}"
            ));
        }
    }

    if let Some(exp_tools) = expected.get("toolCalls").and_then(JsonValue::as_array) {
        let actual_calls = tool_calls.lock().unwrap().clone();
        if exp_tools != &actual_calls {
            diffs.push(format!(
                "{id} interactions toolCalls:\n  expected: {}\n  actual:   {}",
                JsonValue::Array(exp_tools.clone()),
                JsonValue::Array(actual_calls)
            ));
        }
    }

    diffs
}

#[test]
fn official_openui_lang_1_0_conformance_suite() {
    let (schema, reg) = load_test_library();
    let root = fixtures_dir();

    let mut areas: Vec<PathBuf> = fs::read_dir(&root)
        .expect("read fixtures dir")
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_dir())
        .collect();
    areas.sort();

    let mut total_cases = 0usize;
    let mut total_interactions = 0usize;
    let mut failures: Vec<String> = Vec::new();
    let mut counts_by_area: HashMap<String, usize> = HashMap::new();

    for area_dir in areas {
        let area_name = area_dir.file_name().unwrap().to_string_lossy().to_string();
        let mut cases: Vec<PathBuf> = fs::read_dir(&area_dir)
            .expect("read area dir")
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.is_dir())
            .collect();
        cases.sort();

        for case_dir in cases {
            let case_name = case_dir.file_name().unwrap().to_string_lossy().to_string();
            let id = format!("{area_name}/{case_name}");
            total_cases += 1;
            *counts_by_area.entry(area_name.clone()).or_default() += 1;

            // 1. Validation-only case (`state/005-validation-rules`)
            let val_path = case_dir.join("validation.json");
            if val_path.exists() {
                let raw = fs::read_to_string(&val_path).unwrap();
                let doc: JsonValue = serde_json::from_str(&raw).unwrap();
                let cases = doc["cases"].as_array().unwrap();
                for (i, c) in cases.iter().enumerate() {
                    let rules = &c["rules"];
                    let value = &c["value"];
                    let want_valid = c["valid"].as_bool().unwrap();
                    let err = validate_field(value, rules);
                    if err.is_none() != want_valid {
                        failures.push(format!(
                            "{id} case[{i}] rules={rules} value={value}: expected valid={want_valid}, got err={err:?}"
                        ));
                    }
                }
                continue;
            }

            let expected: JsonValue =
                serde_json::from_str(&fs::read_to_string(case_dir.join("expected.json")).unwrap())
                    .unwrap();

            // 2. Streaming chunked case (`streaming/*`)
            let chunks_path = case_dir.join("chunks.json");
            if chunks_path.exists() {
                let chunks: Vec<String> =
                    serde_json::from_str(&fs::read_to_string(&chunks_path).unwrap()).unwrap();
                let mut sp = StreamingParser::new();
                for chunk in &chunks {
                    sp.push(chunk);
                }
                let streamed = sp.finish();
                for d in check_program_case(
                    &id,
                    &streamed.program,
                    streamed.meta.incomplete,
                    &streamed.meta.errors,
                    &expected,
                    None,
                    &schema,
                    &reg,
                ) {
                    failures.push(format!("{id} (streamed): {d}"));
                }

                // Batch equality check (spec section 4: streaming == batch)
                let joined = chunks.join("");
                let batch = parse(&joined);
                for d in check_program_case(
                    &id,
                    &batch.program,
                    batch.meta.incomplete,
                    &batch.meta.errors,
                    &expected,
                    None,
                    &schema,
                    &reg,
                ) {
                    failures.push(format!("{id} (batch): {d}"));
                }
                continue;
            }

            // 3. Editing patch case (`editing/*`)
            let input_src = fs::read_to_string(case_dir.join("input.oui")).unwrap();
            let patch_path = case_dir.join("patch.oui");
            let parsed_program = if patch_path.exists() {
                let patch_src = fs::read_to_string(&patch_path).unwrap();
                let base = parse(&input_src);
                let patch = parse(&patch_src);
                let merged = merge_programs(&base.program, &patch.program);
                for d in check_program_case(
                    &id,
                    &merged,
                    false,
                    &patch.meta.errors,
                    &expected,
                    Some(merged.statement_order()),
                    &schema,
                    &reg,
                ) {
                    failures.push(format!("{id}: {d}"));
                }
                merged
            } else {
                let parsed = parse(&input_src);
                for d in check_program_case(
                    &id,
                    &parsed.program,
                    parsed.meta.incomplete,
                    &parsed.meta.errors,
                    &expected,
                    None,
                    &schema,
                    &reg,
                ) {
                    failures.push(format!("{id}: {d}"));
                }
                parsed.program
            };

            // 4. Level 2 interaction replay (`interactions.json`)
            let inter_path = case_dir.join("interactions.json");
            if inter_path.exists() {
                total_interactions += 1;
                let inter_json: JsonValue =
                    serde_json::from_str(&fs::read_to_string(&inter_path).unwrap()).unwrap();
                for d in run_interactions_case(&id, &parsed_program, &inter_json, &schema, &reg) {
                    failures.push(d);
                }
            }
        }
    }

    eprintln!(
        "Official OpenUI Lang 1.0 conformance: {total_cases} Level-1 fixtures + {total_interactions} Level-2 interaction suites checked ({counts_by_area:?})"
    );

    assert_eq!(total_cases, 59, "expected all 59 upstream 1.0 fixtures");
    assert_eq!(
        total_interactions, 12,
        "expected all 12 upstream Level-2 interaction fixtures"
    );

    if !failures.is_empty() {
        panic!(
            "{} official conformance failure(s):\n{}",
            failures.len(),
            failures.join("\n\n")
        );
    }
}
