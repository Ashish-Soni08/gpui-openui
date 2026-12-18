use gpui::{AnyElement, FontWeight, Window, div, prelude::*, px};

use crate::charts::{extract_1d_slices, finite_or};
use crate::components::{render_pill, semantic_colors};
use crate::registry::RenderContext;
use crate::value::{ElementNode, Value, format_number};

pub(crate) fn render_single_stacked_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let slices = extract_1d_slices(node);
    if slices.is_empty() {
        return div().into_any_element();
    }
    let total: f64 = slices.iter().map(|(_, v)| *v).sum::<f64>().max(1e-9);

    let mut bar = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(18.0))
        .rounded(px(t.radius_sm))
        .overflow_hidden()
        .bg(t.bg_subtle);

    for (idx, (_label, val)) in slices.iter().enumerate() {
        let frac = (*val / total).clamp(0.0, 1.0) as f32;
        if frac > 0.001 {
            bar = bar.child(
                div()
                    .h_full()
                    .w(gpui::relative(frac))
                    .bg(t.chart_color(idx)),
            );
        }
    }

    let mut legend = div().flex().flex_row().flex_wrap().gap(px(14.0));
    for (idx, (label, val)) in slices.iter().enumerate() {
        let pct = (*val / total) * 100.0;
        legend = legend.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(8.0))
                        .h(px(8.0))
                        .rounded(px(2.0))
                        .bg(t.chart_color(idx)),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(format!("{label} {pct:.0}%")),
                ),
        );
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .child(bar)
        .child(legend)
        .into_any_element()
}

pub(crate) fn render_progress_bar(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let value = finite_or(node.prop_f64("value"), 0.0);
    let max = finite_or(node.prop_f64("max"), 100.0).max(1e-6);
    let pct = ((value / max) * 100.0).clamp(0.0, 100.0);
    let label = node.prop_str("label");
    let variant = node.prop_str("variant").unwrap_or_else(|| "accent".into());
    let (fill_color, _) = semantic_colors(&variant, ctx);

    let header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            div()
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(label.unwrap_or_else(|| "Progress".into())),
        )
        .child(
            div()
                .text_size(px(12.0))
                .font_family(t.font_mono)
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_primary)
                .child(format!("{pct:.0}%")),
        );

    let track = div()
        .w_full()
        .h(px(8.0))
        .rounded(px(999.0))
        .bg(t.bg_subtle)
        .overflow_hidden()
        .child(
            div()
                .h_full()
                .w(gpui::relative((pct / 100.0) as f32))
                .rounded(px(999.0))
                .bg(fill_color),
        );

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .child(header)
        .child(track)
        .into_any_element()
}

pub(crate) fn render_sparkline(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let vals: Vec<f64> = node
        .prop_array("values")
        .map(|a| a.iter().filter_map(Value::as_f64).collect())
        .unwrap_or_default();
    if vals.is_empty() {
        return div().into_any_element();
    }
    let variant = node.prop_str("variant").unwrap_or_else(|| "accent".into());
    let (bar_color, _) = semantic_colors(&variant, ctx);
    let max_val = vals.iter().copied().fold(0.0_f64, f64::max).max(1e-9);

    let mut bars = div().flex().flex_row().items_end().h(px(28.0)).gap(px(3.0));
    for v in vals {
        let h = ((v.max(0.0) / max_val) as f32 * 26.0).clamp(3.0, 26.0);
        bars = bars.child(div().w(px(6.0)).h(px(h)).rounded_t(px(2.0)).bg(bar_color));
    }

    let mut row = div().flex().flex_row().items_center().gap(px(10.0));
    if let Some(label) = node.prop_str("label") {
        row = row.child(
            div()
                .text_size(px(12.0))
                .text_color(t.text_secondary)
                .child(label),
        );
    }
    row.child(bars).into_any_element()
}

pub(crate) fn render_series_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let name = node.prop_str("category").unwrap_or_else(|| "Series".into());
    render_pill(&name, "accent", ctx).into_any_element()
}

pub(crate) fn render_slice_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let cat = node.prop_str("category").unwrap_or_else(|| "Slice".into());
    let val = finite_or(node.prop_f64("value"), 0.0);
    render_pill(&format!("{cat}: {}", format_number(val)), "accent", ctx).into_any_element()
}

pub(crate) fn render_scatter_series_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let name = node
        .prop_str("name")
        .unwrap_or_else(|| "ScatterSeries".into());
    render_pill(&name, "accent", ctx).into_any_element()
}

pub(crate) fn render_point_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let x = finite_or(node.prop_f64("x"), 0.0);
    let y = finite_or(node.prop_f64("y"), 0.0);
    render_pill(
        &format!("({}, {})", format_number(x), format_number(y)),
        "neutral",
        ctx,
    )
    .into_any_element()
}
