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

#[test]
fn agent_handle_enforces_empty_target_disabled_options_multi_mode_and_visibility() {
    // 1. Empty/whitespace target must not match control #0; disabled options rejected on SetValue & Click
    let src = r#"
root = Stack([btn, chips, multiChips, cbGroup, acc, modal, tabs])
$tags = "alpha"
$multi = ["a"]
$checks = {a: true}
$open = false
$tab = "t1"
btn = Button("First Button", @ToAssistant("first"))
chips = Chips("tags", [ChipItem("alpha", "Alpha"), ChipItem("beta", "Beta", null, true)], "single", $tags)
multiChips = Chips("multi", [ChipItem("a", "A"), ChipItem("b", "B"), ChipItem("c", "C", null, true)], "multi", $multi)
cbGroup = CheckBoxGroup("checks", [CheckBoxItem("A", "", "a", true)], null, $checks)
acc = Accordion([AccordionItem("s1", "Sec 1", [Button("Inside Acc", @ToAssistant("acc"))]), AccordionItem("s2", "Sec 2", [Button("Collapsed Acc", @ToAssistant("acc2"))])])
modal = Modal("Danger", $open, [Button("Delete All", @ToAssistant("delete"))])
tabs = Tabs([TabItem("t1", "Tab 1", [Button("Visible Tab Btn", @ToAssistant("t1"))]), TabItem("t2", "Tab 2", [Button("Hidden Tab Btn", @ToAssistant("t2"))])], $tab)
"#;
    let mut rt = OpenUIRuntime::with_builtins();
    rt.set_source(src);

    // Empty / whitespace target rejected
    assert!(matches!(
        rt.invoke_control("", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
    assert!(matches!(
        rt.invoke_control("   ", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));

    // Disabled option rejected on SetValue and skipped on Click
    assert!(matches!(
        rt.invoke_control(
            "tags",
            ControlAction::SetValue(Value::String("beta".into()))
        ),
        Err(AgentError::ControlDisabled(_))
    ));
    let out_click = rt
        .invoke_control("tags", ControlAction::Click)
        .expect("click skips disabled option");
    assert_eq!(
        out_click.updated_state.get("tags"),
        Some(&Value::String("alpha".into()))
    );

    // Multi-select Chips preserves Value::Array on Click/Toggle and rejects disabled option in SetValue
    let out_multi = rt
        .invoke_control("multi", ControlAction::Click)
        .expect("multi click preserves array");
    assert!(matches!(
        out_multi.updated_state.get("multi"),
        Some(Value::Array(arr)) if arr.len() == 2
    ));
    assert!(matches!(
        rt.invoke_control(
            "multi",
            ControlAction::SetValue(Value::Array(vec![Value::String("c".into())]))
        ),
        Err(AgentError::ControlDisabled(_))
    ));

    // CheckBoxGroup rejects non-object SetValue
    assert!(matches!(
        rt.invoke_control("checks", ControlAction::SetValue(Value::Number(1.0))),
        Err(AgentError::UnsupportedAction { .. })
    ));

    // Hidden Modal, inactive Tab, and collapsed Accordion controls are NOT visible or invocable
    assert!(matches!(
        rt.invoke_control("Delete All", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
    assert!(matches!(
        rt.invoke_control("Hidden Tab Btn", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
    assert!(matches!(
        rt.invoke_control("Collapsed Acc", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
    assert!(
        rt.invoke_control("Visible Tab Btn", ControlAction::Click)
            .is_ok()
    );

    // Accordion collapses active section when selected again (matches GPUI layout behavior)
    let out_acc = rt
        .invoke_control("acc", ControlAction::Select("s1".into()))
        .expect("collapse open accordion section");
    assert_eq!(
        out_acc.updated_state.get("__acc_acc"),
        Some(&Value::String(String::new()))
    );
    assert!(matches!(
        rt.invoke_control("Inside Acc", ControlAction::Click),
        Err(AgentError::ControlNotFound(_))
    ));
}

#[test]
fn readme_agent_handle_snippet_compiles_and_passes() -> Result<(), AgentError> {
    let openui_program = r#"
root = Stack([Switch("At-Risk Deals Only", $focusRisk)])
$focusRisk = false
"#;
    let mut rt = OpenUIRuntime::with_builtins();
    rt.set_source(openui_program);

    let snapshot = rt.agent_snapshot();
    assert!(!snapshot.controls.is_empty());
    for ctrl in &snapshot.controls {
        let _ = (&ctrl.id, ctrl.role, &ctrl.label, &ctrl.value);
    }

    let outcome = rt.invoke_control("At-Risk Deals Only", ControlAction::Toggle)?;
    assert_eq!(
        outcome.updated_state.get("focusRisk"),
        Some(&Value::Bool(true))
    );
    Ok(())
}
