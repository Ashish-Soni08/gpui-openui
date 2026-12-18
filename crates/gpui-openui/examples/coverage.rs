use gpui_openui::{
    ComponentRegistry, PromptOptions, STANDARD_OPENUI_COMPONENTS, StateStore, ToolProvider,
    evaluate_program, parse,
};
use indexmap::IndexMap;

fn main() {
    let registry = ComponentRegistry::with_standard_components();
    let mut by_group: IndexMap<&str, Vec<(&str, bool, String)>> = IndexMap::new();

    let mut passed = 0usize;
    let total = STANDARD_OPENUI_COMPONENTS.len();

    for &(group, name) in STANDARD_OPENUI_COMPONENTS {
        let has_schema = registry.schema(name).is_some();
        let has_renderer = registry.has_renderer(name);

        // Verify parsing & materializing a minimal call to this component succeeds without errors.
        let sample = format!("root = {name}()\n");
        let parsed = parse(&sample);
        let mut store = StateStore::new();
        let eval = evaluate_program(&parsed.program, &registry, &mut store, &ToolProvider::new());
        let materialized = eval.root.is_some_and(|r| r.component == name);

        let ok = has_schema && has_renderer && materialized;
        if ok {
            passed += 1;
        }
        let sig = registry
            .schema(name)
            .map(|s| s.signature())
            .unwrap_or_else(|| "MISSING".into());
        by_group.entry(group).or_default().push((name, ok, sig));
    }

    println!("gpui-openui — Standard OpenUI 1.0 Component Coverage Check\n");
    for (group, entries) in &by_group {
        let g_ok = entries.iter().filter(|(_, ok, _)| *ok).count();
        println!("  [{group}] ({g_ok}/{})", entries.len());
        for (name, ok, sig) in entries {
            let mark = if *ok { "OK" } else { "MISSING" };
            let short_sig = if sig.chars().count() > 74 {
                let prefix: String = sig.chars().take(71).collect();
                format!("{prefix}...")
            } else {
                sig.clone()
            };
            println!("    [{mark}] {name:<34} {short_sig}");
        }
    }

    let prompt = registry.generate_system_prompt(&PromptOptions::default());
    println!(
        "\nTotal registered components (standard + aliases): {}",
        registry.component_count()
    );
    println!("Generated system prompt size: {} bytes", prompt.len());
    println!("\nRESULT: {passed} / {total} components render");

    assert_eq!(
        passed, total,
        "Expected {total}/{total} standard OpenUI components, got {passed}/{total}"
    );
}
