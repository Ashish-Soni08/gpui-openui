use gpui_openui::{
    ActionSchema, ComponentRegistry, DEMO_PRESETS, ErrorCode, PromptOptions, PropSchema,
    StateStore, StreamingParser, ToolProvider, Value, evaluate_program, execute_action_plan,
    merge_programs, parse, parse_sse_delta, split_into_llm_tokens,
};
use indexmap::IndexMap;
use pretty_assertions::assert_eq;

fn eval_str(
    src: &str,
) -> (
    gpui_openui::ParseResult,
    gpui_openui::EvalResult,
    StateStore,
) {
    let reg = ComponentRegistry::with_builtins();
    let parsed = parse(src);
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    (parsed, eval, store)
}

#[test]
fn parses_forward_references_and_positional_props() {
    let src = r#"
root = Stack([title, card], "col", "l")
title = Title("Telemetry", "h1", "Live metrics")
card = Card([Stat("Latency", "42 ms", "-12%", "up")])
"#;
    let (parsed, eval, _) = eval_str(src);
    assert!(parsed.meta.errors.is_empty());
    assert!(eval.errors.is_empty());
    let root = eval.root.expect("root element");
    assert_eq!(root.component, "Stack");
    assert_eq!(root.prop_str("direction").as_deref(), Some("col"));
    assert_eq!(root.prop_str("gap").as_deref(), Some("l"));
    assert_eq!(eval.component_count, 4);
}

#[test]
fn last_definition_wins_and_cycle_is_safe() {
    let src = r#"
root = Stack([msg])
msg = TextContent("first")
msg = TextContent("second")
"#;
    let (_, eval, _) = eval_str(src);
    let root = eval.root.expect("root");
    let children = root.prop_array("children").expect("children");
    if let Value::Element(el) = &children[0] {
        assert_eq!(el.prop_str("text").as_deref(), Some("second"));
    } else {
        panic!("expected element");
    }

    let cyclic = r#"
root = Stack([a])
a = b
b = a
"#;
    let (_, eval_cyc, _) = eval_str(cyclic);
    assert!(
        eval_cyc
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::CycleDetected)
    );
}

#[test]
fn entry_statement_fallback_and_non_component_root() {
    // Fallback to first Stack when `root` is omitted, reporting `NoRoot` warning.
    let no_root = r#"
hdr = Title("Orders")
page = Stack([hdr])
"#;
    let (_, eval, _) = eval_str(no_root);
    assert_eq!(eval.entry_statement.as_deref(), Some("page"));
    assert!(eval.root.is_some());
    assert!(eval.errors.iter().any(|e| e.code == ErrorCode::NoRoot));

    // Non-component `root` renders nothing and reports `RootNotComponent`.
    let bad_root = "root = 42\n";
    let (_, eval_bad, _) = eval_str(bad_root);
    assert!(eval_bad.root.is_none());
    assert!(
        eval_bad
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::RootNotComponent)
    );
}

#[test]
fn grammar_comments_escapes_precedence_and_stored_markers() {
    let stored = r#"
]]>openui:content?library=gpui%400.1.0
Here is prose before the fence:
```openui
// Leading comment
root = Stack([t1, t2])
t1 = TextContent("Line 1\n\"Quoted\" \u0041")
```
```openui
t2 = TextContent("Math: " + (2 + 3 * 4) + " / " + (-5))
```
]]>openui:context
{"formState":{"note":"urgent"}}
]]>openui:end
"#;
    let (parsed, eval, _) = eval_str(stored);
    assert!(parsed.program.has_end_marker);
    assert_eq!(
        parsed.program.host_context.as_ref().unwrap()["formState"]["note"],
        "urgent"
    );
    let root = eval.root.expect("root");
    let children = root.prop_array("children").unwrap();
    if let Value::Element(t1) = &children[0] {
        assert_eq!(t1.prop_str("text").as_deref(), Some("Line 1\n\"Quoted\" A"));
    } else {
        panic!("expected t1");
    }
    if let Value::Element(t2) = &children[1] {
        assert_eq!(t2.prop_str("text").as_deref(), Some("Math: 14 / -5"));
    } else {
        panic!("expected t2");
    }
}

#[test]
fn builtin_functions_member_pluck_each_and_custom_functions() {
    let mut reg = ComponentRegistry::with_builtins();
    reg.register_function(
        "Percent",
        "@Percent(part: number, total: number) -> string",
        "Formats part/total as percentage",
        |args| {
            let p = args.first().and_then(Value::as_f64).unwrap_or(0.0);
            let t = args.get(1).and_then(Value::as_f64).unwrap_or(100.0);
            Ok(Value::String(format!("{:.1}%", (p / t) * 100.0)))
        },
    );

    let src = r#"
root = Stack([summary, itemsList, missingFn])
rows = [{name: "api", ms: 40, status: "open"}, {name: "db", ms: 120, status: "closed"}, {name: "edge", ms: 20, status: "open"}]
openRows = @Sort(@Filter(rows, "status", "==", "open"), "ms", "asc")
summary = TextContent("count=" + @Count(openRows) + ",sum=" + @Sum(openRows.ms) + ",avg=" + @Avg(openRows.ms) + ",min=" + @Min(openRows.ms) + ",max=" + @Max(openRows.ms) + ",first=" + @First(openRows.name) + ",last=" + @Last(openRows.name) + ",pct=" + @Percent(3, 4) + ",fmt=" + @Format(12500, "currency"))
itemsList = List(@Each(openRows, "r", ListItem(r.name, "ms=" + @Round(r.ms, 0))))
missingFn = TextContent("Still renders: " + @NoSuchHelper(123))
"#;
    let parsed = parse(src);
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);

    // Unknown function reports diagnostic without aborting render.
    assert!(
        eval.errors
            .iter()
            .any(|e| e.code == ErrorCode::UnknownFunction)
    );

    let root = eval.root.expect("root");
    let children = root.prop_array("children").unwrap();
    if let Value::Element(summary) = &children[0] {
        assert_eq!(
            summary.prop_str("text").as_deref(),
            Some("count=2,sum=60,avg=30,min=20,max=40,first=edge,last=api,pct=75.0%,fmt=$12,500")
        );
    } else {
        panic!("expected summary");
    }

    if let Value::Element(list) = &children[1] {
        let items = list.prop_array("items").unwrap();
        assert_eq!(items.len(), 2);
    } else {
        panic!("expected list");
    }

    if let Value::Element(missing) = &children[2] {
        assert_eq!(missing.prop_str("text").as_deref(), Some("Still renders: "));
    } else {
        panic!("expected missingFn");
    }
}

#[test]
fn reactive_state_actions_and_queries_mutations() {
    let mut reg = ComponentRegistry::with_builtins();
    reg.register_action(
        ActionSchema::new("CopyToClipboard", "Copies text to clipboard")
            .param(PropSchema::required("text", "string")),
    );

    let mut tools = ToolProvider::new();
    tools.register("get_tickets", |args| {
        let status = args
            .get("status")
            .map(Value::to_display_string)
            .unwrap_or_default();
        let count = if status == "closed" { 19.0 } else { 7.0 };
        let mut obj = IndexMap::new();
        obj.insert("total".into(), Value::Number(count));
        Ok(Value::Object(obj))
    });
    tools.register("save_ticket", |_args| Ok(Value::Bool(true)));

    let src = r#"
root = Stack([hdr, btnSave, btnCopy, btnPlainData])
$status = "open"
tickets = Query("get_tickets", {status: $status}, {total: 0})
saveMut = Mutation("save_ticket", {status: $status})
hdr = TextContent("Tickets (" + $status + "): " + tickets.total)
onSave = Action([@Run(saveMut), @Set($status, "closed"), @ToAssistant("Saved ticket", {id: 42})])
btnSave = Button("Save", onSave, "primary")
btnCopy = Button("Copy", @CopyToClipboard("TKT-42"))
btnPlainData = TextContent("ok")
plainList = [@Set($status, "x"), @ToAssistant("hi")]
"#;
    let parsed = parse(src);
    let mut store = StateStore::new();
    let eval1 = evaluate_program(&parsed.program, &reg, &mut store, &tools);

    // Initial query uses `$status == "open"` -> 7
    let root1 = eval1.root.unwrap();
    let c1 = root1.prop_array("children").unwrap();
    if let Value::Element(hdr) = &c1[0] {
        assert_eq!(hdr.prop_str("text").as_deref(), Some("Tickets (open): 7"));
    }

    // Execute composite Action on `btnSave`
    let plan = match &c1[1] {
        Value::Element(btn) => btn.prop_action("action").expect("action plan").clone(),
        _ => panic!("expected button"),
    };
    let events = execute_action_plan(
        &plan,
        "Save",
        Some("ticket_form"),
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].kind, "run");
    assert_eq!(events[1].kind, "set_state");
    assert_eq!(events[2].kind, "continue_conversation");
    assert_eq!(events[2].message, "Saved ticket");
    assert!(events[2].params.contains_key("context"));

    // Re-evaluate after `@Set($status, "closed")`: Query re-runs automatically -> 19!
    let eval2 = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    let root2 = eval2.root.unwrap();
    let c2 = root2.prop_array("children").unwrap();
    if let Value::Element(hdr) = &c2[0] {
        assert_eq!(
            hdr.prop_str("text").as_deref(),
            Some("Tickets (closed): 19")
        );
    }

    // Custom lone action without Action([...]) wrapper
    let copy_plan = match &c2[2] {
        Value::Element(btn) => btn.prop_action("action").expect("copy action").clone(),
        _ => panic!("expected copy button"),
    };
    let copy_events = execute_action_plan(
        &copy_plan,
        "Copy",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert_eq!(copy_events.len(), 1);
    assert_eq!(copy_events[0].kind, "CopyToClipboard");
    assert_eq!(
        copy_events[0].params.get("text"),
        Some(&Value::String("TKT-42".into()))
    );
}

#[test]
fn streaming_incremental_chunks_resilience_across_all_presets() {
    let reg = ComponentRegistry::with_builtins();
    let tools = ToolProvider::new();

    for preset in DEMO_PRESETS {
        let mut parser = StreamingParser::new();
        let mut store = StateStore::new();
        let tokens = split_into_llm_tokens(preset.source);
        assert!(
            tokens.len() > 20,
            "preset {} should split into many tokens",
            preset.id
        );

        let mut saw_root_before_end = false;
        for (i, tok) in tokens.iter().enumerate() {
            let res = parser.push(tok);
            let eval = evaluate_program(&res.program, &reg, &mut store, &tools);
            if i + 1 < tokens.len() && eval.root.is_some() {
                saw_root_before_end = true;
            }
        }
        assert!(
            saw_root_before_end,
            "preset {} should render progressively before stream finishes",
            preset.id
        );

        let final_res = parser.finish();
        assert!(!final_res.meta.incomplete);
        let final_eval = evaluate_program(&final_res.program, &reg, &mut store, &tools);
        assert!(
            final_eval.root.is_some(),
            "preset {} must produce a root tree",
            preset.id
        );
        assert!(
            final_eval.component_count >= 10,
            "preset {} should contain rich component tree, got {}",
            preset.id,
            final_eval.component_count
        );
    }
}

#[test]
fn streaming_truncated_string_escape_and_multiline_ternary() {
    let mut sp = StreamingParser::new();
    let r1 = sp.push("root = Stack([t])\n$ok = true\nt = $ok ?\n  TextContent(\"Hello\\");
    assert!(r1.meta.incomplete);

    let r2 = sp.push("\"World\")\n  : TextContent(\"No\")\n");
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let eval = evaluate_program(&r2.program, &reg, &mut store, &ToolProvider::new());
    let root = eval.root.expect("root");
    let children = root.prop_array("children").unwrap();
    if let Value::Element(t) = &children[0] {
        assert_eq!(t.prop_str("text").as_deref(), Some("Hello\"World"));
    } else {
        panic!("expected TextContent");
    }
}

#[test]
fn incremental_editing_merge_programs_gc() {
    let base = parse(
        r#"
root = Stack([a, b])
a = TextContent("Alpha")
b = TextContent("Beta")
"#,
    )
    .program;

    let patch = parse(
        r#"
root = Stack([a, c])
c = TextContent("Gamma")
"#,
    )
    .program;

    let merged = merge_programs(&base, &patch);
    assert!(merged.statements.contains_key("a"));
    assert!(merged.statements.contains_key("c"));
    // Unreachable `b` should be garbage-collected because `root` exists.
    assert!(!merged.statements.contains_key("b"));
}

#[test]
fn registry_builtins_prompt_generation_and_sse_delta() {
    let reg = ComponentRegistry::with_builtins();
    assert!(
        reg.component_count() >= 25,
        "expected 25+ built-in components, got {}",
        reg.component_count()
    );

    let prompt = reg.generate_system_prompt(&PromptOptions::default());
    assert!(prompt.contains("OpenUI Lang 1.0"));
    assert!(prompt.contains("BarChart("));
    assert!(prompt.contains("Table("));
    assert!(prompt.contains("@Filter("));
    assert!(prompt.contains("@ToAssistant("));

    let sse = r#"{"id":"chatcmpl-1","choices":[{"delta":{"content":"root = Stack([a])\n"}}]}"#;
    assert_eq!(parse_sse_delta(sse).as_deref(), Some("root = Stack([a])\n"));
    assert_eq!(parse_sse_delta(r#"{"choices":[{"delta":{}}]}"#), None);
}

#[test]
fn filter_all_operators_and_sort_desc() {
    let src = r#"
root = Stack([out])
items = [{n: "a", v: 10}, {n: "b", v: 20}, {n: "c", v: 30}, {n: "beta", v: 20}]
eq = @Count(@Filter(items, "v", "==", 20))
neq = @Count(@Filter(items, "v", "!=", 20))
gt = @Count(@Filter(items, "v", ">", 15))
lt = @Count(@Filter(items, "v", "<", 25))
gte = @Count(@Filter(items, "v", ">=", 20))
lte = @Count(@Filter(items, "v", "<=", 20))
has = @Count(@Filter(items, "n", "contains", "et"))
top = @First(@Sort(items, "v", "desc")).n
out = TextContent(eq + "," + neq + "," + gt + "," + lt + "," + gte + "," + lte + "," + has + "," + top)
"#;
    let (_, eval, _) = eval_str(src);
    let root = eval.root.unwrap();
    if let Value::Element(out) = &root.prop_array("children").unwrap()[0] {
        assert_eq!(out.prop_str("text").as_deref(), Some("2,2,3,3,3,3,1,c"));
    } else {
        panic!("expected TextContent");
    }
}

#[test]
fn failed_mutation_stops_remaining_action_steps_and_reset_restores_defaults() {
    let reg = ComponentRegistry::with_builtins();
    let mut tools = ToolProvider::new();
    tools.register("failing_mut", |_args| Err("permission denied".into()));

    let src = r#"
root = Stack([btnFail, btnReset, btnUrl])
$x = "init"
$y = 10
m = Mutation("failing_mut", {})
btnFail = Button("Fail", Action([@Run(m), @Set($x, "should-not-run"), @ToAssistant("never")]))
btnReset = Button("Reset", @Reset($x, $y))
btnUrl = Button("Docs", @OpenUrl("https://openui.com"))
"#;
    let parsed = parse(src);
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    let children = eval.root.unwrap().prop_array("children").unwrap().to_vec();

    // 1. Failing mutation halts plan before @Set and @ToAssistant.
    let fail_plan = match &children[0] {
        Value::Element(el) => el.prop_action("action").unwrap().clone(),
        _ => panic!("expected button"),
    };
    let events = execute_action_plan(
        &fail_plan,
        "Fail",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert!(events.is_empty());
    assert_eq!(store.get("x"), Some(&Value::String("init".into())));

    // 2. Mutate then @Reset restores defaults.
    store.set("x", Value::String("changed".into()));
    store.set("y", Value::Number(99.0));
    let reset_plan = match &children[1] {
        Value::Element(el) => el.prop_action("action").unwrap().clone(),
        _ => panic!("expected reset button"),
    };
    let reset_events = execute_action_plan(
        &reset_plan,
        "Reset",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert_eq!(reset_events.len(), 1);
    assert_eq!(reset_events[0].kind, "reset_state");
    assert_eq!(store.get("x"), Some(&Value::String("init".into())));
    assert_eq!(store.get("y"), Some(&Value::Number(10.0)));

    // 3. Lone @OpenUrl emits open_url event with url param.
    let url_plan = match &children[2] {
        Value::Element(el) => el.prop_action("action").unwrap().clone(),
        _ => panic!("expected url button"),
    };
    let url_events = execute_action_plan(
        &url_plan,
        "Docs",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert_eq!(url_events.len(), 1);
    assert_eq!(url_events[0].kind, "open_url");
    assert_eq!(
        url_events[0].params.get("url"),
        Some(&Value::String("https://openui.com".into()))
    );
}

#[test]
fn streaming_late_arriving_fence() {
    let mut sp = StreamingParser::new();
    let r1 = sp.push("Here is your dashboard:\n```openui\nroot = Stack([a])\na = Title(\"Live");
    assert!(r1.meta.incomplete);
    let r2 = sp.push(" Telemetry\", \"h1\")\n```\n");
    assert!(!r2.meta.incomplete);
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let eval = evaluate_program(&r2.program, &reg, &mut store, &ToolProvider::new());
    let root = eval.root.expect("root");
    if let Value::Element(el) = &root.prop_array("children").unwrap()[0] {
        assert_eq!(el.prop_str("text").as_deref(), Some("Live Telemetry"));
    } else {
        panic!("expected Title");
    }
}

#[test]
fn streaming_state_defaults_converge_across_partial_chunks() {
    let reg = ComponentRegistry::with_builtins();
    let tools = ToolProvider::new();
    let mut sp = StreamingParser::new();
    let mut store = StateStore::new();

    let program = "root = Stack([t])\n$range = \"30d\"\n$activeTab = \"services\"\n$flag = false\nt = TextContent($range + \":\" + $activeTab + \":\" + $flag)\n";
    for ch in program.chars() {
        let s = ch.to_string();
        let res = sp.push(&s);
        let _ = evaluate_program(&res.program, &reg, &mut store, &tools);
    }
    let final_res = sp.finish();
    let eval = evaluate_program(&final_res.program, &reg, &mut store, &tools);
    assert_eq!(store.get("range"), Some(&Value::String("30d".into())));
    assert_eq!(
        store.get("activeTab"),
        Some(&Value::String("services".into()))
    );
    assert_eq!(store.get("flag"), Some(&Value::Bool(false)));
    assert_eq!(
        store.all_state().len(),
        3,
        "stale mid-stream partial $state prefixes must be pruned: {:?}",
        store.all_state()
    );
    if let Value::Element(el) = &eval.root.unwrap().prop_array("children").unwrap()[0] {
        assert_eq!(el.prop_str("text").as_deref(), Some("30d:services:false"));
    } else {
        panic!("expected TextContent");
    }
}
