use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};
use indexmap::IndexMap;

use crate::components::{
    append_single_child, append_value_children, icon_glyph, next_id, render_pill, semantic_colors,
};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value, format_number};

/// Register all 19 standard OpenUI Form components + all 17 Card/CardBlock components
/// (plus backward-compatible `Checkbox` / `Switch` aliases).
pub fn register_form_and_card_components(reg: &mut ComponentRegistry) {
    // ── Forms (19) ──────────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "Form",
            "Forms",
            "Scoped form container with fields and action buttons",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("buttons", "Buttons | Element[]"))
        .prop(PropSchema::optional("fields", "FormControl[]")),
        render_form,
    );

    reg.register_component(
        ComponentSchema::new(
            "FormControl",
            "Forms",
            "Labeled form field wrapper with optional hint",
        )
        .prop(PropSchema::required("label", "string"))
        .prop(PropSchema::required("input", "Element"))
        .prop(PropSchema::optional("hint", "string")),
        render_form_control,
    );

    reg.register_component(
        ComponentSchema::new("Label", "Forms", "Form field text label")
            .prop(PropSchema::required("text", "string")),
        render_label,
    );

    reg.register_component(
        ComponentSchema::new(
            "Input",
            "Forms",
            "Single-line text input field with reactive `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional(
            "type",
            "\"text\" | \"email\" | \"password\" | \"number\" | \"url\"",
        ))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_input,
    );

    reg.register_component(
        ComponentSchema::new(
            "TextArea",
            "Forms",
            "Multi-line text area input with reactive `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::optional("placeholder", "string"))
        .prop(PropSchema::optional("rows", "number").with_default(Value::Number(3.0)))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_textarea,
    );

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
            "DatePicker",
            "Forms",
            "Interactive date / date-range selector with `$binding`",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(
            PropSchema::optional("mode", "\"single\" | \"range\"")
                .with_default(Value::String("single".into())),
        )
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "string").reactive()),
        render_date_picker,
    );

    reg.register_component(
        ComponentSchema::new(
            "Slider",
            "Forms",
            "Interactive continuous or discrete numeric range slider",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required(
            "variant",
            "\"continuous\" | \"discrete\"",
        ))
        .prop(PropSchema::required("min", "number"))
        .prop(PropSchema::required("max", "number"))
        .prop(PropSchema::optional("step", "number"))
        .prop(PropSchema::optional("defaultValue", "number[]"))
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional("rules", "object"))
        .prop(PropSchema::optional("value", "number[]").reactive()),
        render_slider,
    );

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
        render_checkbox_group,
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
        render_switch_group,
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

    // Convenience standalone Checkbox / Switch aliases (used in existing presets)
    reg.register_component(
        ComponentSchema::new("Checkbox", "Forms", "Standalone reactive boolean checkbox")
            .prop(PropSchema::required("label", "string"))
            .prop(PropSchema::optional("checked", "boolean").reactive())
            .prop(PropSchema::optional("description", "string")),
        render_checkbox,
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
        render_switch,
    );

    // ── Cards & Card Building Blocks (17) ───────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "SnippetCardBlock",
            "Cards",
            "Two-column grid of compact label/value snippet cards",
        )
        .prop(PropSchema::required("items", "SnippetCardItem[]")),
        render_card_grid_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "SnippetCardItem",
            "Cards",
            "Row-style snippet card with lhs and rhs slots",
        )
        .prop(PropSchema::required("id", "string"))
        .prop(PropSchema::required("lhs", "Element | string"))
        .prop(PropSchema::required("rhs", "Element | string")),
        render_snippet_card_item,
    );

    reg.register_component(
        ComponentSchema::new(
            "OverviewCardBlock",
            "Cards",
            "Grid of compact overview cards with top and bottom slots",
        )
        .prop(PropSchema::required("items", "OverviewCardItem[]"))
        .prop(PropSchema::optional("layout", "\"grid\" | \"carousel\"")),
        render_card_grid_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "OverviewCardItem",
            "Cards",
            "Overview card with top heading and bottom value/detail",
        )
        .prop(PropSchema::required("id", "string"))
        .prop(PropSchema::required("top", "Element | string"))
        .prop(PropSchema::required("bottom", "Element | string")),
        render_overview_card_item,
    );

    reg.register_component(
        ComponentSchema::new("ContextCardBlock", "Cards", "Grid of tinted context cards")
            .prop(PropSchema::required("items", "ContextCardItem[]"))
            .prop(PropSchema::optional("layout", "\"grid\" | \"carousel\"")),
        render_card_grid_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "ContextCardItem",
            "Cards",
            "Tinted context card with title and body",
        )
        .prop(PropSchema::required("id", "string"))
        .prop(PropSchema::required("title", "string | Element"))
        .prop(PropSchema::required("body", "string | Element"))
        .prop(PropSchema::optional("bgColor", "string"))
        .prop(PropSchema::optional("bgImageSrc", "string"))
        .prop(PropSchema::optional("bgImageAlt", "string")),
        render_context_card_item,
    );

    reg.register_component(
        ComponentSchema::new(
            "CompositeCardBlock",
            "Cards",
            "Grid of rich multi-slot composite cards",
        )
        .prop(PropSchema::required("items", "CompositeCardItem[]"))
        .prop(PropSchema::optional("layout", "\"grid\" | \"carousel\"")),
        render_card_grid_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "CompositeCardItem",
            "Cards",
            "Rich card with header, body, and footer slots",
        )
        .prop(PropSchema::required("id", "string"))
        .prop(PropSchema::optional("header", "Element | string"))
        .prop(PropSchema::required("body", "Element | Element[] | string"))
        .prop(PropSchema::optional("footer", "Element | string")),
        render_composite_card_item,
    );

    reg.register_component(
        ComponentSchema::new(
            "VisualCardBlock",
            "Cards",
            "Grid of visual media-first cards",
        )
        .prop(PropSchema::required("items", "VisualCardItem[]"))
        .prop(PropSchema::optional("layout", "\"grid\" | \"carousel\"")),
        render_card_grid_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "VisualCardItem",
            "Cards",
            "Photo-first visual card with body and optional tag",
        )
        .prop(PropSchema::required("body", "Element | string"))
        .prop(PropSchema::required("id", "string"))
        .prop(PropSchema::optional("bgImageSrc", "string"))
        .prop(PropSchema::optional("tag", "string | Element"))
        .prop(PropSchema::optional("bgImageAlt", "string")),
        render_visual_card_item,
    );

    reg.register_component(
        ComponentSchema::new("Text", "Cards", "Plain text line with optional subtext or variant")
            .prop(PropSchema::required("text", "string"))
            .prop(PropSchema::optional("variant", "\"body\" | \"muted\" | \"small\" | \"mono\" | \"number\" | \"large-heavy\" | \"heavy\""))
            .prop(PropSchema::optional("subtext", "string")),
        render_card_text,
    );

    reg.register_component(
        ComponentSchema::new(
            "BoldText",
            "Cards",
            "Emphasized bold text line with optional subtext",
        )
        .prop(PropSchema::required("text", "string"))
        .prop(PropSchema::optional("subtext", "string"))
        .prop(PropSchema::optional("variant", "\"default\" | \"number\"")),
        render_bold_text,
    );

    reg.register_component(
        ComponentSchema::new(
            "IconText",
            "Cards",
            "Horizontal icon badge with title and optional subtitle",
        )
        .prop(PropSchema::required("icon", "string"))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string")),
        render_icon_text,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageText",
            "Cards",
            "Thumbnail tile with title and optional subtitle",
        )
        .prop(PropSchema::required("src", "string"))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("alt", "string")),
        render_image_text,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageTextLarge",
            "Cards",
            "Full-width banner card with bold title and subtitle",
        )
        .prop(PropSchema::required("src", "string"))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("alt", "string")),
        render_image_text_large,
    );

    reg.register_component(
        ComponentSchema::new(
            "MetricIndicatorInline",
            "Cards",
            "Headline metric value with inline +/- trend delta",
        )
        .prop(PropSchema::required("value", "string | number"))
        .prop(PropSchema::optional("delta", "string"))
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional(
            "trend",
            "\"up\" | \"down\" | \"neutral\"",
        )),
        render_metric_indicator_inline,
    );

    reg.register_component(
        ComponentSchema::new(
            "MetricIndicatorWithStrikethrough",
            "Cards",
            "Headline metric paired with a previous/baseline value",
        )
        .prop(PropSchema::required("value", "string | number"))
        .prop(PropSchema::required("previous", "string | number"))
        .prop(PropSchema::optional("label", "string")),
        render_metric_indicator_strikethrough,
    );
}

// ── Form Renderers ──────────────────────────────────────────────────────────

fn render_form(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let form_name = node.prop_str("name").unwrap_or_else(|| "form".into());
    let scoped = ctx.with_form(form_name);

    let mut d = div().flex().flex_col().w_full().min_w_0().gap(px(12.0));
    d = append_value_children(d, node.prop("fields"), window, &scoped, false);
    if let Some(buttons) = node.prop("buttons") {
        d = append_single_child(d, buttons, window, &scoped, false);
    }
    d.into_any_element()
}

fn render_form_control(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let hint = node.prop_str("hint");

    let mut d = div().flex().flex_col().w_full().gap(px(5.0)).child(
        div()
            .text_size(px(12.0))
            .font_weight(FontWeight::MEDIUM)
            .text_color(t.text_secondary)
            .child(label),
    );
    if let Some(input) = node.prop("input") {
        d = append_single_child(d, input, window, ctx, false);
    }
    if let Some(h) = hint
        && !h.is_empty()
    {
        d = d.child(div().text_size(px(11.5)).text_color(t.text_muted).child(h));
    }
    d.into_any_element()
}

fn render_label(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    div()
        .text_size(px(12.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ctx.theme.text_secondary)
        .child(node.prop_str("text").unwrap_or_default())
        .into_any_element()
}

fn render_input(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "field".into());
    let placeholder = node.prop_str("placeholder").unwrap_or_default();
    let input_type = node.prop_str("type").unwrap_or_else(|| "text".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let current_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let display = if current_val.is_empty() {
        placeholder.clone()
    } else if input_type == "password" {
        "•".repeat(current_val.chars().count())
    } else {
        current_val.clone()
    };

    let on_state = ctx.callbacks.on_state_change.clone();
    let on_form = ctx.callbacks.on_form_field.clone();
    let form_name = ctx.form_name.clone();
    let next_sample = if input_type == "number" {
        let cur = current_val.trim().parse::<i64>().unwrap_or(10);
        (cur + 5).to_string()
    } else if current_val.is_empty() && !placeholder.is_empty() {
        placeholder.clone()
    } else {
        current_val.clone()
    };

    div()
        .id(next_id("input"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(7.0))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(t.border_strong)
        .hover(|s| s.border_color(t.accent))
        .on_click(move |_ev, _window, _cx| {
            let val = Value::String(next_sample.clone());
            (on_state)(binding_key.clone(), val.clone());
            (on_form)(form_name.clone(), name.clone(), val);
        })
        .child(
            div()
                .text_size(px(13.0))
                .text_color(if current_val.is_empty() {
                    t.text_muted
                } else {
                    t.text_primary
                })
                .child(display),
        )
        .child(
            div()
                .text_size(px(10.5))
                .font_family("JetBrains Mono")
                .text_color(t.text_muted)
                .child(input_type),
        )
        .into_any_element()
}

fn render_textarea(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "notes".into());
    let placeholder = node.prop_str("placeholder").unwrap_or_default();
    let rows = node.prop_f64("rows").unwrap_or(3.0).clamp(2.0, 10.0) as f32;
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let current_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let display = if current_val.is_empty() {
        placeholder.clone()
    } else {
        current_val.clone()
    };

    let on_state = ctx.callbacks.on_state_change.clone();
    let on_form = ctx.callbacks.on_form_field.clone();
    let form_name = ctx.form_name.clone();
    let fill = if current_val.is_empty() {
        placeholder
    } else {
        current_val.clone()
    };

    div()
        .id(next_id("textarea"))
        .cursor_pointer()
        .w_full()
        .min_h(px(rows * 22.0 + 16.0))
        .p(px(10.0))
        .rounded(px(7.0))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(t.border_strong)
        .hover(|s| s.border_color(t.accent))
        .text_size(px(12.5))
        .text_color(if current_val.is_empty() {
            t.text_muted
        } else {
            t.text_primary
        })
        .on_click(move |_ev, _window, _cx| {
            let val = Value::String(fill.clone());
            (on_state)(binding_key.clone(), val.clone());
            (on_form)(form_name.clone(), name.clone(), val);
        })
        .child(display)
        .into_any_element()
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
    for (val, label) in options {
        let selected = val == current_val;
        let on_state = ctx.callbacks.on_state_change.clone();
        let on_form = ctx.callbacks.on_form_field.clone();
        let state_key = binding_key.clone();
        let field_name = name.clone();
        let form_name = ctx.form_name.clone();
        let next_val = val.clone();

        row = row.child(
            div()
                .id(next_id("sel"))
                .cursor_pointer()
                .px(px(11.0))
                .py(px(6.0))
                .rounded(px(7.0))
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
                    let v = Value::String(next_val.clone());
                    (on_state)(state_key.clone(), v.clone());
                    (on_form)(form_name.clone(), field_name.clone(), v);
                })
                .child(label),
        );
    }
    row.into_any_element()
}

fn render_select_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_pill(&node.prop_str("label").unwrap_or_default(), "neutral", ctx).into_any_element()
}

fn render_date_picker(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "date".into());
    let mode = node.prop_str("mode").unwrap_or_else(|| "single".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let presets = if mode == "range" {
        [
            "2026-12-01 → 2026-12-07",
            "2026-12-01 → 2026-12-15",
            "2026-11-15 → 2026-12-15",
        ]
    } else {
        ["2026-12-15", "2026-12-20", "2026-12-31"]
    };

    let current = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_else(|| presets[0].to_string());

    let next_idx = presets
        .iter()
        .position(|p| *p == current)
        .map(|i| (i + 1) % presets.len())
        .unwrap_or(0);
    let next_val = presets[next_idx].to_string();

    let on_state = ctx.callbacks.on_state_change.clone();
    let on_form = ctx.callbacks.on_form_field.clone();
    let form_name = ctx.form_name.clone();

    div()
        .id(next_id("date"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(11.0))
        .py(px(8.0))
        .rounded(px(7.0))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(t.border_strong)
        .hover(|s| s.border_color(t.accent))
        .on_click(move |_ev, _window, _cx| {
            let v = Value::String(next_val.clone());
            (on_state)(binding_key.clone(), v.clone());
            (on_form)(form_name.clone(), name.clone(), v);
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(div().text_size(px(12.5)).text_color(t.accent).child("◫"))
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(12.5))
                        .text_color(t.text_primary)
                        .child(current),
                ),
        )
        .child(
            div()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(mode),
        )
        .into_any_element()
}

fn render_slider(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "slider".into());
    let min = node.prop_f64("min").unwrap_or(0.0);
    let max = node.prop_f64("max").unwrap_or(100.0).max(min + 1.0);
    let step = node.prop_f64("step").unwrap_or((max - min) / 10.0).max(0.1);
    let label = node.prop_str("label").unwrap_or_else(|| name.clone());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let extract_num = |v: &Value| -> Option<f64> {
        match v {
            Value::Array(a) => a.first().and_then(Value::as_f64),
            other => other.as_f64(),
        }
    };

    let current = ctx
        .state_value(&binding_key)
        .and_then(extract_num)
        .or_else(|| node.prop("value").and_then(extract_num))
        .or_else(|| node.prop("defaultValue").and_then(extract_num))
        .unwrap_or((min + max) / 2.0)
        .clamp(min, max);

    let frac = ((current - min) / (max - min)).clamp(0.0, 1.0) as f32;
    let dec_val = (current - step).max(min);
    let inc_val = (current + step).min(max);

    let on_state_dec = ctx.callbacks.on_state_change.clone();
    let on_state_inc = ctx.callbacks.on_state_change.clone();
    let key_dec = binding_key.clone();
    let key_inc = binding_key;

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_secondary)
                        .child(label),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(format_number(current)),
                ),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .id(next_id("sld-dec"))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .bg(t.bg_subtle)
                        .border_1()
                        .border_color(t.border_strong)
                        .text_size(px(12.0))
                        .text_color(t.text_primary)
                        .on_click(move |_, _, _| {
                            (on_state_dec)(
                                key_dec.clone(),
                                Value::Array(vec![Value::Number(dec_val)]),
                            );
                        })
                        .child("−"),
                )
                .child(
                    div()
                        .flex_1()
                        .h(px(7.0))
                        .rounded(px(999.0))
                        .bg(t.bg_subtle)
                        .overflow_hidden()
                        .child(div().h_full().w(gpui::relative(frac)).bg(t.accent)),
                )
                .child(
                    div()
                        .id(next_id("sld-inc"))
                        .cursor_pointer()
                        .px(px(7.0))
                        .py(px(2.0))
                        .rounded(px(5.0))
                        .bg(t.bg_subtle)
                        .border_1()
                        .border_color(t.border_strong)
                        .text_size(px(12.0))
                        .text_color(t.text_primary)
                        .on_click(move |_, _, _| {
                            (on_state_inc)(
                                key_inc.clone(),
                                Value::Array(vec![Value::Number(inc_val)]),
                            );
                        })
                        .child("+"),
                ),
        )
        .into_any_element()
}

fn render_checkbox_group(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let group_name = node.prop_str("name").unwrap_or_else(|| "checks".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| group_name.clone());

    let mut current_map: IndexMap<String, Value> = match ctx.state_value(&binding_key) {
        Some(Value::Object(m)) => m.clone(),
        _ => IndexMap::new(),
    };

    let mut list = div().flex().flex_col().w_full().gap(px(6.0));
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                let item_name = el
                    .prop_str("name")
                    .unwrap_or_else(|| el.prop_str("label").unwrap_or_default());
                let label = el.prop_str("label").unwrap_or_else(|| item_name.clone());
                let desc = el.prop_str("description");
                let def = el.prop_bool("defaultChecked").unwrap_or(false);
                let checked = current_map
                    .get(&item_name)
                    .and_then(Value::as_bool)
                    .unwrap_or(def);
                current_map
                    .entry(item_name.clone())
                    .or_insert(Value::Bool(checked));

                let mut next_map = current_map.clone();
                next_map.insert(item_name.clone(), Value::Bool(!checked));
                let on_state = ctx.callbacks.on_state_change.clone();
                let key = binding_key.clone();

                list = list.child(
                    div()
                        .id(next_id("cbg"))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(10.0))
                        .py(px(4.0))
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::Object(next_map.clone()));
                        })
                        .child(render_check_square(checked, ctx))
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
    list.into_any_element()
}

fn render_check_square(checked: bool, ctx: &RenderContext<'_>) -> gpui::Div {
    let t = ctx.theme;
    div()
        .mt(px(1.0))
        .w(px(17.0))
        .h(px(17.0))
        .rounded(px(4.0))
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
        for item in items {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let label = el.prop_str("label").unwrap_or_else(|| val.clone());
                let desc = el.prop_str("description");
                let is_sel = val == selected;
                let on_state = ctx.callbacks.on_state_change.clone();
                let key = binding_key.clone();
                let next_v = val.clone();

                list = list.child(
                    div()
                        .id(next_id("rad"))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_start()
                        .gap(px(10.0))
                        .py(px(4.0))
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::String(next_v.clone()));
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
    list.into_any_element()
}

fn render_radio_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_pill(&node.prop_str("label").unwrap_or_default(), "neutral", ctx).into_any_element()
}

fn render_switch_group(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "switches".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());

    let mut current_map: IndexMap<String, Value> = match ctx.state_value(&binding_key) {
        Some(Value::Object(m)) => m.clone(),
        _ => IndexMap::new(),
    };

    let mut list = div().flex().flex_col().w_full().gap(px(8.0));
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                let item_name = el.prop_str("name").unwrap_or_default();
                let label = el.prop_str("label").unwrap_or_else(|| item_name.clone());
                let desc = el.prop_str("description");
                let def = el.prop_bool("defaultChecked").unwrap_or(false);
                let checked = current_map
                    .get(&item_name)
                    .and_then(Value::as_bool)
                    .unwrap_or(def);
                current_map
                    .entry(item_name.clone())
                    .or_insert(Value::Bool(checked));

                let mut next_map = current_map.clone();
                next_map.insert(item_name.clone(), Value::Bool(!checked));
                let on_state = ctx.callbacks.on_state_change.clone();
                let key = binding_key.clone();

                list = list.child(
                    div()
                        .id(next_id("swg"))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .gap(px(12.0))
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::Object(next_map.clone()));
                        })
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
                        )
                        .child(render_switch_track(checked, ctx)),
                );
            }
        }
    }
    list.into_any_element()
}

fn render_switch_track(checked: bool, ctx: &RenderContext<'_>) -> gpui::Div {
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

fn render_chips(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let name = node.prop_str("name").unwrap_or_else(|| "chips".into());
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());
    let current = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(6.0));
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let label = el.prop_str("label").unwrap_or_else(|| val.clone());
                let icon = el.prop_str("icon");
                let selected = val == current;
                let on_state = ctx.callbacks.on_state_change.clone();
                let key = binding_key.clone();
                let next_v = val.clone();

                row = row.child(
                    div()
                        .id(next_id("chip"))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(5.0))
                        .px(px(10.0))
                        .py(px(5.0))
                        .rounded(px(999.0))
                        .border_1()
                        .text_size(px(12.0))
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
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::String(next_v.clone()));
                        })
                        .when_some(icon, |s, ic| s.child(icon_glyph(&ic)))
                        .child(label),
                );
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
    let binding_key = node
        .prop_binding("value")
        .map(str::to_string)
        .unwrap_or_else(|| name.clone());
    let current = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("value"))
        .unwrap_or_default();

    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                let val = el.prop_str("value").unwrap_or_default();
                let title = el.prop_str("title").unwrap_or_else(|| val.clone());
                let subtitle = el.prop_str("subtitle");
                let selected = val == current;
                let on_state = ctx.callbacks.on_state_change.clone();
                let key = binding_key.clone();
                let next_v = val.clone();

                let mut card = div()
                    .id(next_id("optcard"))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(160.0))
                    .p(px(12.0))
                    .gap(px(4.0))
                    .rounded(px(9.0))
                    .border_1()
                    .when(selected, |s| s.bg(t.accent_soft).border_color(t.accent))
                    .when(!selected, |s| {
                        s.bg(t.bg_surface)
                            .border_color(t.border)
                            .hover(|h| h.bg(t.bg_hover))
                    })
                    .on_click(move |_, _, _| {
                        (on_state)(key.clone(), Value::String(next_v.clone()));
                    });

                if let Some(Value::Element(top_el)) = el.prop("topContent") {
                    card = card.child(ctx.render_child(top_el, window));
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
        .rounded(px(8.0))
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

fn render_checkbox(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let desc = node.prop_str("description");
    let binding_key = node
        .prop_binding("checked")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__chk_{}", node.id.as_deref().unwrap_or(&label)));

    let checked = ctx
        .state_value(&binding_key)
        .and_then(Value::as_bool)
        .or_else(|| node.prop_bool("checked"))
        .unwrap_or(false);

    let on_state = ctx.callbacks.on_state_change.clone();
    let next_val = !checked;

    let mut text_col = div().flex().flex_col().gap(px(2.0)).child(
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

    div()
        .id(next_id("chk"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .items_start()
        .gap(px(10.0))
        .py(px(4.0))
        .on_click(move |_ev, _window, _cx| {
            (on_state)(binding_key.clone(), Value::Bool(next_val));
        })
        .child(render_check_square(checked, ctx))
        .child(text_col)
        .into_any_element()
}

fn render_switch(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let label = node.prop_str("label").unwrap_or_default();
    let desc = node.prop_str("description");
    let binding_key = node
        .prop_binding("checked")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__sw_{}", node.id.as_deref().unwrap_or(&label)));

    let checked = ctx
        .state_value(&binding_key)
        .and_then(Value::as_bool)
        .or_else(|| node.prop_bool("checked"))
        .unwrap_or(false);

    let on_state = ctx.callbacks.on_state_change.clone();
    let next_val = !checked;

    let mut text_col = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .flex_1()
        .min_w_0()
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

    div()
        .id(next_id("sw"))
        .cursor_pointer()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .py(px(4.0))
        .on_click(move |_ev, _window, _cx| {
            (on_state)(binding_key.clone(), Value::Bool(next_val));
        })
        .child(text_col)
        .child(render_switch_track(checked, ctx))
        .into_any_element()
}

// ── Card & CardBlock Renderers (17) ─────────────────────────────────────────

fn render_card_grid_block(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for item in items {
            if let Value::Element(el) = item {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(240.0))
                        .child(ctx.render_child(el, window)),
                );
            }
        }
    }
    row.into_any_element()
}

fn render_snippet_card_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut row = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(9.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(lhs) = node.prop("lhs") {
        row = append_single_child(row, lhs, window, ctx, false);
    }
    if let Some(rhs) = node.prop("rhs") {
        row = append_single_child(row, rhs, window, ctx, false);
    }
    row.into_any_element()
}

fn render_overview_card_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut card = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(10.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(top) = node.prop("top") {
        card = append_single_child(card, top, window, ctx, false);
    }
    if let Some(bottom) = node.prop("bottom") {
        card = append_single_child(card, bottom, window, ctx, false);
    }
    card.into_any_element()
}

fn render_context_card_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut card = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .p(px(14.0))
        .rounded(px(10.0))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border_strong);
    if let Some(title) = node.prop("title") {
        card = append_single_child(card, title, window, ctx, false);
    }
    if let Some(body) = node.prop("body") {
        card = append_single_child(card, body, window, ctx, false);
    }
    card.into_any_element()
}

fn render_composite_card_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut card = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(10.0))
        .p(px(14.0))
        .rounded(px(10.0))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(header) = node.prop("header") {
        card = append_single_child(card, header, window, ctx, false);
    }
    if let Some(body) = node.prop("body") {
        card = append_value_children(card, Some(body), window, ctx, false);
    }
    if let Some(footer) = node.prop("footer") {
        let mut foot = div()
            .pt(px(8.0))
            .border_t_1()
            .border_color(t.border)
            .flex()
            .flex_row()
            .items_center()
            .justify_between();
        foot = append_single_child(foot, footer, window, ctx, false);
        card = card.child(foot);
    }
    card.into_any_element()
}

fn render_visual_card_item(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut card = div()
        .flex()
        .flex_col()
        .w_full()
        .justify_between()
        .min_h(px(120.0))
        .p(px(14.0))
        .gap(px(10.0))
        .rounded(px(10.0))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_strong);

    if let Some(tag) = node.prop("tag") {
        let mut top = div().flex().flex_row().justify_between().items_center();
        match tag {
            Value::Element(el) => top = top.child(ctx.render_child(el, window)),
            Value::String(s) => top = top.child(render_pill(s, "accent", ctx)),
            _ => {}
        }
        card = card.child(top);
    }

    if let Some(body) = node.prop("body") {
        card = append_single_child(card, body, window, ctx, false);
    }

    card.into_any_element()
}

fn render_card_text(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let variant = node.prop_str("variant").unwrap_or_else(|| "body".into());
    let subtext = node.prop_str("subtext");

    let (size, weight, color, mono) = match variant.as_str() {
        "large-heavy" => (18.0, FontWeight::SEMIBOLD, t.text_primary, false),
        "heavy" => (14.0, FontWeight::SEMIBOLD, t.text_primary, false),
        "small" => (12.0, FontWeight::NORMAL, t.text_secondary, false),
        "muted" => (12.5, FontWeight::NORMAL, t.text_muted, false),
        "mono" | "number" => (13.0, FontWeight::MEDIUM, t.text_primary, true),
        _ => (13.5, FontWeight::NORMAL, t.text_primary, false),
    };

    let mut d = div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .when(mono, |s| s.font_family("JetBrains Mono"))
        .child(text);

    if let Some(sub) = subtext
        && !sub.is_empty()
    {
        return div()
            .flex()
            .flex_col()
            .gap(px(2.0))
            .child(d)
            .child(
                div()
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .child(sub),
            )
            .into_any_element();
    }

    d = d.line_height(px(size * 1.45));
    d.into_any_element()
}

fn render_bold_text(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let sub = node.prop_str("subtext");
    let is_num = node.prop_str("variant").as_deref() == Some("number");

    let mut col = div().flex().flex_col().gap(px(2.0)).child(
        div()
            .text_size(px(14.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_primary)
            .when(is_num, |s| s.font_family("JetBrains Mono"))
            .child(text),
    );
    if let Some(s) = sub
        && !s.is_empty()
    {
        col = col.child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(s),
        );
    }
    col.into_any_element()
}

fn render_icon_text(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let icon = node.prop_str("icon").unwrap_or_else(|| "sparkles".into());
    let title = node.prop_str("title").unwrap_or_default();
    let sub = node.prop_str("subtitle");

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(28.0))
                .h(px(28.0))
                .rounded(px(7.0))
                .bg(t.accent_soft)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(13.0))
                .text_color(t.accent)
                .child(icon_glyph(&icon)),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child(title),
                )
                .when_some(sub.filter(|s| !s.is_empty()), |d, s| {
                    d.child(div().text_size(px(11.5)).text_color(t.text_muted).child(s))
                }),
        )
        .into_any_element()
}

fn render_image_text(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let sub = node.prop_str("subtitle");
    let initials: String = title
        .split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .collect::<String>()
        .to_uppercase();

    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .child(
            div()
                .w(px(34.0))
                .h(px(34.0))
                .rounded(px(8.0))
                .bg(t.accent_soft)
                .border_1()
                .border_color(t.border_strong)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.accent)
                .child(if initials.is_empty() {
                    "IMG".into()
                } else {
                    initials
                }),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child(title),
                )
                .when_some(sub.filter(|s| !s.is_empty()), |d, s| {
                    d.child(
                        div()
                            .text_size(px(11.5))
                            .text_color(t.text_secondary)
                            .child(s),
                    )
                }),
        )
        .into_any_element()
}

fn render_image_text_large(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let sub = node.prop_str("subtitle");
    let alt = node.prop_str("alt").unwrap_or_else(|| title.clone());

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .child(
            div()
                .w_full()
                .h(px(88.0))
                .rounded(px(8.0))
                .bg(t.bg_subtle)
                .border_1()
                .border_color(t.border)
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(12.0))
                .text_color(t.text_muted)
                .child(format!("◫ {alt}")),
        )
        .child(
            div()
                .text_size(px(14.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        )
        .when_some(sub.filter(|s| !s.is_empty()), |d, s| {
            d.child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.text_secondary)
                    .child(s),
            )
        })
        .into_any_element()
}

fn render_metric_indicator_inline(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let value = node.prop_str("value").unwrap_or_else(|| "0".into());
    let delta = node.prop_str("delta");
    let label = node.prop_str("label");
    let trend = node.prop_str("trend").unwrap_or_else(|| {
        if delta.as_deref().is_some_and(|d| d.starts_with('+')) {
            "up".into()
        } else if delta.as_deref().is_some_and(|d| d.starts_with('-')) {
            "down".into()
        } else {
            "neutral".into()
        }
    });
    let (fg, bg) = semantic_colors(&trend, ctx);

    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .when_some(label.filter(|l| !l.is_empty()), |d, l| {
            d.child(
                div()
                    .text_size(px(11.5))
                    .text_color(t.text_secondary)
                    .child(l),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
                .when_some(delta.filter(|s| !s.is_empty()), |r, s| {
                    r.child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(bg)
                            .font_family("JetBrains Mono")
                            .text_size(px(11.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(fg)
                            .child(s),
                    )
                }),
        )
        .into_any_element()
}

fn render_metric_indicator_strikethrough(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let value = node.prop_str("value").unwrap_or_else(|| "0".into());
    let prev = node.prop_str("previous").unwrap_or_default();
    let label = node.prop_str("label");

    div()
        .flex()
        .flex_col()
        .gap(px(3.0))
        .when_some(label.filter(|l| !l.is_empty()), |d, l| {
            d.child(
                div()
                    .text_size(px(11.5))
                    .text_color(t.text_secondary)
                    .child(l),
            )
        })
        .child(
            div()
                .flex()
                .flex_row()
                .items_baseline()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(12.5))
                        .line_through()
                        .text_color(t.text_muted)
                        .child(prev),
                ),
        )
        .into_any_element()
}
