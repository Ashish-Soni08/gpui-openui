use gpui_openui::{
    ComponentRegistry, OpenUIChoice, OpenUIComponent, OpenUIComponentProps, PromptOptions,
    StateStore, ToolProvider, evaluate_program, parse,
};

#[derive(Debug, Clone, PartialEq, Eq, OpenUIChoice)]
enum RiskLevel {
    #[openui(rename = "on-track")]
    OnTrack,
    Watch,
    AtRisk,
}

/// Deal health card for GTM account cockpits
#[derive(Debug, Clone, PartialEq, OpenUIComponent)]
#[openui(group = "GTM")]
struct DealHealthCard {
    /// Enterprise account name
    account: String,
    /// Annual contract value in USD
    acv: f64,
    /// Current pipeline risk classification
    risk: RiskLevel,
    /// Optional executive sponsor note
    #[openui(default = "None assigned")]
    sponsor: String,
    /// Optional reactive search filter
    #[openui(reactive)]
    filter: Option<String>,
}

#[test]
fn derive_openui_choice_schema_and_decoding() {
    assert_eq!(
        RiskLevel::openui_choices(),
        &["on-track", "watch", "at-risk"]
    );
    assert_eq!(
        RiskLevel::openui_type_expr(),
        "\"on-track\" | \"watch\" | \"at-risk\""
    );
    let schema = RiskLevel::openui_json_schema();
    assert_eq!(
        schema["enum"],
        serde_json::json!(["on-track", "watch", "at-risk"])
    );
}

#[test]
fn derive_openui_component_schema_docs_defaults_and_decoding() {
    let schema = DealHealthCard::component_schema();
    assert_eq!(schema.name, "DealHealthCard");
    assert_eq!(schema.group, "GTM");
    assert_eq!(
        schema.description,
        "Deal health card for GTM account cockpits"
    );
    assert_eq!(
        schema.signature(),
        "DealHealthCard(account: string, acv: number, risk: \"on-track\" | \"watch\" | \"at-risk\", sponsor?: string, filter?: $binding<string>)"
    );

    let json_schema = DealHealthCard::component_json_schema();
    assert_eq!(
        json_schema["description"],
        "Deal health card for GTM account cockpits"
    );
    assert_eq!(
        json_schema["properties"]["account"]["description"],
        "Enterprise account name"
    );
    assert_eq!(
        json_schema["required"],
        serde_json::json!(["account", "acv", "risk"])
    );

    // Register into ComponentRegistry and parse+decode a real OpenUI Lang program!
    let mut reg = ComponentRegistry::with_builtins();
    reg.register_schema(DealHealthCard::component_schema());

    let prompt = reg.generate_system_prompt(&PromptOptions::default());
    assert!(prompt.contains("DealHealthCard(account: string, acv: number"));

    let src = r#"root = DealHealthCard("Northstar Telemetry", 420000, "on-track")"#;
    let parsed = parse(src);
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &ToolProvider::new());
    let root = eval.root.expect("root element");

    let decoded = DealHealthCard::from_element_node(&root).expect("decode typed props");
    assert_eq!(
        decoded,
        DealHealthCard {
            account: "Northstar Telemetry".into(),
            acv: 420000.0,
            risk: RiskLevel::OnTrack,
            sponsor: "None assigned".into(),
            filter: None,
        }
    );
}

#[test]
fn derive_unwraps_state_binding_for_option_vec_and_defaults() {
    let src = r#"
$filter = null
$sponsor = null
root = DealHealthCard("Northstar", 420000, "on-track", $sponsor, $filter)
"#;
    let parsed = parse(src);
    let mut reg = ComponentRegistry::with_builtins();
    reg.register_schema(DealHealthCard::component_schema());
    let mut store = StateStore::new();
    let tools = ToolProvider::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &tools);
    let root = eval.root.expect("evaluated root");
    let decoded = DealHealthCard::from_element_node(&root).expect("unwrap StateBinding null");
    assert_eq!(decoded.account, "Northstar");
    assert_eq!(decoded.sponsor, "None assigned"); // default preserved across null StateBinding
    assert_eq!(decoded.filter, None); // Option<String> unwrapped across null StateBinding
}
