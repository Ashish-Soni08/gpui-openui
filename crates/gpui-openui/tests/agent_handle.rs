use gpui_openui::{AgentError, ControlAction, ControlRole, OpenUIRuntime, Value};

#[test]
fn agent_handle_inspects_and_drives_switches_buttons_tabs_selects_and_filters() {
    let src = r#"
root = Stack([controls, tabs, listCard], "col", "m")
$onlyCritical = false
$tab = "overview"
$region = "us-west"
$clicks = 0

services = [
  {name: "edge-gateway", region: "us-west", status: "critical"},
  {name: "gpu-scheduler", region: "us-west", status: "healthy"},
  {name: "billing-api", region: "eu-central", status: "critical"}
]
byRegion = @Filter(services, "region", "==", $region)
shown = $onlyCritical ? @Filter(byRegion, "status", "==", "critical") : byRegion

controls = Row([
  Switch("Critical Only", $onlyCritical),
  Select("region", [SelectItem("us-west", "US West"), SelectItem("eu-central", "EU Central")], "Region", null, $region),
  Button("Acknowledge Incident", Action([@Set($clicks, $clicks + 1), @ToAssistant("Acknowledged " + @Count(shown) + " alerts in " + $region)]), "primary")
])

tabs = Tabs([
  TabItem("overview", "Overview", [Text("Count=" + @Count(shown))]),
  TabItem("logs", "Audit Logs", [Text("Clicks=" + $clicks)])
], $tab)

listCard = Card([
  Badge(@Count(shown) + " services", "info"),
  ListBlock(@Each(shown, "s", ListItem(s.name, s.region, s.status)))
])
"#;

    let mut rt = OpenUIRuntime::with_builtins();
    rt.set_source(src);

    let snap = rt.agent_snapshot();
    assert!(
        snap.errors.is_empty(),
        "unexpected errors: {:?}",
        snap.errors
    );
    assert!(
        snap.controls
            .iter()
            .any(|c| c.role == ControlRole::Switch && c.label == "Critical Only")
    );
    assert!(
        snap.controls
            .iter()
            .any(|c| c.role == ControlRole::Select && c.state_key.as_deref() == Some("region"))
    );
    assert!(
        snap.controls
            .iter()
            .any(|c| c.role == ControlRole::Button && c.label == "Acknowledge Incident")
    );
    assert!(
        snap.controls
            .iter()
            .any(|c| c.role == ControlRole::Tabs && c.options == vec!["overview", "logs"])
    );

    // 1. Toggle switch by label ("Critical Only") -> filters shown from 2 down to 1
    let out1 = rt
        .invoke_control("Critical Only", ControlAction::Toggle)
        .expect("toggle switch");
    assert_eq!(
        out1.updated_state.get("onlyCritical"),
        Some(&Value::Bool(true))
    );

    // 2. Click button by label -> increments $clicks and emits @ToAssistant with LIVE @Count(shown) == 1
    let out2 = rt
        .invoke_control("Acknowledge Incident", ControlAction::Click)
        .expect("click button");
    assert_eq!(out2.updated_state.get("clicks"), Some(&Value::Number(1.0)));
    assert!(
        out2.emitted_actions
            .iter()
            .any(|e| e.kind == "continue_conversation"
                && e.message == "Acknowledged 1 alerts in us-west"),
        "expected live filtered count in assistant message, got {:?}",
        out2.emitted_actions
    );

    // 3. Select region by state_key ("$region") -> switches to eu-central
    let out3 = rt
        .invoke_control("$region", ControlAction::Select("EU Central".into()))
        .expect("select region by label");
    assert_eq!(
        out3.updated_state.get("region"),
        Some(&Value::String("eu-central".into()))
    );

    // 4. Switch active tab via state_key ("tab")
    let out4 = rt
        .invoke_control("tab", ControlAction::Select("logs".into()))
        .expect("select logs tab");
    assert_eq!(
        out4.updated_state.get("tab"),
        Some(&Value::String("logs".into()))
    );

    // 5. Snapshot is JSON-serializable for embedded LLM tool responses
    let json = serde_json::to_string(&out4.snapshot).expect("serialize AgentSnapshot");
    assert!(json.contains("\"critical\"").not() || json.contains("Acknowledge Incident"));
}

trait BoolExt {
    fn not(self) -> bool;
}
impl BoolExt for bool {
    fn not(self) -> bool {
        !self
    }
}

#[test]
fn agent_handle_reports_structured_errors_for_missing_or_invalid_options() {
    let src = r#"
root = Stack([chips])
$tags = "alpha"
chips = Chips("tags", [ChipItem("alpha", "Alpha"), ChipItem("beta", "Beta", null, true)], "single", $tags)
"#;
    let mut rt = OpenUIRuntime::with_builtins();
    rt.set_source(src);

    assert!(matches!(
        rt.invoke_control("nonexistent", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
    assert!(matches!(
        rt.invoke_control("tags", ControlAction::Select("gamma".into())),
        Err(AgentError::InvalidOption { .. })
    ));
    assert!(matches!(
        rt.invoke_control("tags", ControlAction::Select("beta".into())),
        Err(AgentError::ControlDisabled(_))
    ));
}
