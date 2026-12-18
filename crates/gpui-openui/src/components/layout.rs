use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::primitives::{append_value_children, apply_align, apply_justify, gap_px};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "Stack",
            "Layout",
            "Flex container stacking children vertically or horizontally",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional("direction", "\"column\" | \"row\"")
                .with_default(Value::String("column".into())),
        )
        .prop(
            PropSchema::optional(
                "gap",
                "\"none\" | \"xs\" | \"s\" | \"m\" | \"l\" | \"xl\" | number",
            )
            .with_default(Value::String("m".into())),
        )
        .prop(PropSchema::optional(
            "align",
            "\"start\" | \"center\" | \"end\" | \"stretch\"",
        ))
        .prop(PropSchema::optional(
            "justify",
            "\"start\" | \"center\" | \"end\" | \"between\"",
        ))
        .prop(PropSchema::optional("wrap", "boolean")),
        render_stack,
    );

    reg.register_component(
        ComponentSchema::new(
            "Tabs",
            "Layout",
            "Tabbed container switching between TabItem panels",
        )
        .prop(PropSchema::required("items", "TabItem[]"))
        .prop(PropSchema::optional("active", "string").reactive()),
        render_tabs,
    );

    reg.register_component(
        ComponentSchema::new("TabItem", "Layout", "Single tab entry inside Tabs")
            .prop(PropSchema::required("value", "string"))
            .prop(PropSchema::required("trigger", "string"))
            .prop(PropSchema::required("content", "Element | Element[]")),
        render_tab_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new("Accordion", "Layout", "Collapsible vertical sections")
            .prop(PropSchema::required("items", "AccordionItem[]")),
        render_accordion,
    );

    reg.register_component(
        ComponentSchema::new(
            "AccordionItem",
            "Layout",
            "Single collapsible section inside Accordion",
        )
        .prop(PropSchema::required("value", "string"))
        .prop(PropSchema::required("trigger", "string"))
        .prop(PropSchema::required("content", "Element | Element[]")),
        render_accordion_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Steps",
            "Layout",
            "Numbered step-by-step progression timeline",
        )
        .prop(PropSchema::required("items", "StepsItem[]")),
        render_steps,
    );

    reg.register_component(
        ComponentSchema::new("StepsItem", "Layout", "Single numbered step inside Steps")
            .prop(PropSchema::required("title", "string"))
            .prop(PropSchema::required("details", "string")),
        render_steps_item_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Carousel",
            "Layout",
            "Horizontal scrollable row of slides/cards",
        )
        .prop(PropSchema::required("children", "Element[] | Element[][]"))
        .prop(
            PropSchema::optional("variant", "\"card\" | \"sunk\"")
                .with_default(Value::String("card".into())),
        ),
        render_carousel,
    );

    reg.register_component(
        ComponentSchema::new(
            "Separator",
            "Layout",
            "Visual horizontal or vertical divider",
        )
        .prop(
            PropSchema::optional("orientation", "\"horizontal\" | \"vertical\"")
                .with_default(Value::String("horizontal".into())),
        )
        .prop(PropSchema::optional("decorative", "boolean")),
        render_separator,
    );

    reg.register_component(
        ComponentSchema::new(
            "Modal",
            "Layout",
            "Dialog panel controlled by reactive `$open` boolean",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("open", "boolean").reactive())
        .prop(PropSchema::required("children", "Element[]"))
        .prop(PropSchema::optional("size", "\"sm\" | \"md\" | \"lg\"")),
        render_modal,
    );

    // Ergonomic aliases
    reg.register_component(
        ComponentSchema::new(
            "Row",
            "Layout",
            "Horizontal flex row container (alias for Stack row)",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional("gap", "\"xs\" | \"s\" | \"m\" | \"l\" | number")
                .with_default(Value::String("m".into())),
        )
        .prop(PropSchema::optional(
            "align",
            "\"start\" | \"center\" | \"end\" | \"stretch\"",
        ))
        .prop(PropSchema::optional(
            "justify",
            "\"start\" | \"center\" | \"end\" | \"between\"",
        ))
        .prop(PropSchema::optional("wrap", "boolean")),
        render_row,
    );

    reg.register_component(
        ComponentSchema::new(
            "Divider",
            "Layout",
            "Horizontal divider with optional label (alias for Separator)",
        )
        .prop(PropSchema::optional("label", "string")),
        render_divider,
    );
}

fn render_stack(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let direction = node
        .prop_str("direction")
        .unwrap_or_else(|| "column".into());
    let is_row = direction == "row";
    let gap = gap_px(node.prop("gap"), 12.0);
    let wrap = node.prop_bool("wrap").unwrap_or(false);

    let mut d = div().flex().w_full().min_w_0().gap(px(gap));
    d = if is_row { d.flex_row() } else { d.flex_col() };
    if wrap {
        d = d.flex_wrap();
    }
    d = apply_align(d, node.prop_str("align").as_deref());
    d = apply_justify(d, node.prop_str("justify").as_deref());
    d = append_value_children(d, node.prop("children"), window, ctx, is_row && !wrap);
    d.into_any_element()
}

fn render_row(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let gap = gap_px(node.prop("gap"), 12.0);
    let wrap = node.prop_bool("wrap").unwrap_or(false);
    let mut d = div().flex().flex_row().w_full().min_w_0().gap(px(gap));
    if wrap {
        d = d.flex_wrap();
    }
    d = apply_align(d, node.prop_str("align").as_deref());
    d = apply_justify(d, node.prop_str("justify").as_deref());
    d = append_value_children(d, node.prop("children"), window, ctx, !wrap);
    d.into_any_element()
}

fn render_tabs(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let Some(items) = node.prop_array("items") else {
        return div().into_any_element();
    };
    let tab_nodes: Vec<&ElementNode> = items
        .iter()
        .filter_map(|v| match v {
            Value::Element(el) => Some(el),
            _ => None,
        })
        .collect();
    if tab_nodes.is_empty() {
        return div().into_any_element();
    }

    let binding_key = node
        .prop_binding("active")
        .map(str::to_string)
        .unwrap_or_else(|| format!("__tabs_{}", node.id.as_deref().unwrap_or("default")));

    let default_val = tab_nodes[0].prop_str("value").unwrap_or_else(|| "0".into());

    let active_val = ctx
        .state_value(&binding_key)
        .and_then(Value::as_opt_string)
        .or_else(|| node.prop_str("active"))
        .filter(|s| !s.is_empty())
        .unwrap_or(default_val);

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .gap(px(4.0))
        .p(px(4.0))
        .bg(t.bg_subtle)
        .rounded(px(t.radius_md))
        .border_1()
        .border_color(t.border);

    let mut active_panel: Option<&ElementNode> = None;

    for (slot, tab) in tab_nodes.iter().enumerate() {
        let val = tab.prop_str("value").unwrap_or_default();
        let trigger = tab.prop_str("trigger").unwrap_or_else(|| val.clone());
        let is_active = val == active_val;
        if is_active {
            active_panel = Some(tab);
        }

        let on_state = ctx.callbacks.on_state_change.clone();
        let state_key = binding_key.clone();
        let next_val = val.clone();

        header = header.child(
            div()
                .id(ctx.element_id("tab", slot))
                .cursor_pointer()
                .px(px(12.0))
                .py(px(6.0))
                .rounded(px(t.radius_sm))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .when(is_active, |s| {
                    s.bg(t.bg_surface)
                        .text_color(t.text_primary)
                        .border_1()
                        .border_color(t.border_strong)
                })
                .when(!is_active, |s| {
                    s.text_color(t.text_secondary)
                        .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                })
                .on_click(move |_ev, _window, _cx| {
                    (on_state)(state_key.clone(), Value::String(next_val.clone()));
                })
                .child(trigger),
        );
    }

    let selected = active_panel.unwrap_or(tab_nodes[0]);
    let mut body = div().flex().flex_col().w_full().min_w_0().gap(px(10.0));
    body = append_value_children(body, selected.prop("content"), window, ctx, false);

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .gap(px(12.0))
        .child(header)
        .child(body)
        .into_any_element()
}

fn render_tab_item_standalone(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut d = div().flex().flex_col().w_full().gap(px(8.0));
    d = append_value_children(d, node.prop("content"), window, ctx, false);
    d.into_any_element()
}

fn render_accordion(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let Some(items) = node.prop_array("items") else {
        return div().into_any_element();
    };
    let acc_key = format!("__acc_{}", node.id.as_deref().unwrap_or("default"));
    let first_val = items
        .iter()
        .find_map(|v| match v {
            Value::Element(el) => el.prop_str("value"),
            _ => None,
        })
        .unwrap_or_default();
    let open_val = ctx
        .state_value(&acc_key)
        .and_then(Value::as_opt_string)
        .unwrap_or(first_val);

    let mut container = div()
        .flex()
        .flex_col()
        .w_full()
        .rounded(px(t.radius_md))
        .border_1()
        .border_color(t.border)
        .bg(t.bg_surface)
        .overflow_hidden();

    for (idx, item) in items.iter().enumerate() {
        if let Value::Element(el) = item {
            let val = el.prop_str("value").unwrap_or_else(|| idx.to_string());
            let trigger = el.prop_str("trigger").unwrap_or_else(|| val.clone());
            let is_open = val == open_val;
            let on_state = ctx.callbacks.on_state_change.clone();
            let key = acc_key.clone();
            let next_val = if is_open { String::new() } else { val.clone() };

            let mut sec = div()
                .flex()
                .flex_col()
                .w_full()
                .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                .child(
                    div()
                        .id(ctx.element_id("acc", idx))
                        .cursor_pointer()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px(px(14.0))
                        .py(px(10.0))
                        .hover(|s| s.bg(t.bg_subtle))
                        .on_click(move |_, _, _| {
                            (on_state)(key.clone(), Value::String(next_val.clone()));
                        })
                        .child(
                            div()
                                .text_size(px(13.0))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(t.text_primary)
                                .child(trigger),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_muted)
                                .child(if is_open { "▾" } else { "▸" }),
                        ),
                );

            if is_open {
                let mut content = div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .gap(px(8.0))
                    .px(px(14.0))
                    .pb(px(12.0));
                let item_ctx = ctx.child_context(idx, el);
                content =
                    append_value_children(content, el.prop("content"), window, &item_ctx, false);
                sec = sec.child(content);
            }
            container = container.child(sec);
        }
    }

    container.into_any_element()
}

fn render_accordion_item_standalone(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut d = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .p(px(12.0))
        .rounded(px(ctx.theme.radius_md))
        .bg(ctx.theme.bg_surface)
        .border_1()
        .border_color(ctx.theme.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(ctx.theme.text_primary)
                .child(node.prop_str("trigger").unwrap_or_default()),
        );
    d = append_value_children(d, node.prop("content"), window, ctx, false);
    d.into_any_element()
}

fn render_steps(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let mut list = div().flex().flex_col().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for (idx, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                let title = el.prop_str("title").unwrap_or_default();
                let details = el.prop_str("details").unwrap_or_default();
                list = list.child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_start()
                        .gap(px(12.0))
                        .child(
                            div()
                                .w(px(24.0))
                                .h(px(24.0))
                                .rounded(px(999.0))
                                .bg(t.accent_soft)
                                .border_1()
                                .border_color(t.accent)
                                .flex()
                                .items_center()
                                .justify_center()
                                .font_family(t.font_mono)
                                .text_size(px(11.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(t.accent)
                                .child((idx + 1).to_string()),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap(px(2.0))
                                .child(
                                    div()
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.text_primary)
                                        .child(title),
                                )
                                .child(
                                    div()
                                        .text_size(px(12.5))
                                        .text_color(t.text_secondary)
                                        .child(details),
                                ),
                        ),
                );
            }
        }
    }
    list.into_any_element()
}

fn render_steps_item_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(node.prop_str("title").unwrap_or_default()),
        )
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(node.prop_str("details").unwrap_or_default()),
        )
        .into_any_element()
}

fn render_carousel(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let mut row = div()
        .id(ctx.element_id("carousel", 0))
        .flex()
        .flex_row()
        .w_full()
        .gap(px(12.0))
        .overflow_x_scroll()
        .pb(px(4.0));

    if let Some(slides) = node.prop_array("children") {
        for (slot, slide) in slides.iter().enumerate() {
            let mut card = div()
                .flex()
                .flex_col()
                .min_w(px(240.0))
                .flex_1()
                .p(px(12.0))
                .gap(px(8.0))
                .rounded(px(t.radius_md))
                .bg(t.bg_surface)
                .border_1()
                .border_color(t.border);
            let slide_node = ElementNode {
                component: "CarouselSlide".into(),
                id: None,
                props: indexmap::IndexMap::new(),
                partial: false,
            };
            let slide_ctx = ctx.child_context(slot, &slide_node);
            card = append_value_children(card, Some(slide), window, &slide_ctx, false);
            row = row.child(card);
        }
    }
    row.into_any_element()
}

fn render_separator(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let orient = node
        .prop_str("orientation")
        .unwrap_or_else(|| "horizontal".into());
    if orient == "vertical" {
        div()
            .w(px(1.0))
            .h(px(20.0))
            .mx(px(4.0))
            .bg(ctx.theme.border)
            .into_any_element()
    } else {
        div()
            .w_full()
            .h(px(1.0))
            .my(px(4.0))
            .bg(ctx.theme.border)
            .into_any_element()
    }
}

fn render_divider(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    if let Some(label) = node.prop_str("label")
        && !label.is_empty()
    {
        return div()
            .flex()
            .flex_row()
            .w_full()
            .items_center()
            .gap(px(10.0))
            .my(px(4.0))
            .child(div().flex_1().h(px(1.0)).bg(t.border))
            .child(
                div()
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_muted)
                    .child(label),
            )
            .child(div().flex_1().h(px(1.0)).bg(t.border))
            .into_any_element();
    }
    div()
        .w_full()
        .h(px(1.0))
        .my(px(4.0))
        .bg(t.border)
        .into_any_element()
}

fn render_modal(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let binding_key = node.prop_binding("open").map(str::to_string);
    let is_open = binding_key
        .as_deref()
        .and_then(|k| ctx.state_value(k).and_then(Value::as_bool))
        .or_else(|| node.prop_bool("open"))
        .unwrap_or(true);

    if !is_open {
        return div().into_any_element();
    }

    let title = node.prop_str("title").unwrap_or_else(|| "Dialog".into());
    let on_state = ctx.callbacks.on_state_change.clone();

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .pb(px(10.0))
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );

    if let Some(key) = binding_key {
        header = header.child(
            div()
                .id(ctx.element_id("modal-close", 0))
                .cursor_pointer()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(t.radius_sm))
                .bg(t.bg_subtle)
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .hover(|s| s.bg(t.bg_hover).text_color(t.text_primary))
                .on_click(move |_, _, _| {
                    (on_state)(key.clone(), Value::Bool(false));
                })
                .child("✕"),
        );
    }

    let mut dialog = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(16.0))
        .gap(px(12.0))
        .rounded(px(t.radius_lg))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_strong)
        .child(header);
    dialog = append_value_children(dialog, node.prop("children"), window, ctx, false);
    dialog.into_any_element()
}
