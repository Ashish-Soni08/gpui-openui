use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::{icon_glyph, render_pill};
use crate::forms::wrap_with_validation;
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "Select",
            "Forms",
            "Interactive option selector with reactive `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "SelectItem[] | string[]"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive())
        .prop(PropSchema::optional(
            "size",
            "\"small\" | \"medium\" | \"large\"",
        )),
        render_select,
    );

    reg.register_component(
        ComponentSchema::new("SelectItem", "Forms", "Option inside Select")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("label", "string")),
        render_select_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadioGroup",
            "Forms",
            "Interactive single-choice radio group with `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "RadioItem[]"))
        .prop(PropSchema::optional("defaultValue", "string"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_radio_group,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadioItem",
            "Forms",
            "Single radio choice inside RadioGroup",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::optional("description", "string"))
        .prop(PropSchema::required("value", "string")),
        render_radio_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Chips",
            "Forms",
            "Selectable compact chip group (single or multi-select)",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("items", "ChipItem[]"))
        .prop(
            PropSchema::optional("mode", "\"single\" | \"multi\"")
                .with_default(Value::String("single".into())),
        )
        .prop(PropSchema::optional("value", "string | string[]").reactive()),
        render_chips,
    );

    reg.register_component(
        ComponentSchema::new("ChipItem", "Forms", "Selectable chip inside Chips")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("label", "string"))
            .prop(PropSchema::optional("icon", "string"))
            .prop(PropSchema::optional("disabled", "boolean")),
        render_chip_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new("OptionCards", "Forms", "Rich selectable option cards group")
            .prop(PropSchema::required("name", "string"))
            .prop(PropSchema::required("items", "OptionCard[]"))
            .prop(
                PropSchema::optional("mode", "\"single\" | \"multi\"")
                    .with_default(Value::String("single".into())),
            )
            .prop(PropSchema::optional("value", "string | string[]").reactive()),
        render_option_cards,
    );

    reg.register_component(
        ComponentSchema::new("OptionCard", "Forms", "Selectable card inside OptionCards")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("title", "string"))
            .prop(PropSchema::optional("subtitle", "string"))
            .prop(PropSchema::optional("topContent", "Element"))
            .prop(PropSchema::optional("disabled", "boolean")),
        render_option_card_standalone,
    );
}

fn current_selection_set(
    binding_key: &str,
    node: &ElementNode,
    ctx: &RenderContext<'_>,
) -> Vec<String> {
    let raw = ctx
        .state_value(binding_key)
        .or_else(|| node.prop("value"))
        .map(Value::unwrap_binding);
    match raw {
        Some(Value::Array(items)) => items.iter().filter_map(Value::as_opt_string).collect(),
        Some(Value::String(s)) if !s.is_empty() => vec![s.clone()],
        Some(other) => other.as_opt_string().map(|s| vec![s]).unwrap_or_default(),
        None => Vec::new(),
    }
}

fn toggle_multi_selection(current: &[String], target: &str) -> Value {
    let mut next: Vec<String> = current.to_vec();
    if let Some(pos) = next.iter().position(|v| v == target) {
        next.remove(pos);
    } else {
        next.push(target.to_string());
    }
    Value::Array(next.into_iter().map(Value::String).collect())
}

fn render_select(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "select".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let current_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let options: Vec<(String, String)> = node
        .prop_array("items")
        .map(|items| {
            items
                .iter()
                .filter_map(|item| match item {
                    Value::Element(el) => {
                        let v = el.prop_str("value").unwrap_or_default();
                        let l = el.prop_str("label").unwrap_or_else(|| v.clone());
                        Some((v, l))
                    }
                    Value::String(s) => Some((s.clone(), s.clone())),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default();

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));
    for (slot, (val, label)) in options.into_iter().enumerate() {
        let selected = val == current_val;
        let on_field = ctx.callbacks.on_field_update.clone();
        let state_key = binding_key.clone();
        let field_name = name.clone();
        let form_name = ctx.form_name.clone();
        let next_val = val.clone();

        row = row.child(
            div()
                .id(ctx.element_id("sel", slot))
                .cursor_pointer()
                .px(px(11.0))
                .py(px(6.0))
                .rounded(px(t.radius_sm))
                .border_1()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .when(selected, |s| {
                    s.bg(t.accent_soft)
                        .border_color(t.accent)
                        .text_color(t.accent)
                })
                .when(!selected, |s| {
                    s.bg(t.bg_surface)
                        .border_color(t.border_strong)
                        .text_color(t.text_secondary)
                        .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                })
                .on_click(move |_ev, _window, _cx| {
                    (on_field)(
                        Some(state_key.clone()),
                        form_name.clone(),
                        Some(field_name.clone()),
                        Value::String(next_val.clone()),
                        "Select",
                    );
                })
                .child(label),
        );
    }

    wrap_with_validation(
        row.into_any_element(),
        node,
        &Value::String(current_val),
        ctx,
    )
}

fn render_select_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_pill(&node.prop_str("label").unwrap_or_default(), "neutral", ctx).into_any_element()
}

fn render_radio_group(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "radio".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let selected = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .or_else(|| node.prop_str("defaultValue"))
        .unwrap_or_default();

    let mut list = div().flex().flex_col().w_full().gap(px(6.0));
    if let Some(items) = node.prop_array("items") {
        for (slot, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let label = el.prop_str("label").unwrap_or_else(|| val.clone());
                let desc = el.prop_str("description");
                let is_sel = val == selected;
                let on_field = ctx.callbacks.on_field_update.clone();
                let form_name = ctx.form_name.clone();
                let field_name = name.clone();
                let key = binding_key.clone();
                let next_v = val.clone();

                list = list.child(
                    div()
                        .id(ctx.element_id("rad", slot))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(10.0))
                        .py(px(4.0))
                        .on_click(move |_, _, _| {
                            (on_field)(
                                Some(key.clone()),
                                form_name.clone(),
                                Some(field_name.clone()),
                                Value::String(next_v.clone()),
                                "RadioGroup",
                            );
                        })
                        .child(
                            div()
                                .mt(px(2.0))
                                .w(px(16.0))
                                .h(px(16.0))
                                .rounded(px(999.0))
                                .border_1()
                                .flex()
                                .items_center()
                                .justify_center()
                                .border_color(if is_sel { t.accent } else { t.border_strong })
                                .when(is_sel, |s| {
                                    s.child(
                                        div().w(px(8.0)).h(px(8.0)).rounded(px(999.0)).bg(t.accent),
                                    )
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(t.text_primary)
                                        .child(label),
                                )
                                .when_some(desc.filter(|d| !d.is_empty()), |s, d| {
                                    s.child(
                                        div().text_size(px(11.5)).text_color(t.text_muted).child(d),
                                    )
                                }),
                        ),
                );
            }
        }
    }

    wrap_with_validation(list.into_any_element(), node, &Value::String(selected), ctx)
}

fn render_radio_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_pill(&node.prop_str("label").unwrap_or_default(), "neutral", ctx).into_any_element()
}

fn render_chips(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "chips".into());
    let mode = node.prop_str("mode").unwrap_or_else(|| "single".into());
    let is_multi = mode == "multi";
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());
    let selected_set = current_selection_set(&binding_key, node, ctx);

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));
    if let Some(items) = node.prop_array("items") {
        for (slot, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let label = el.prop_str("label").unwrap_or_else(|| val.clone());
                let icon = el.prop_str("icon");
                let disabled = el.prop_bool("disabled").unwrap_or(false);
                let selected = selected_set.iter().any(|s| s == &val);

                let next_value = if is_multi {
                    toggle_multi_selection(&selected_set, &val)
                } else {
                    Value::String(val.clone())
                };
                let on_field = ctx.callbacks.on_field_update.clone();
                let form_name = ctx.form_name.clone();
                let field_name = name.clone();
                let key = binding_key.clone();

                let mut chip = div()
                    .id(ctx.element_id("chip", slot))
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(5.0))
                    .px(px(11.0))
                    .py(px(5.0))
                    .rounded(px(999.0))
                    .border_1()
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .when(disabled, |s| {
                        s.opacity(0.45)
                            .bg(t.bg_subtle)
                            .border_color(t.border)
                            .text_color(t.text_muted)
                    })
                    .when(!disabled && selected, |s| {
                        s.cursor_pointer()
                            .bg(t.accent_soft)
                            .border_color(t.accent)
                            .text_color(t.accent)
                    })
                    .when(!disabled && !selected, |s| {
                        s.cursor_pointer()
                            .bg(t.bg_surface)
                            .border_color(t.border_strong)
                            .text_color(t.text_secondary)
                            .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                    })
                    .when(!disabled, |s| {
                        s.on_click(move |_, _, _| {
                            (on_field)(
                                Some(key.clone()),
                                form_name.clone(),
                                Some(field_name.clone()),
                                next_value.clone(),
                                "Chips",
                            );
                        })
                    });

                if let Some(ic) = icon.filter(|s| !s.is_empty()) {
                    chip = chip.child(icon_glyph(&ic));
                }
                chip = chip.child(label);
                row = row.child(chip);
            }
        }
    }
    row.into_any_element()
}

fn render_chip_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_pill(&node.prop_str("label").unwrap_or_default(), "neutral", ctx).into_any_element()
}

fn render_option_cards(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "options".into());
    let mode = node.prop_str("mode").unwrap_or_else(|| "single".into());
    let is_multi = mode == "multi";
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());
    let selected_set = current_selection_set(&binding_key, node, ctx);

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for (slot, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let title = el.prop_str("title").unwrap_or_else(|| val.clone());
                let subtitle = el.prop_str("subtitle");
                let disabled = el.prop_bool("disabled").unwrap_or(false);
                let selected = selected_set.iter().any(|s| s == &val);

                let next_value = if is_multi {
                    toggle_multi_selection(&selected_set, &val)
                } else {
                    Value::String(val.clone())
                };
                let on_field = ctx.callbacks.on_field_update.clone();
                let form_name = ctx.form_name.clone();
                let field_name = name.clone();
                let key = binding_key.clone();

                let mut card = div()
                    .id(ctx.element_id("optcard", slot))
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(160.0))
                    .p(px(12.0))
                    .gap(px(4.0))
                    .rounded(px(t.radius_md))
                    .border_1()
                    .when(disabled, |s| {
                        s.opacity(0.45).bg(t.bg_subtle).border_color(t.border)
                    })
                    .when(!disabled && selected, |s| {
                        s.cursor_pointer().bg(t.accent_soft).border_color(t.accent)
                    })
                    .when(!disabled && !selected, |s| {
                        s.cursor_pointer()
                            .bg(t.bg_surface)
                            .border_color(t.border)
                            .hover(|h| h.bg(t.bg_hover))
                    })
                    .when(!disabled, |s| {
                        s.on_click(move |_, _, _| {
                            (on_field)(
                                Some(key.clone()),
                                form_name.clone(),
                                Some(field_name.clone()),
                                next_value.clone(),
                                "OptionCards",
                            );
                        })
                    });

                if let Some(Value::Element(top_el)) = el.prop("topContent") {
                    card = card.child(ctx.render_child_at(top_el, slot, window));
                }
                card = card.child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(title),
                );
                if let Some(sub) = subtitle
                    && !sub.is_empty()
                {
                    card = card.child(
                        div()
                            .text_size(px(12.0))
                            .text_color(t.text_secondary)
                            .child(sub),
                    );
                }
                row = row.child(card);
            }
        }
    }
    row.into_any_element()
}

fn render_option_card_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    div()
        .p(px(12.0))
        .rounded(px(t.radius_md))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(node.prop_str("title").unwrap_or_default()),
        )
        .into_any_element()
}
