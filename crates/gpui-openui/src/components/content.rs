use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::components::primitives::{append_value_children, gap_px, render_pill, semantic_colors};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value};

pub fn register(reg: &mut ComponentRegistry) {
    reg.register_component(
        ComponentSchema::new(
            "Card",
            "Content",
            "Elevated surface card with subtle border and padding",
        )
        .prop(PropSchema::required("children", "Element[]"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"card\" | \"sunk\" | \"clear\" | \"default\" | \"subtle\" | \"elevated\"",
            )
            .with_default(Value::String("card".into())),
        )
        .prop(
            PropSchema::optional("direction", "\"column\" | \"row\"")
                .with_default(Value::String("column".into())),
        )
        .prop(
            PropSchema::optional("gap", "\"xs\" | \"s\" | \"m\" | \"l\" | number")
                .with_default(Value::String("m".into())),
        ),
        render_card,
    );

    reg.register_component(
        ComponentSchema::new(
            "CardHeader",
            "Content",
            "Header row for a card with title, optional subtitle, and trailing badge",
        )
        .prop(PropSchema::optional("title", "string"))
        .prop(PropSchema::optional("subtitle", "string"))
        .prop(PropSchema::optional("badge", "string | Element")),
        render_card_header,
    );

    reg.register_component(
        ComponentSchema::new("TextContent", "Content", "OpenUI standard text block with size token")
            .prop(PropSchema::required("text", "string"))
            .prop(
                PropSchema::optional(
                    "size",
                    "\"small\" | \"default\" | \"large\" | \"small-heavy\" | \"large-heavy\" | \"heavy\" | \"muted\"",
                )
                .with_default(Value::String("default".into())),
            ),
        render_text_content,
    );

    reg.register_component(
        ComponentSchema::new(
            "MarkDownRenderer",
            "Content",
            "Formatted markdown text renderer supporting headings, lists, and code lines",
        )
        .prop(PropSchema::required("textMarkdown", "string"))
        .prop(PropSchema::optional(
            "variant",
            "\"clear\" | \"card\" | \"sunk\"",
        )),
        render_markdown,
    );

    reg.register_component(
        ComponentSchema::new(
            "Callout",
            "Content",
            "Semantic status callout banner with optional reactive `$visible`",
        )
        .prop(PropSchema::required(
            "variant",
            "\"info\" | \"warning\" | \"error\" | \"success\" | \"neutral\" | \"danger\"",
        ))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string"))
        .prop(PropSchema::optional("visible", "boolean").reactive()),
        render_callout,
    );

    reg.register_component(
        ComponentSchema::new(
            "TextCallout",
            "Content",
            "Compact inline semantic text callout",
        )
        .prop(
            PropSchema::optional(
                "variant",
                "\"neutral\" | \"info\" | \"warning\" | \"success\" | \"danger\"",
            )
            .with_default(Value::String("info".into())),
        )
        .prop(PropSchema::optional("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_callout,
    );

    reg.register_component(
        ComponentSchema::new(
            "Image",
            "Content",
            "Framed media card with alt text and optional source URL",
        )
        .prop(PropSchema::required("alt", "string"))
        .prop(PropSchema::optional("src", "string")),
        render_image,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageBlock",
            "Content",
            "Full-width image block with caption",
        )
        .prop(PropSchema::required("src", "string"))
        .prop(PropSchema::optional("alt", "string")),
        render_image_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "ImageGallery",
            "Content",
            "Responsive multi-image gallery grid",
        )
        .prop(PropSchema::required(
            "images",
            "{src: string, alt?: string, details?: string}[]",
        )),
        render_image_gallery,
    );

    reg.register_component(
        ComponentSchema::new(
            "CodeBlock",
            "Content",
            "Monospace code snippet block (supports `(code, lang?, title?)` and `(lang, code)`)",
        )
        .prop(PropSchema::required("first", "string"))
        .prop(PropSchema::optional("second", "string"))
        .prop(PropSchema::optional("title", "string")),
        render_code_block,
    );

    reg.register_component(
        ComponentSchema::new(
            "InlineHeader",
            "Content",
            "Compact section heading with optional one-line description",
        )
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_inline_header,
    );

    // Ergonomic aliases
    reg.register_component(
        ComponentSchema::new(
            "Title",
            "Content",
            "Heading text element (`h1`, `h2`, `h3`)",
        )
        .prop(PropSchema::required("text", "string"))
        .prop(
            PropSchema::optional("level", "\"h1\" | \"h2\" | \"h3\" | number")
                .with_default(Value::String("h2".into())),
        )
        .prop(PropSchema::optional("subtitle", "string")),
        render_title,
    );

    reg.register_component(
        ComponentSchema::new(
            "Alert",
            "Content",
            "Semantic alert banner (alias for Callout)",
        )
        .prop(PropSchema::required(
            "variant",
            "\"info\" | \"success\" | \"warning\" | \"danger\"",
        ))
        .prop(PropSchema::required("title", "string"))
        .prop(PropSchema::optional("description", "string")),
        render_callout,
    );
}

fn render_card(node: &ElementNode, window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let variant = node.prop_str("variant").unwrap_or_else(|| "card".into());
    let direction = node
        .prop_str("direction")
        .unwrap_or_else(|| "column".into());
    let is_row = direction == "row";
    let gap = gap_px(node.prop("gap"), 12.0);

    let bg = match variant.as_str() {
        "subtle" | "sunk" => t.bg_subtle,
        "elevated" => t.bg_elevated,
        "clear" => t.bg_canvas,
        _ => t.bg_surface,
    };

    let mut d = div()
        .flex()
        .w_full()
        .min_w_0()
        .p(px(14.0))
        .gap(px(gap))
        .bg(bg)
        .border_1()
        .border_color(t.border)
        .rounded(px(t.radius_lg));

    d = if is_row { d.flex_row() } else { d.flex_col() };
    d = append_value_children(d, node.prop("children"), window, ctx, is_row);
    d.into_any_element()
}

fn render_card_header(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let subtitle = node.prop_str("subtitle");

    let mut left = div()
        .flex()
        .flex_col()
        .gap(px(2.0))
        .min_w_0()
        .flex_1()
        .child(
            div()
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );
    if let Some(sub) = subtitle
        && !sub.is_empty()
    {
        left = left.child(
            div()
                .text_size(px(12.5))
                .text_color(t.text_secondary)
                .child(sub),
        );
    }

    let mut row = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .child(left);

    if let Some(badge) = node.prop("badge") {
        match badge {
            Value::Element(el) => row = row.child(ctx.render_child_at(el, 0, window)),
            Value::String(s) if !s.is_empty() => row = row.child(render_pill(s, "neutral", ctx)),
            _ => {}
        }
    }
    row.into_any_element()
}

fn render_title(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let level = node.prop_str("level").unwrap_or_else(|| "h2".into());
    let size = match level.as_str() {
        "h1" | "1" => 22.0,
        "h3" | "3" => 15.0,
        _ => 18.0,
    };

    let mut d = div().flex().flex_col().gap(px(3.0)).child(
        div()
            .text_size(px(size))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(t.text_primary)
            .child(text),
    );
    if let Some(sub) = node.prop_str("subtitle")
        && !sub.is_empty()
    {
        d = d.child(
            div()
                .text_size(px(13.0))
                .text_color(t.text_secondary)
                .child(sub),
        );
    }
    d.into_any_element()
}

fn render_text_content(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let text = node.prop_str("text").unwrap_or_default();
    let variant = node
        .prop_str("size")
        .or_else(|| node.prop_str("variant"))
        .unwrap_or_else(|| "default".into());

    let (size, weight, color) = match variant.as_str() {
        "large-heavy" => (18.0, FontWeight::SEMIBOLD, t.text_primary),
        "large" => (16.0, FontWeight::MEDIUM, t.text_primary),
        "small-heavy" => (12.0, FontWeight::SEMIBOLD, t.text_primary),
        "heavy" => (14.0, FontWeight::SEMIBOLD, t.text_primary),
        "small" => (12.0, FontWeight::NORMAL, t.text_secondary),
        "muted" => (13.0, FontWeight::NORMAL, t.text_muted),
        _ => (13.5, FontWeight::NORMAL, t.text_primary),
    };

    div()
        .text_size(px(size))
        .font_weight(weight)
        .text_color(color)
        .line_height(px(size * 1.45))
        .child(text)
        .into_any_element()
}

fn render_markdown(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let md = node.prop_str("textMarkdown").unwrap_or_default();
    let variant = node.prop_str("variant").unwrap_or_else(|| "clear".into());

    let mut col = div().flex().flex_col().w_full().gap(px(5.0));
    if variant == "card" || variant == "sunk" {
        col = col
            .p(px(12.0))
            .rounded(px(t.radius_md))
            .bg(if variant == "sunk" {
                t.bg_subtle
            } else {
                t.bg_surface
            })
            .border_1()
            .border_color(t.border);
    }

    for line in md.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("### ") {
            col = col.child(
                div()
                    .text_size(px(14.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(h) = trimmed.strip_prefix("## ") {
            col = col.child(
                div()
                    .text_size(px(16.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(h) = trimmed.strip_prefix("# ") {
            col = col.child(
                div()
                    .text_size(px(18.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(h.to_string()),
            );
        } else if let Some(item) = trimmed
            .strip_prefix("- ")
            .or_else(|| trimmed.strip_prefix("* "))
        {
            col = col.child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .pl(px(4.0))
                    .child(div().text_size(px(13.0)).text_color(t.accent).child("•"))
                    .child(
                        div()
                            .flex_1()
                            .text_size(px(13.0))
                            .text_color(t.text_primary)
                            .child(item.replace("**", "")),
                    ),
            );
        } else {
            col = col.child(
                div()
                    .text_size(px(13.0))
                    .line_height(px(19.0))
                    .text_color(t.text_primary)
                    .child(trimmed.replace("**", "")),
            );
        }
    }
    col.into_any_element()
}

fn render_callout(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    if let Some(vis_key) = node.prop_binding("visible")
        && ctx.state_value(vis_key).and_then(Value::as_bool) == Some(false)
    {
        return div().into_any_element();
    }
    if node.prop_bool("visible") == Some(false) {
        return div().into_any_element();
    }

    let variant = node.prop_str("variant").unwrap_or_else(|| "info".into());
    let title = node.prop_str("title").unwrap_or_default();
    let desc = node.prop_str("description");
    let (accent, soft_bg) = semantic_colors(&variant, ctx);

    let mut body = div().flex().flex_col().gap(px(3.0)).min_w_0().flex_1();
    if !title.is_empty() {
        body = body.child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        );
    }
    if let Some(d) = desc
        && !d.is_empty()
    {
        body = body.child(
            div()
                .text_size(px(12.5))
                .text_color(t.text_secondary)
                .line_height(px(18.0))
                .child(d),
        );
    }

    div()
        .flex()
        .flex_row()
        .w_full()
        .min_w_0()
        .gap(px(10.0))
        .p(px(12.0))
        .rounded(px(t.radius_md))
        .bg(soft_bg)
        .border_1()
        .border_color(accent)
        .child(div().w(px(3.0)).rounded(px(2.0)).bg(accent))
        .child(body)
        .into_any_element()
}

fn render_image(node: &ElementNode, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let alt = node.prop_str("alt").unwrap_or_else(|| "Image".into());
    let src = node.prop_str("src").unwrap_or_default();
    div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(14.0))
        .gap(px(4.0))
        .rounded(px(t.radius_md))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(format!("◫ {alt}")),
        )
        .when(!src.is_empty(), |d| {
            d.child(
                div()
                    .font_family(t.font_mono)
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(src),
            )
        })
        .into_any_element()
}

fn render_image_block(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let src = node.prop_str("src").unwrap_or_default();
    let alt = node
        .prop_str("alt")
        .unwrap_or_else(|| "Media preview".into());
    div()
        .flex()
        .flex_col()
        .w_full()
        .h(px(110.0))
        .items_center()
        .justify_center()
        .gap(px(4.0))
        .rounded(px(t.radius_md))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(format!("◫ {alt}")),
        )
        .when(!src.is_empty(), |d| {
            d.child(
                div()
                    .font_family(t.font_mono)
                    .text_size(px(10.5))
                    .text_color(t.text_muted)
                    .child(src),
            )
        })
        .into_any_element()
}

fn render_image_gallery(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut row = div().flex().flex_row().flex_wrap().w_full().gap(px(10.0));
    if let Some(images) = node.prop_array("images") {
        for item in images {
            let (alt, details) = match item {
                Value::Object(map) => (
                    map.get("alt")
                        .and_then(Value::as_opt_string)
                        .or_else(|| map.get("src").and_then(Value::as_opt_string))
                        .unwrap_or_else(|| "Image".into()),
                    map.get("details").and_then(Value::as_opt_string),
                ),
                other => (other.to_display_string(), None),
            };
            row = row.child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w(px(150.0))
                    .p(px(12.0))
                    .gap(px(4.0))
                    .rounded(px(t.radius_md))
                    .bg(t.bg_subtle)
                    .border_1()
                    .border_color(t.border)
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .child(format!("◫ {alt}")),
                    )
                    .when_some(details, |d, det| {
                        d.child(
                            div()
                                .text_size(px(11.0))
                                .text_color(t.text_muted)
                                .child(det),
                        )
                    }),
            );
        }
    }
    row.into_any_element()
}

fn render_code_block(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let first = node.prop_str("first").unwrap_or_default();
    let second = node.prop_str("second").unwrap_or_default();
    let title = node.prop_str("title");

    // Supports both OpenUI standard `CodeBlock(language, codeString)` AND V1 `CodeBlock(code, language, title)`.
    let is_lang_first = matches!(
        first.to_lowercase().as_str(),
        "rust"
            | "rs"
            | "bash"
            | "sh"
            | "json"
            | "ts"
            | "tsx"
            | "js"
            | "sql"
            | "python"
            | "py"
            | "yaml"
            | "toml"
            | "openui"
            | "text"
    ) && !second.is_empty();

    let (lang, code) = if is_lang_first {
        (first, second)
    } else if second.is_empty() {
        ("text".into(), first)
    } else {
        (second, first)
    };

    let header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .px(px(12.0))
        .py(px(7.0))
        .bg(t.bg_subtle)
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(title.unwrap_or_else(|| lang.clone())),
        )
        .child(
            div()
                .text_size(px(11.0))
                .font_family(t.font_mono)
                .text_color(t.text_muted)
                .child(lang),
        );

    let mut lines_box = div()
        .flex()
        .flex_col()
        .w_full()
        .p(px(12.0))
        .gap(px(3.0))
        .bg(t.bg_code)
        .font_family(t.font_mono)
        .text_size(px(12.0))
        .text_color(t.text_primary);

    for line in code.lines() {
        lines_box = lines_box.child(div().child(if line.is_empty() {
            " ".to_string()
        } else {
            line.to_string()
        }));
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .min_w_0()
        .rounded(px(t.radius_md))
        .border_1()
        .border_color(t.border)
        .overflow_hidden()
        .child(header)
        .child(lines_box)
        .into_any_element()
}

fn render_inline_header(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let title = node.prop_str("title").unwrap_or_default();
    let desc = node.prop_str("description");
    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(2.0))
        .child(
            div()
                .text_size(px(14.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(title),
        )
        .when_some(desc.filter(|s| !s.is_empty()), |d, s| {
            d.child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.text_secondary)
                    .child(s),
            )
        })
        .into_any_element()
}
