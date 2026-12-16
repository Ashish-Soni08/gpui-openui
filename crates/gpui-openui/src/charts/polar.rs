use std::f32::consts::{FRAC_PI_2, PI, TAU};

use gpui::{AnyElement, Hsla, PathBuilder, Window, canvas, div, point, prelude::*, px};

use crate::charts::geometry::{ArcWedge, paint_arc_wedge, paint_circle};
use crate::charts::{extract_1d_slices, extract_2d_series, render_legend, render_value_legend};
use crate::components::render_pill;
use crate::registry::RenderContext;
use crate::value::ElementNode;

pub(crate) fn render_radar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let (labels, series_list) = extract_2d_series(node);
    if labels.len() < 3 || series_list.is_empty() {
        return div().into_any_element();
    }

    let max_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let axes = labels.len();
    let colors: Vec<Hsla> = (0..series_list.len()).map(|i| t.chart_color(i)).collect();
    let grid_color: Hsla = t.border_strong.into();
    let series_clone = series_list.clone();

    let radar_canvas = canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let radius =
                (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.42).max(24.0);

            for ring in 1..=4 {
                let r = radius * (ring as f32 / 4.0);
                let mut b = PathBuilder::stroke(px(1.0));
                for i in 0..=axes {
                    let a = -FRAC_PI_2 + (i % axes) as f32 * (TAU / axes as f32);
                    let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
                    if i == 0 {
                        b.move_to(pt);
                    } else {
                        b.line_to(pt);
                    }
                }
                if let Ok(path) = b.build() {
                    window.paint_path(path, grid_color.opacity(0.65));
                }
            }

            for i in 0..axes {
                let a = -FRAC_PI_2 + i as f32 * (TAU / axes as f32);
                let mut s = PathBuilder::stroke(px(1.0));
                s.move_to(point(px(cx), px(cy)));
                s.line_to(point(px(cx + radius * a.cos()), px(cy + radius * a.sin())));
                if let Ok(path) = s.build() {
                    window.paint_path(path, grid_color.opacity(0.55));
                }
            }

            for (s_idx, (_name, vals)) in series_clone.iter().enumerate() {
                let color = colors[s_idx];
                let mut fill_b = PathBuilder::fill();
                let mut stroke_b = PathBuilder::stroke(px(2.0));
                let mut pts = Vec::with_capacity(axes);
                for i in 0..axes {
                    let v = vals.get(i).copied().unwrap_or(0.0).max(0.0);
                    let r = radius * (v / max_val).clamp(0.0, 1.0) as f32;
                    let a = -FRAC_PI_2 + i as f32 * (TAU / axes as f32);
                    let x = cx + r * a.cos();
                    let y = cy + r * a.sin();
                    pts.push((x, y));
                    if i == 0 {
                        fill_b.move_to(point(px(x), px(y)));
                        stroke_b.move_to(point(px(x), px(y)));
                    } else {
                        fill_b.line_to(point(px(x), px(y)));
                        stroke_b.line_to(point(px(x), px(y)));
                    }
                }
                fill_b.close();
                if let Some(&(x0, y0)) = pts.first() {
                    stroke_b.line_to(point(px(x0), px(y0)));
                }
                if let Ok(p) = fill_b.build() {
                    window.paint_path(p, color.opacity(0.22));
                }
                if let Ok(p) = stroke_b.build() {
                    window.paint_path(p, color);
                }
                for (x, y) in pts {
                    paint_circle(window, x, y, 3.0, color);
                }
            }
        },
    )
    .w_full()
    .h(px(170.0));

    let names: Vec<String> = series_list.iter().map(|(n, _)| n.clone()).collect();
    let mut axes_row = div()
        .flex()
        .flex_row()
        .flex_wrap()
        .justify_center()
        .gap(px(10.0));
    for l in &labels {
        axes_row = axes_row.child(render_pill(l, "neutral", ctx));
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .child(render_legend(&names, None, ctx))
        .child(radar_canvas)
        .child(axes_row)
        .into_any_element()
}

pub(crate) fn render_pie_chart(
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
    let is_donut = node.prop_str("variant").as_deref() != Some("pie");
    let semi = node.prop_str("appearance").as_deref() == Some("semiCircular");
    let colors: Vec<Hsla> = (0..slices.len()).map(|i| t.chart_color(i)).collect();
    let slices_clone = slices.clone();

    let pie_canvas = canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let w = f32::from(bounds.size.width);
            let h = f32::from(bounds.size.height);
            let cx = f32::from(bounds.origin.x) + w * 0.5;
            let cy = if semi {
                f32::from(bounds.origin.y) + h * 0.85
            } else {
                f32::from(bounds.origin.y) + h * 0.5
            };
            let outer_r = (w.min(if semi { h * 1.6 } else { h }) * 0.44).max(24.0);
            let inner_r = if is_donut { outer_r * 0.56 } else { 0.0 };

            let mut cursor = if semi { PI } else { -FRAC_PI_2 };
            let full_span = if semi { PI } else { TAU };

            for (idx, (_label, val)) in slices_clone.iter().enumerate() {
                let frac = (*val / total).clamp(0.0, 1.0) as f32;
                let sweep = frac * full_span;
                if sweep > 0.005 {
                    paint_arc_wedge(
                        window,
                        ArcWedge {
                            cx,
                            cy,
                            outer_r,
                            inner_r,
                            start_angle: cursor,
                            end_angle: cursor + (sweep - 0.015).max(0.005),
                            color: colors[idx],
                        },
                    );
                }
                cursor += sweep;
            }
        },
    )
    .w(px(156.0))
    .h(px(148.0));

    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(18.0))
        .child(pie_canvas)
        .child(render_value_legend(&slices, Some(total), false, ctx))
        .into_any_element()
}

pub(crate) fn render_radial_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let slices = extract_1d_slices(node);
    if slices.is_empty() {
        return div().into_any_element();
    }

    let max_val = slices
        .iter()
        .map(|(_, v)| *v)
        .fold(0.0_f64, f64::max)
        .max(1e-9);
    let colors: Vec<Hsla> = (0..slices.len()).map(|i| t.chart_color(i)).collect();
    let track_color: Hsla = t.bg_subtle.into();
    let slices_clone = slices.clone();

    let radial_canvas = canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let cx = f32::from(bounds.origin.x) + f32::from(bounds.size.width) * 0.5;
            let cy = f32::from(bounds.origin.y) + f32::from(bounds.size.height) * 0.5;
            let max_r =
                (f32::from(bounds.size.width).min(f32::from(bounds.size.height)) * 0.45).max(28.0);
            let ring_count = slices_clone.len().min(5);
            let usable_span = (max_r - 8.0).max(8.0);
            let step = usable_span / (ring_count.max(1) as f32);
            let thickness = (step * 0.72).clamp(3.0, 13.0);

            for (idx, (_label, val)) in slices_clone.iter().take(ring_count).enumerate() {
                let outer = max_r - (idx as f32) * step;
                let inner = (outer - thickness).max(4.0);
                if outer <= inner + 1.0 {
                    break;
                }
                paint_arc_wedge(
                    window,
                    ArcWedge {
                        cx,
                        cy,
                        outer_r: outer,
                        inner_r: inner,
                        start_angle: -FRAC_PI_2,
                        end_angle: -FRAC_PI_2 + TAU - 0.01,
                        color: track_color,
                    },
                );
                let frac = (*val / max_val).clamp(0.04, 1.0) as f32;
                paint_arc_wedge(
                    window,
                    ArcWedge {
                        cx,
                        cy,
                        outer_r: outer,
                        inner_r: inner,
                        start_angle: -FRAC_PI_2,
                        end_angle: -FRAC_PI_2 + frac * TAU * 0.88,
                        color: colors[idx],
                    },
                );
            }
        },
    )
    .w(px(156.0))
    .h(px(148.0));

    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(16.0))
        .child(radial_canvas)
        .child(render_value_legend(&slices, None, true, ctx))
        .into_any_element()
}
