use gpui::{AnyElement, Div, FontWeight, Rgba, Window, div, prelude::*, px};

use crate::registry::RenderContext;
use crate::value::{ElementNode, Value};

pub(crate) fn gap_px(val: Option<&Value>, default_px: f32) -> f32 {
    match val {
        Some(Value::Number(n)) if n.is_finite() && *n >= 0.0 => (*n as f32).min(96.0),
        Some(Value::String(s)) => match s.as_str() {
            "none" | "0" => 0.0,
            "xs" => 4.0,
            "s" | "sm" => 8.0,
            "m" | "md" => 12.0,
            "l" | "lg" => 18.0,
            "xl" | "2xl" => 24.0,
            _ => default_px,
        },
        _ => default_px,
    }
}

pub(crate) fn apply_align(mut d: Div, align: Option<&str>) -> Div {
    match align {
        Some("start") => d = d.items_start(),
        Some("center") => d = d.items_center(),
        Some("end") => d = d.items_end(),
        _ => {}
    }
    d
}

pub(crate) fn apply_justify(mut d: Div, justify: Option<&str>) -> Div {
    match justify {
        Some("start") => d = d.justify_start(),
        Some("center") => d = d.justify_center(),
        Some("end") => d = d.justify_end(),
        Some("between") => d = d.justify_between(),
        _ => {}
    }
    d
}

pub(crate) fn append_value_children(
    mut container: Div,
    value: Option<&Value>,
    window: &mut Window,
    ctx: &RenderContext<'_>,
    flex_children: bool,
) -> Div {
    let Some(val) = value else {
        return container;
    };
    match val {
        Value::Array(items) => {
            for (slot, item) in items.iter().enumerate() {
                container = append_single_child(container, item, window, ctx, flex_children, slot);
            }
        }
        other => {
            container = append_single_child(container, other, window, ctx, flex_children, 0);
        }
    }
    container
}

pub(crate) fn append_single_child(
    container: Div,
    item: &Value,
    window: &mut Window,
    ctx: &RenderContext<'_>,
    flex_children: bool,
    slot: usize,
) -> Div {
    match item {
        Value::Null => container,
        Value::Element(el) => {
            let rendered = ctx.render_child_at(el, slot, window);
            if flex_children && matches!(el.component.as_str(), "Stat" | "Metric" | "Card" | "Col")
            {
                container.child(div().flex_1().min_w_0().child(rendered))
            } else {
                container.child(rendered)
            }
        }
        Value::Array(nested) => {
            let mut c = container;
            for (idx, n) in nested.iter().enumerate() {
                let nested_slot = slot.wrapping_mul(31).wrapping_add(idx + 1);
                c = append_single_child(c, n, window, ctx, flex_children, nested_slot);
            }
            c
        }
        other => container.child(
            div()
                .text_size(px(13.5))
                .text_color(ctx.theme.text_primary)
                .child(other.to_display_string()),
        ),
    }
}

pub(crate) fn semantic_colors(variant: &str, ctx: &RenderContext<'_>) -> (Rgba, Rgba) {
    let t = ctx.theme;
    match variant {
        "success" | "ok" | "healthy" | "up" => (t.success, t.success_soft),
        "warning" | "warn" | "degraded" => (t.warning, t.warning_soft),
        "danger" | "error" | "critical" | "down" => (t.danger, t.danger_soft),
        "info" => (t.info, t.info_soft),
        "accent" | "primary" => (t.accent, t.accent_soft),
        _ => (t.text_secondary, t.bg_subtle),
    }
}

pub(crate) fn render_pill(label: &str, variant: &str, ctx: &RenderContext<'_>) -> Div {
    let (fg, bg) = semantic_colors(variant, ctx);
    div()
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(999.0))
        .bg(bg)
        .text_size(px(11.5))
        .font_weight(FontWeight::MEDIUM)
        .text_color(fg)
        .child(label.to_string())
}

pub(crate) fn icon_glyph(name: &str) -> &'static str {
    match name.to_lowercase().as_str() {
        "check" | "circle-check" | "check-circle" => "✓",
        "alert-triangle" | "triangle-alert" | "warning" => "▲",
        "alert-circle" | "circle-alert" | "x-circle" | "x" => "✕",
        "info" => "ℹ",
        "sparkles" | "star" => "★",
        "arrow-up" | "trending-up" => "↗",
        "arrow-down" | "trending-down" => "↘",
        "arrow-right" | "chevron-right" => "→",
        "mail" | "send" => "✉",
        "phone" | "call" => "☎",
        "calendar" | "clock" => "◷",
        "user" | "users" => "◉",
        "shield" | "lock" => "◆",
        "zap" | "activity" => "⚡",
        "search" => "⌕",
        "plus" => "+",
        "settings" | "sliders" => "⚙",
        "copy" => "⧉",
        "external-link" => "↗",
        "building" | "briefcase" => "▣",
        _ => "•",
    }
}

/// Graceful fallback for unknown or still-streaming component types.
pub fn render_fallback_element(node: &ElementNode, ctx: &RenderContext<'_>) -> AnyElement {
    render_fallback_with_error(node, None, ctx)
}

/// Graceful fallback for unknown components or typed prop-decoding failures.
pub fn render_fallback_with_error(
    node: &ElementNode,
    error: Option<&str>,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let detail = match error {
        Some(msg) => format!("prop decode error: {msg}"),
        None => format!("{} props", node.props.len()),
    };
    div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .px(px(10.0))
        .py(px(7.0))
        .rounded(px(t.radius_sm))
        .bg(t.bg_subtle)
        .border_1()
        .border_color(if error.is_some() { t.danger } else { t.border })
        .child(render_pill(
            &node.component,
            if error.is_some() { "danger" } else { "warning" },
            ctx,
        ))
        .child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_muted)
                .child(detail),
        )
        .into_any_element()
}
