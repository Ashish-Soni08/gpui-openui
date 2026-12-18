use std::time::Instant;

use gpui_openui::{
    ComponentRegistry, ErrorCode, LlmProvider, OpenUIFromValue, SseClientConfig, StateStore,
    StreamingParser, ToolProvider, Value, evaluate_program, execute_action_plan, is_allowed_url,
    parse, validate_field,
};
use indexmap::IndexMap;
use serde_json::json;

#[test]
fn lexer_handles_non_ascii_escapes_and_utf16_surrogates_without_panicking() {
    let cases = [
        r#"root = Text("\é")"#,
        r#"root = Text("\🚀")"#,
        r#"root = Text("\uéé")"#,
        r#"root = Text("\u12🚀")"#,
        r#"root = Text("\u12"#,
        r#"root = Text("\uD83D\uDE80")"#,
        r#"root = Text("\uD83D")"#,
        r#"root = Text("\uDC00")"#,
        r#"root = Text("\uD83D\u0041")"#,
    ];

    let reg = ComponentRegistry::with_builtins();
    for src in cases {
        let parsed = parse(src);
        let mut store = StateStore::new();
        let _ = evaluate_program(&parsed.program, &reg, &mut store, &ToolProvider::new());
    }

    // Verify exact surrogate-pair decoding for U+1F680 (🚀)
    let parsed = parse(r#"root = Text("\uD83D\uDE80")"#);
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &ToolProvider::new());
    assert_eq!(
        eval.root
            .as_ref()
            .and_then(|n| n.prop_str("text"))
            .as_deref(),
        Some("🚀")
    );
}

#[test]
fn parser_caps_deep_nesting_without_stack_overflow() {
    let depth = 600;
    let payloads = [
        format!("root = {}{}", "(".repeat(depth), ")".repeat(depth)),
        format!("root = {}1{}", "[".repeat(depth), "]".repeat(depth)),
        format!("root = {}1{}", "{a:".repeat(depth), "}".repeat(depth)),
        format!(
            "root = {}Text(\"x\"){}",
            "Card([".repeat(depth),
            "])".repeat(depth)
        ),
        format!("root = {}1", "true ? 0 : ".repeat(depth)),
    ];

    for payload in &payloads {
        let parsed = parse(payload);
        assert!(
            parsed
                .meta
                .errors
                .iter()
                .any(|e| e.code == ErrorCode::SyntaxError && e.message.contains("nesting depth")),
            "expected syntax nesting depth error for payload prefix `{}`",
            &payload[..payload.len().min(48)]
        );
    }
}

#[test]
fn evaluator_blocks_billion_laughs_dag_amplification() {
    // 2^28 amplification if unbudgeted — must terminate in milliseconds with RuntimeError.
    let mut src = String::from("root = s28\ns0 = Text(\"leaf\")\n");
    for i in 1..=28 {
        src.push_str(&format!("s{i} = Stack([s{}, s{}])\n", i - 1, i - 1));
    }

    let start = Instant::now();
    let parsed = parse(&src);
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &ToolProvider::new());
    let elapsed = start.elapsed();

    assert!(
        elapsed.as_secs() < 2,
        "DAG evaluation took too long: {elapsed:?}"
    );
    assert!(
        eval.errors
            .iter()
            .any(|e| e.code == ErrorCode::RuntimeError),
        "expected RuntimeError budget diagnostic, got {:?}",
        eval.errors
    );
}

#[test]
fn sort_is_strict_total_order_on_mixed_types_and_nan() {
    let reg = ComponentRegistry::with_builtins();
    let mixed = Value::Array(vec![
        Value::String("10".into()),
        Value::Number(f64::NAN),
        Value::Number(2.0),
        Value::Null,
        Value::String("2".into()),
        Value::Bool(true),
        Value::Number(f64::INFINITY),
        Value::Number(f64::NEG_INFINITY),
        Value::String("a10".into()),
        Value::String("a2".into()),
        Value::Bool(false),
        Value::Object(IndexMap::new()),
        Value::Array(vec![Value::Number(1.0)]),
        Value::Number(-0.0),
        Value::Number(0.0),
        Value::String("a2".into()),
    ]);

    for dir in ["asc", "desc"] {
        let res = reg
            .functions()
            .call("Sort", &[mixed.clone(), Value::String(dir.into())])
            .expect("@Sort registered")
            .expect("@Sort succeeded without panic");
        match res {
            Value::Array(items) => assert_eq!(items.len(), 16),
            other => panic!("expected array from @Sort, got {other:?}"),
        }
    }
}

#[test]
fn streaming_parser_apply_patch_syncs_buffer_for_subsequent_pushes() {
    let mut sp = StreamingParser::new();
    sp.push("root = Stack([a])\na = Text(\"before\")\n");
    sp.apply_patch("a = Text(\"patched\")\n");

    // Buffer must reflect the patched text so a subsequent push keeps it.
    assert!(
        sp.buffer().contains("patched"),
        "buffer did not sync after apply_patch: {}",
        sp.buffer()
    );

    let result = sp.push("b = Text(\"extra\")\n");
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let eval = evaluate_program(&result.program, &reg, &mut store, &ToolProvider::new());
    let children = eval
        .root
        .as_ref()
        .and_then(|n| n.prop_array("children"))
        .expect("root children");
    let first_text = match &children[0] {
        Value::Element(el) => el.prop_str("text"),
        _ => None,
    };
    assert_eq!(first_text.as_deref(), Some("patched"));
}

#[test]
fn composite_action_steps_evaluate_lazily_against_live_state() {
    let src = r#"
root = Button("Bump", Action([@Set($count, $count + 1), @Set($doubled, $count * 2), @ToAssistant("Count=" + $count + ", Doubled=" + $doubled)]))
$count = 1
$doubled = 0
"#;
    let parsed = parse(src);
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);

    let plan = eval
        .root
        .as_ref()
        .and_then(|n| n.prop_action("action"))
        .expect("button action plan")
        .clone();

    let events = execute_action_plan(
        &plan,
        "Bump",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );

    assert_eq!(store.get("count"), Some(&Value::Number(2.0)));
    assert_eq!(store.get("doubled"), Some(&Value::Number(4.0)));
    let assistant = events
        .iter()
        .find(|e| e.kind == "continue_conversation")
        .expect("continue_conversation event");
    assert_eq!(assistant.message, "Count=2, Doubled=4");
}

#[test]
fn open_url_allowlist_blocks_dangerous_schemes() {
    assert!(is_allowed_url("https://openui.com/docs"));
    assert!(is_allowed_url("http://localhost:3000/test"));
    assert!(!is_allowed_url("javascript:alert(1)"));
    assert!(!is_allowed_url("file:///etc/passwd"));
    assert!(!is_allowed_url("data:text/html,<script>alert(1)</script>"));
    assert!(!is_allowed_url("vbscript:msgbox(1)"));
    assert!(!is_allowed_url("ftp://example.com/file"));
    assert!(!is_allowed_url("https://example.com/bad url"));
    assert!(!is_allowed_url("https://"));
    assert!(!is_allowed_url(""));

    let src = r#"root = Button("Evil", @OpenUrl("javascript:alert(1)"))"#;
    let parsed = parse(src);
    let reg = ComponentRegistry::with_builtins();
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    let plan = eval.root.unwrap().prop_action("action").unwrap().clone();
    let events = execute_action_plan(
        &plan,
        "Evil",
        None,
        &parsed.program,
        &reg,
        &mut store,
        &tools,
    );
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].kind, "open_url_blocked");
}

#[test]
fn sse_config_redacts_api_key_and_enforces_https_default() {
    let mut cfg = SseClientConfig {
        provider: LlmProvider::OpenAI,
        endpoint: "https://api.openai.com/v1/chat/completions".into(),
        api_key: "sk-super-secret-value-12345".into(),
        model: "gpt-4.1-mini".into(),
        allow_insecure_http: false,
    };

    let dbg = format!("{cfg:?}");
    assert!(!dbg.contains("sk-super-secret-value-12345"));
    assert!(dbg.contains("[REDACTED]"));
    assert!(cfg.validate_endpoint().is_ok());

    cfg.endpoint = "http://api.openai.com/v1/chat/completions".into();
    assert!(cfg.validate_endpoint().is_err());

    cfg.endpoint = "http://127.0.0.1:11434/v1/chat/completions".into();
    assert!(cfg.validate_endpoint().is_ok());

    cfg.endpoint = "http://localhost:8080/v1/chat/completions".into();
    assert!(cfg.validate_endpoint().is_ok());

    cfg.endpoint = "http://internal-llm.corp:8000/v1/chat/completions".into();
    assert!(cfg.validate_endpoint().is_err());
    cfg.allow_insecure_http = true;
    assert!(cfg.validate_endpoint().is_ok());
}

#[test]
fn numeric_derive_decoders_reject_non_finite_and_fractional_values() {
    assert_eq!(
        i64::from_openui_value(Some(&Value::Number(42.0))).unwrap(),
        42
    );
    assert!(i64::from_openui_value(Some(&Value::Number(42.5))).is_err());
    assert!(i64::from_openui_value(Some(&Value::Number(f64::NAN))).is_err());
    assert!(i64::from_openui_value(Some(&Value::Number(f64::INFINITY))).is_err());

    assert_eq!(
        usize::from_openui_value(Some(&Value::Number(7.0))).unwrap(),
        7
    );
    assert!(usize::from_openui_value(Some(&Value::Number(-1.0))).is_err());
    assert!(usize::from_openui_value(Some(&Value::Number(3.25))).is_err());
    assert!(usize::from_openui_value(Some(&Value::Number(f64::NAN))).is_err());
}

#[test]
fn hex_color_parser_rejects_multibyte_utf8_without_panicking() {
    use gpui_openui::Theme;

    assert!(Theme::from_shadcn_css(":root { --background: #éa; }", false).is_err());
    assert!(Theme::from_shadcn_css(":root { --primary: #🦀; }", false).is_err());
    assert!(Theme::from_zed_theme_json(r##"{"style":{"background":"#🦀ab"}}"##, None).is_err());
    assert!(Theme::from_zed_theme_json(r##"{"style":{"background":"#🦀🦀"}}"##, None).is_err());
}

#[test]
fn sse_endpoint_rejects_rfc3986_userinfo_spoofing_and_accepts_ipv6_loopback() {
    let mut cfg = SseClientConfig {
        provider: LlmProvider::OpenAI,
        endpoint: "http://localhost:80@evil.com/v1".into(),
        api_key: "sk-secret".into(),
        model: "gpt-4.1".into(),
        allow_insecure_http: false,
    };
    assert!(cfg.validate_endpoint().is_err());

    cfg.endpoint = "http://127.0.0.1:80@evil.com/v1".into();
    assert!(cfg.validate_endpoint().is_err());

    cfg.endpoint = "http://[::1]:80@evil.com/v1".into();
    assert!(cfg.validate_endpoint().is_err());

    cfg.endpoint = "https://user:pass@api.openai.com/v1".into();
    assert!(cfg.validate_endpoint().is_err());

    cfg.endpoint = "http://localhost:11434/v1".into();
    assert!(cfg.validate_endpoint().is_ok());

    cfg.endpoint = "http://[::1]/v1".into();
    assert!(cfg.validate_endpoint().is_ok());

    cfg.endpoint = "http://[::1]".into();
    assert!(cfg.validate_endpoint().is_ok());
}

#[test]
fn evaluator_blocks_exponential_string_and_action_doubling() {
    let mut str_src = String::from("s0 = \"AAAAAAAAAAAAAAAA\"\n");
    for i in 1..=28 {
        str_src.push_str(&format!("s{i} = s{} + s{}\n", i - 1, i - 1));
    }
    str_src.push_str("root = TextContent(s28)\n");

    let reg = ComponentRegistry::with_builtins();
    let tools = ToolProvider::new();

    let parsed = parse(&str_src);
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    assert!(
        eval.errors
            .iter()
            .any(|e| e.code == ErrorCode::RuntimeError),
        "expected RuntimeError budget error on string doubling, got {:?}",
        eval.errors
    );

    let mut concat_src = String::from("s0 = \"AAAAAAAAAAAAAAAA\"\n");
    for i in 1..=28 {
        concat_src.push_str(&format!("s{i} = @Concat(s{}, s{})\n", i - 1, i - 1));
    }
    concat_src.push_str("root = TextContent(s28)\n");
    let parsed_c = parse(&concat_src);
    let mut store_c = StateStore::new();
    let eval_c = evaluate_program(&parsed_c.program, &reg, &mut store_c, &tools);
    assert!(
        eval_c
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::RuntimeError),
        "expected RuntimeError budget error on @Concat doubling, got {:?}",
        eval_c.errors
    );

    let mut act_src = String::from("a0 = @ToAssistant(\"x\")\n");
    for i in 1..=24 {
        act_src.push_str(&format!("a{i} = Action([a{}, a{}])\n", i - 1, i - 1));
    }
    act_src.push_str("root = Button(\"go\", a24)\n");
    let parsed_a = parse(&act_src);
    let mut store_a = StateStore::new();
    let eval_a = evaluate_program(&parsed_a.program, &reg, &mut store_a, &tools);
    assert!(
        eval_a
            .errors
            .iter()
            .any(|e| e.code == ErrorCode::RuntimeError),
        "expected RuntimeError budget error on Action doubling, got {:?}",
        eval_a.errors
    );
}

#[test]
fn parser_caps_iterative_binary_and_postfix_chains_without_stack_overflow() {
    let member_src = format!("root = a{}", ".b".repeat(100_000));
    let res_m = parse(&member_src);
    assert!(
        res_m
            .meta
            .errors
            .iter()
            .any(|e| e.message.contains("depth")),
        "expected depth error on 100k member chain, got {:?}",
        res_m.meta.errors
    );
    let _cloned = res_m.program.clone();
    drop(_cloned);

    let binary_src = format!("root = 1{}", " + 1".repeat(100_000));
    let res_b = parse(&binary_src);
    assert!(
        res_b
            .meta
            .errors
            .iter()
            .any(|e| e.message.contains("depth")),
        "expected depth error on 100k binary chain, got {:?}",
        res_b.meta.errors
    );
    let _cloned_b = res_b.program.clone();
    drop(_cloned_b);

    let index_src = format!("root = a{}", "[0]".repeat(100_000));
    let res_i = parse(&index_src);
    assert!(
        res_i
            .meta
            .errors
            .iter()
            .any(|e| e.message.contains("depth")),
        "expected depth error on 100k index chain, got {:?}",
        res_i.meta.errors
    );
}

#[test]
fn validate_field_enforces_email_numeric_and_required_rules() {
    assert!(validate_field(&json!(""), &json!({ "required": true })).is_some());
    assert!(validate_field(&json!("ok"), &json!({ "required": true })).is_none());
    assert!(validate_field(&json!("not-an-email"), &json!({ "email": true })).is_some());
    assert!(validate_field(&json!("dev@openui.com"), &json!({ "email": true })).is_none());
    assert!(validate_field(&json!(150), &json!({ "max": 100 })).is_some());
    assert!(validate_field(&json!(50), &json!({ "min": 10, "max": 100 })).is_none());
}
