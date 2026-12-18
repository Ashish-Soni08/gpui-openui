use gpui::{AnyElement, Window, div, prelude::*, px};

use crate::components::{append_single_child, append_value_children, render_pill};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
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
}

fn render_card_grid_block(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(items) = node.prop_array("items") {
        for (slot, item) in items.iter().enumerate() {
            if let Value::Element(el) = item {
                row = row.child(
                    div()
                        .flex_1()
                        .min_w(px(240.0))
                        .child(ctx.render_child_at(el, slot, window)),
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
        .rounded(px(t.radius_lg))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(lhs) = node.prop("lhs") {
        row = append_single_child(row, lhs, window, ctx, false, 0);
    }
    if let Some(rhs) = node.prop("rhs") {
        row = append_single_child(row, rhs, window, ctx, false, 1);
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
        .rounded(px(t.radius_lg))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(top) = node.prop("top") {
        card = append_single_child(card, top, window, ctx, false, 0);
    }
    if let Some(bottom) = node.prop("bottom") {
        card = append_single_child(card, bottom, window, ctx, false, 1);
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
        .rounded(px(t.radius_lg))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border_strong);
    if let Some(title) = node.prop("title") {
        card = append_single_child(card, title, window, ctx, false, 0);
    }
    if let Some(body) = node.prop("body") {
        card = append_single_child(card, body, window, ctx, false, 1);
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
        .rounded(px(t.radius_lg))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border);
    if let Some(header) = node.prop("header") {
        card = append_single_child(card, header, window, ctx, false, 0);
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
        foot = append_single_child(foot, footer, window, ctx, false, 10_000);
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
        .rounded(px(t.radius_lg))
        .bg(t.bg_elevated)
        .border_1()
        .border_color(t.border_strong);

    if let Some(tag) = node.prop("tag") {
        let mut top = div().flex().flex_row().justify_between().items_center();
        match tag {
            Value::Element(el) => top = top.child(ctx.render_child_at(el, 0, window)),
            Value::String(s) => top = top.child(render_pill(s, "accent", ctx)),
            _ => {}
        }
        card = card.child(top);
    }

    if let Some(body) = node.prop("body") {
        card = append_single_child(card, body, window, ctx, false, 1);
    }

    card.into_any_element()
}
