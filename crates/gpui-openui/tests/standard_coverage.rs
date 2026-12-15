use gpui_openui::{
    ComponentRegistry, PromptOptions, STANDARD_OPENUI_COMPONENTS, StateStore, ToolProvider,
    evaluate_program, parse,
};

#[test]
fn all_82_standard_openui_components_registered_and_renderable() {
    assert_eq!(
        STANDARD_OPENUI_COMPONENTS.len(),
        82,
        "upstream OpenUI standard library defines 82 components"
    );

    let registry = ComponentRegistry::with_builtins();
    let prompt = registry.generate_system_prompt(&PromptOptions::default());

    for &(group, name) in STANDARD_OPENUI_COMPONENTS {
        assert!(
            registry.schema(name).is_some(),
            "missing schema for [{group}] {name}"
        );
        assert!(
            registry.has_renderer(name),
            "missing native GPUI renderer for [{group}] {name}"
        );
        assert!(
            prompt.contains(&format!("{name}(")),
            "system prompt missing signature for {name}"
        );

        let src = format!("root = {name}()\n");
        let parsed = parse(&src);
        let mut store = StateStore::new();
        let eval = evaluate_program(&parsed.program, &registry, &mut store, &ToolProvider::new());
        let root = eval
            .root
            .unwrap_or_else(|| panic!("{name} failed to materialize"));
        assert_eq!(root.component, name);
    }
}
