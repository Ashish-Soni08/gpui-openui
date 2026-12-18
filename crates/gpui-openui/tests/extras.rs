use gpui_openui::extras::{DiffBlockProps, GaugeProps, HeatmapProps, TimelineProps};
use gpui_openui::{
    ComponentRegistry, OpenUIComponentProps, PromptOptions, StateStore, ToolProvider,
    evaluate_program, parse,
};

#[test]
fn extra_components_register_cleanly_without_changing_standard_82_registry() {
    let std_reg = ComponentRegistry::with_standard_components();
    let base_count = std_reg.component_count();
    assert!(!std_reg.has_renderer("Heatmap"));
    assert!(!std_reg.has_renderer("Gauge"));
    assert!(!std_reg.has_renderer("DiffBlock"));
    assert!(!std_reg.has_renderer("Timeline"));

    let mut reg = ComponentRegistry::with_builtins();
    reg.register_extras();
    assert_eq!(reg.component_count(), base_count + 4);

    for name in ["Heatmap", "Gauge", "DiffBlock", "Timeline"] {
        assert!(reg.has_renderer(name), "missing renderer for {name}");
        assert!(reg.schema(name).is_some(), "missing schema for {name}");
    }

    // Verify all 4 auto-register into generate_system_prompt() via #[derive(OpenUIComponent)].
    let prompt = reg.generate_system_prompt(&PromptOptions::default());
    assert!(prompt.contains("### GPU Extras"));
    assert!(prompt.contains("Heatmap("));
    assert!(prompt.contains("Gauge("));
    assert!(prompt.contains("DiffBlock("));
    assert!(prompt.contains("Timeline("));
}

#[test]
fn extra_components_decode_typed_props_from_openui_lang() {
    let src = r#"
root = Stack([hm, g, d, tl], "col", "m")
hm = Heatmap("Edge P99 Latency", ["us-east", "eu-west"], ["00h", "06h"], [[18, 42], [22, 61]], "thermal", "ms")
g = Gauge("GPU Saturation", 78, 0, 100, "%", "48/64 H100s", "auto")
d = DiffBlock("crates/gpui-openui/src/theme/mod.rs", "@@ -1,2 +1,2 @@\n-old\n+new\n", "rust")
tl = Timeline([{title: "Build", time: "12:01", status: "done", badge: "OK"}], "compact")
"#;

    let mut reg = ComponentRegistry::with_builtins();
    reg.register_extras();
    let parsed = parse(src);
    let mut store = StateStore::new();
    let eval = evaluate_program(&parsed.program, &reg, &mut store, &ToolProvider::new());
    let children = eval
        .root
        .expect("root")
        .prop_array("children")
        .expect("children")
        .to_vec();

    let gpui_openui::Value::Element(hm_node) = &children[0] else {
        panic!("expected Heatmap element");
    };
    let hm = HeatmapProps::from_element_node(hm_node).expect("decode HeatmapProps");
    assert_eq!(hm.title, "Edge P99 Latency");
    assert_eq!(hm.values.len(), 2);

    let gpui_openui::Value::Element(g_node) = &children[1] else {
        panic!("expected Gauge element");
    };
    let g = GaugeProps::from_element_node(g_node).expect("decode GaugeProps");
    assert_eq!(g.label, "GPU Saturation");
    assert_eq!(g.value, 78.0);

    let gpui_openui::Value::Element(d_node) = &children[2] else {
        panic!("expected DiffBlock element");
    };
    let d = DiffBlockProps::from_element_node(d_node).expect("decode DiffBlockProps");
    assert_eq!(d.filename, "crates/gpui-openui/src/theme/mod.rs");

    let gpui_openui::Value::Element(tl_node) = &children[3] else {
        panic!("expected Timeline element");
    };
    let tl = TimelineProps::from_element_node(tl_node).expect("decode TimelineProps");
    assert_eq!(tl.items.len(), 1);
}
