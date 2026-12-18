use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};
use indexmap::IndexMap;

use crate::forms::wrap_with_validation;
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ToggleKind {
    CheckBox,
    Switch,
}

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "CheckBoxGroup",
            "Forms",
            "Interactive group of multi-select checkboxes",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "CheckBoxItem[]"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "Record<string, boolean>").reactive()),
        |n, w, c| render_toggle_group(ToggleKind::CheckBox, n, w, c),
    );

    reg.register_component(
        ComponentSchema::new(
            "CheckBoxItem",
            "Forms",
            "Individual checkbox entry inside CheckBoxGroup",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("description", "string"))
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("defaultChecked", "boolean")),
        render_checkbox_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "SwitchGroup",
            "Forms",
            "Interactive group of toggle switches",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "SwitchItem[]"))
        .prop(PropSchema::optional(
            "variant",
            "\"clear\" | \"card\" | \"sunk\"",
        ))
        .prop(PropSchema::optional("value", "Record<string, boolean>").reactive()),
        |n, w, c| render_toggle_group(ToggleKind::Switch, n, w, c),
    );

    reg.register_component(
        ComponentSchema::new(
            "SwitchItem",
            "Forms",
            "Individual switch toggle inside SwitchGroup",
        )
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional("description", "string"))
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("defaultChecked", "boolean")),
        render_switch_item_standalone,
    );

    // Convenience standalone Checkbox / Switch aliases (used in presets)
    reg.register_component(
        ComponentSchema::new("Checkbox", "Forms", "Standalone reactive boolean checkbox")
            .prop(PropSchema::required("label", "string"))
            .prop(PropSchema::optional("checked", "boolean").reactive())
            .prop(PropSchema::optional("description", "string")),
        |n, w, c| render_standalone_toggle(ToggleKind::CheckBox, n, w, c),
    );

    reg.register_component(
        ComponentSchema::new(
            "Switch",
            "Forms",
            "Standalone reactive boolean toggle switch",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("checked", "boolean").reactive())
        .prop(PropSchema::optional("description", "string")),
        |n, w, c| render_standalone_toggle(ToggleKind::Switch, n, w, c),
    );
}

fn render_toggle_group(
    kind: ToggleKind,
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let default_name = match kind {
        ToggleKind::CheckBox => "checks",
        ToggleKind::Switch => "switches",
    };
    let group_name = node.prop_str("name").unwrap_or_else(|| default_name.into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| group_name.clone());
    let variant = node.prop_str("variant").unwrap_or_else(|| "clear".into());

    let mut base_map: IndexMap<String, Value> = match ctx.state_value(&binding_key) {
        Some(Value::Object(m)) => m.clone(),
        _ => match node.prop("value").map(Value::unwrap_binding) {
            Some(Value::Object(m)) => m.clone(),
            _ => IndexMap::new(),
        },
    };

    // First pass: extract all item specs and populate the complete baseline map
    // BEFORE building any click closures so item 0's click sees defaults for items 1..N.
    struct ItemSpec {
        name: String,
        label: String,
        desc: Option<String>,
        checked: bool,
    }
    let mut specs = Vec::new();
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                let item_name = el
                    .prop_str("name")
                    .unwrap_or_else(|| el.prop_str("label").unwrap_or_default());
                let label = el.prop_str("label").unwrap_or_else(|| item_name.clone());
                let desc = el.prop_str("description");
                let def = el.prop_bool("defaultChecked").unwrap_or(false);
                let checked = base_map
                    .get(&item_name)
                    .and_then(Value::as_bool)
                    .unwrap_or(def);
                base_map
                    .entry(item_name.clone())
                    .or_insert(Value::Bool(checked));
                specs.push(ItemSpec {
                    name: item_name,
                    label,
                    desc,
                    checked,
                });
            }
        }
    }

    let comp_type = match kind {
        ToggleKind::CheckBox => "CheckBoxGroup",
        ToggleKind::Switch => "SwitchGroup",
    };
    let id_prefix = match kind {
        ToggleKind::CheckBox => "cbg",
        ToggleKind::Switch => "swg",
    };

    let mut list = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(if kind == ToggleKind::Switch { 8.0 } else { 6.0 }))
        .when(kind == ToggleKind::Switch && variant == "card", |s| {
            s.p(px(12.0))
                .rounded(px(t.radius_md))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border)
        })
        .when(kind == ToggleKind::Switch && variant == "sunk", |s| {
            s.p(px(12.0)).rounded(px(t.radius_md)).bg(t.bg_subtle)
        });

    for (slot, spec) in specs.into_iter().enumerate() {
        let mut next_map = base_map.clone();
        next_map.insert(spec.name.clone(), Value::Bool(!spec.checked));
        let on_field = ctx.callbacks.on_field_update.clone();
        let form_name = ctx.form_name.clone();
        let field_name = group_name.clone();
        let key = binding_key.clone();

        let text_col = div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .when(kind == ToggleKind::Switch, |s| s.flex_1().min_w_0())
            .child(
                div()
                    .text_size(px(13.0))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_primary)
                    .child(spec.label),
            )
            .when_some(spec.desc.filter(|d| !d.is_empty()), |s, d| {
                s.child(div().text_size(px(11.5)).text_color(t.text_muted).child(d))
            });

        let row = div()
            .id(ctx.element_id(id_prefix, slot))
            .cursor_pointer()
            .flex()
            .flex_row()
            .on_click(move |_, _, _| {
                (on_field)(
                    Some(key.clone()),
                    form_name.clone(),
                    Some(field_name.clone()),
                    Value::Object(next_map.clone()),
                    comp_type,
                );
            });

        let row = match kind {
            ToggleKind::CheckBox => row
                .items_start()
                .gap(px(10.0))
                .py(px(4.0))
                .child(render_check_square(spec.checked, ctx))
                .child(text_col),
            ToggleKind::Switch => row
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(12.0))
                .child(text_col)
                .child(render_switch_track(spec.checked, ctx)),
        };

        list = list.child(row);
    }

    wrap_with_validation(list.into_any_element(), node, &Value::Object(base_map), ctx)
}

fn render_standalone_toggle(
    kind: ToggleKind,
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let desc = node.prop_str("description");
    let prefix = match kind {
        ToggleKind::CheckBox => "chk",
        ToggleKind::Switch => "sw",
    };
    let comp_type = match kind {
        ToggleKind::CheckBox => "Checkbox",
        ToggleKind::Switch => "Switch",
    };
    let binding_key = node
        .prop_binding("checked")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__{prefix}_{}", node.id.as_deref().unwrap_or(&label)));

    let checked = ctx
        .state_value(&binding_key)
        .and_then(Value::as_bool)
        .or_else(|| node.prop_bool("checked"))
        .unwrap_or(false);

    let on_field = ctx.callbacks.on_field_update.clone();
    let form_name = ctx.form_name.clone();
    let field_name = binding_key.clone();
    let next_val = !checked;

    let mut text_col = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .when(kind == ToggleKind::Switch, |s| s.flex_1().min_w_0())
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(label),
        );
    if let Some(d) = desc
        && !d.is_empty()
    {
        text_col = text_col.child(div().text_size(px(11.5)).text_color(t.text_muted).child(d));
    }

    let base = div()
        .id(ctx.element_id(prefix, 0))
        .cursor_pointer()
        .flex()
        .flex_row()
        .py(px(4.0))
        .on_click(move |_ev, _window, _cx| {
            (on_field)(
                Some(binding_key.clone()),
                form_name.clone(),
                Some(field_name.clone()),
                Value::Bool(next_val),
                comp_type,
            );
        });

    match kind {
        ToggleKind::CheckBox => base
            .items_start()
            .gap(px(10.0))
            .child(render_check_square(checked, ctx))
            .child(text_col)
            .into_any_element(),
        ToggleKind::Switch => base
            .w_full()
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .child(text_col)
            .child(render_switch_track(checked, ctx))
            .into_any_element(),
    }
}

pub(crate) fn render_check_square(checked: bool, ctx: &RenderContext<'_>) -> gpui::Div {
    let t = ctx.theme;
    div()
        .mt(px(1.0))
        .w(px(17.0))
        .h(px(17.0))
        .rounded(px(t.radius_sm.min(4.0)))
        .flex()
        .items_center()
        .justify_center()
        .border_1()
        .when(checked, |s| {
            s.bg(t.accent)
                .border_color(t.accent)
                .text_color(t.text_on_accent)
                .text_size(px(11.0))
                .font_weight(FontWeight::BOLD)
                .child("✓")
        })
        .when(!checked, |s| {
            s.bg(t.bg_surface).border_color(t.border_strong)
        })
}

pub(crate) fn render_switch_track(checked: bool, ctx: &RenderContext<'_>) -> gpui::Div {
    let t = ctx.theme;
    div()
        .w(px(34.0))
        .h(px(20.0))
        .px(px(3.0))
        .rounded(px(999.0))
        .flex()
        .flex_row()
        .items_center()
        .when(checked, |s| s.bg(t.accent).justify_end())
        .when(!checked, |s| s.bg(t.border_strong).justify_start())
        .child(
            div()
                .w(px(14.0))
                .h(px(14.0))
                .rounded(px(999.0))
                .bg(t.text_on_accent),
        )
}

fn render_checkbox_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let label = node.prop_str("label").unwrap_or_default();
    let checked = node.prop_bool("defaultChecked").unwrap_or(false);
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .child(render_check_square(checked, ctx))
        .child(
            div()
                .text_size(px(13.0))
                .text_color(ctx.theme.text_primary)
                .child(label),
        )
        .into_any_element()
}

fn render_switch_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let label = node
        .prop_str("label")
        .or_else(|| node.prop_str("name"))
        .unwrap_or_default();
    let checked = node.prop_bool("defaultChecked").unwrap_or(false);
    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(13.0))
                .text_color(ctx.theme.text_primary)
                .child(label),
        )
        .child(render_switch_track(checked, ctx))
        .into_any_element()
}
