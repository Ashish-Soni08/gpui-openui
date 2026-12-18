use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::{icon_glyph, semantic_colors};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::ElementNode;

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new("Text", "Cards", "Plain text line with optional subtext or variant")
            .prop(PropSchema::required("text", "string"))
            .prop(PropSchema::optional(
                "variant",
                "\"body\" | \"muted\" | \"small\" | \"mono\" | \"number\" | \"large-heavy\" | \"heavy\"",
            ))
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
        .when(mono, |s| s.font_family(t.font_mono))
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
            .when(is_num, |s| s.font_family(t.font_mono))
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
                .rounded(px(t.radius_sm))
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
                .rounded(px(t.radius_md))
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
                .rounded(px(t.radius_md))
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
                        .font_family(t.font_mono)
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
                            .font_family(t.font_mono)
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
                        .font_family(t.font_mono)
                        .text_size(px(20.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(12.5))
                        .line_through()
                        .text_color(t.text_muted)
                        .child(prev),
                ),
        )
        .into_any_element()
}
