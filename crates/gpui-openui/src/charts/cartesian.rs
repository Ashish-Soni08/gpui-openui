use gpui::{AnyElement, FontWeight, Hsla, PathBuilder, Window, canvas, div, point, prelude::*, px};

use crate::charts::geometry::{PlotRect, paint_circle, paint_gridlines, smooth_catmull_rom};
use crate::charts::{extract_2d_series, finite_or, render_legend, render_x_label};
use crate::registry::RenderContext;
use crate::value::{ElementNode, Value, format_number};

pub(crate) fn render_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let (labels, series_list) = extract_2d_series(node);
    if labels.is_empty() || series_list.is_empty() {
        return div().into_any_element();
    }

    let stacked = node.prop_str("variant").as_deref() == Some("stacked");
    let chart_height = finite_or(node.prop_f64("height"), 160.0).clamp(100.0, 320.0) as f32;

    let min_raw = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::min);
    let has_negative = !stacked && min_raw < 0.0;

    let max_val = if stacked {
        (0..labels.len())
            .map(|ci| {
                series_list
                    .iter()
                    .map(|(_, vals)| vals.get(ci).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    } else {
        series_list
            .iter()
            .flat_map(|(_, vals)| vals.iter().map(|v| v.abs()))
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    };

    let mut wrapper = div().flex().flex_col().w_full().min_w_0().gap(px(10.0));
    let names: Vec<String> = series_list.iter().map(|(n, _)| n.clone()).collect();
    let y_label = node.prop_str("yLabel");
    if series_list.len() > 1 || y_label.is_some() {
        wrapper = wrapper.child(render_legend(&names, y_label, ctx));
    }

    let mut plot = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(chart_height))
        .items_end()
        .gap(px(10.0))
        .pt(px(18.0))
        .px(px(6.0))
        .border_b_1()
        .border_color(t.border_strong);

    let bar_max_px = (chart_height - 32.0).max(40.0);
    let max_cats = labels.len().min(128);
    let series_capped = &series_list[..series_list.len().min(16)];

    for cat_idx in 0..max_cats {
        if stacked {
            let mut stack_col = div()
                .flex()
                .flex_col()
                .flex_1()
                .max_w(px(48.0))
                .mx_auto()
                .h_full()
                .items_center()
                .justify_end();
            let total: f64 = series_capped
                .iter()
                .map(|(_, vals)| vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0))
                .sum();
            stack_col = stack_col.child(
                div()
                    .pb(px(3.0))
                    .text_size(px(10.5))
                    .font_family(t.font_mono)
                    .text_color(t.text_muted)
                    .child(format_number(total)),
            );
            for (s_idx, (_name, vals)) in series_capped.iter().enumerate().rev() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
                let h = ((v / max_val) as f32 * bar_max_px).clamp(2.0, bar_max_px);
                stack_col = stack_col.child(
                    div()
                        .w_full()
                        .h(px(h))
                        .when(s_idx == series_capped.len() - 1, |s| {
                            s.rounded_t(px(t.radius_sm.min(4.0)))
                        })
                        .bg(t.chart_color(s_idx)),
                );
            }
            plot = plot.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .justify_center()
                    .child(stack_col),
            );
        } else {
            let mut group = div()
                .flex()
                .flex_row()
                .flex_1()
                .min_w_0()
                .h_full()
                .items_end()
                .justify_center()
                .gap(px(4.0));

            for (s_idx, (_s_name, vals)) in series_capped.iter().enumerate() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0);
                let is_neg = v < 0.0;
                let bar_h = ((v.abs() / max_val) as f32 * bar_max_px).clamp(4.0, bar_max_px);
                let color: Hsla = if has_negative && is_neg {
                    t.danger.into()
                } else {
                    t.chart_color(s_idx)
                };

                let bar_col = div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .max_w(px(40.0))
                    .items_center()
                    .justify_end()
                    .gap(px(3.0))
                    .child(
                        div()
                            .text_size(px(10.5))
                            .font_family(t.font_mono)
                            .text_color(if is_neg { t.danger } else { t.text_muted })
                            .child(format_number(v)),
                    )
                    .child(
                        div()
                            .w_full()
                            .h(px(bar_h))
                            .when(is_neg, |s| s.rounded_b(px(t.radius_sm.min(4.0))))
                            .when(!is_neg, |s| s.rounded_t(px(t.radius_sm.min(4.0))))
                            .bg(color),
                    );
                group = group.child(bar_col);
            }
            plot = plot.child(group);
        }
    }

    wrapper = wrapper.child(plot);

    let mut x_axis = div().flex().flex_row().w_full().px(px(6.0)).gap(px(10.0));
    for label in &labels {
        x_axis = x_axis.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .text_size(px(11.5))
                .text_color(t.text_secondary)
                .child(label.clone()),
        );
    }
    wrapper = wrapper.child(x_axis);
    if let Some(xl) = render_x_label(node.prop_str("xLabel"), ctx) {
        wrapper = wrapper.child(xl);
    }

    wrapper.into_any_element()
}

pub(crate) fn render_line_chart(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_line_or_area(node, window, ctx, false)
}

pub(crate) fn render_area_chart(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_line_or_area(node, window, ctx, true)
}

fn render_line_or_area(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
    fill_area: bool,
) -> AnyElement {
    let t = ctx.theme;
    let (labels, series_list) = extract_2d_series(node);
    if labels.is_empty() || series_list.is_empty() {
        return div().into_any_element();
    }

    let variant = node.prop_str("variant").unwrap_or_else(|| "linear".into());
    let step_mode = variant == "step";
    let natural_mode = variant == "natural";
    let chart_height = finite_or(node.prop_f64("height"), 160.0).clamp(110.0, 320.0) as f32;

    let max_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(f64::NEG_INFINITY, f64::max);
    let min_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::min)
        .min(0.0);
    let max_val = if max_val.is_finite() {
        max_val.max(min_val + 1e-9)
    } else {
        1.0
    };
    let _span_guard = max_val - min_val;

    let colors: Vec<Hsla> = (0..series_list.len()).map(|i| t.chart_color(i)).collect();
    let grid_color: Hsla = t.border.into();
    let series_clone = series_list.clone();
    let label_count = labels.len();

    let plot_canvas = canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let pad_x = 16.0_f32;
            let pad_y = 14.0_f32;
            let w = (f32::from(bounds.size.width) - pad_x * 2.0).max(20.0);
            let h = (f32::from(bounds.size.height) - pad_y * 2.0).max(20.0);
            let ox = f32::from(bounds.origin.x) + pad_x;
            let oy = f32::from(bounds.origin.y) + pad_y;

            paint_gridlines(window, PlotRect { ox, oy, w, h }, 3, false, grid_color);

            let step_x = if label_count > 1 {
                w / (label_count - 1) as f32
            } else {
                0.0
            };

            for (s_idx, (_name, vals)) in series_clone.iter().enumerate() {
                let color = colors[s_idx];
                let pts: Vec<(f32, f32)> = (0..label_count)
                    .map(|i| {
                        let v = vals.get(i).copied().unwrap_or(0.0);
                        let norm =
                            crate::charts::geometry::normalize_unit(v, min_val, max_val) as f32;
                        (ox + i as f32 * step_x, oy + h - norm * h)
                    })
                    .collect();

                let draw_pts = if natural_mode {
                    smooth_catmull_rom(&pts, oy, oy + h)
                } else {
                    pts.clone()
                };

                if draw_pts.len() >= 2 {
                    if fill_area {
                        let mut area = PathBuilder::fill();
                        area.move_to(point(px(draw_pts[0].0), px(oy + h)));
                        for (i, &(x, y)) in draw_pts.iter().enumerate() {
                            if step_mode && i > 0 {
                                area.line_to(point(px(x), px(draw_pts[i - 1].1)));
                            }
                            area.line_to(point(px(x), px(y)));
                        }
                        area.line_to(point(px(draw_pts[draw_pts.len() - 1].0), px(oy + h)));
                        area.close();
                        if let Ok(path) = area.build() {
                            window.paint_path(path, color.opacity(0.20));
                        }
                    }

                    let mut line = PathBuilder::stroke(px(2.2));
                    line.move_to(point(px(draw_pts[0].0), px(draw_pts[0].1)));
                    for i in 1..draw_pts.len() {
                        if step_mode {
                            line.line_to(point(px(draw_pts[i].0), px(draw_pts[i - 1].1)));
                        }
                        line.line_to(point(px(draw_pts[i].0), px(draw_pts[i].1)));
                    }
                    if let Ok(path) = line.build() {
                        window.paint_path(path, color);
                    }
                }

                for &(x, y) in &pts {
                    paint_circle(window, x, y, 3.6, color);
                }
            }
        },
    )
    .w_full()
    .h(px(chart_height));

    let names: Vec<String> = series_list.iter().map(|(n, _)| n.clone()).collect();
    let mut wrapper = div().flex().flex_col().w_full().min_w_0().gap(px(8.0));
    wrapper = wrapper.child(render_legend(&names, node.prop_str("yLabel"), ctx));
    wrapper = wrapper.child(
        div()
            .flex()
            .flex_row()
            .w_full()
            .gap(px(8.0))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .justify_between()
                    .py(px(8.0))
                    .font_family(t.font_mono)
                    .text_size(px(10.0))
                    .text_color(t.text_muted)
                    .child(format_number(max_val))
                    .child(format_number((max_val + min_val) / 2.0))
                    .child(format_number(min_val)),
            )
            .child(div().flex_1().min_w_0().child(plot_canvas)),
    );

    let mut x_axis = div()
        .flex()
        .flex_row()
        .w_full()
        .pl(px(34.0))
        .justify_between();
    for label in &labels {
        x_axis = x_axis.child(
            div()
                .text_size(px(11.0))
                .text_color(t.text_secondary)
                .child(label.clone()),
        );
    }
    wrapper = wrapper.child(x_axis);
    if let Some(xl) = render_x_label(node.prop_str("xLabel"), ctx) {
        wrapper = wrapper.child(xl);
    }
    wrapper.into_any_element()
}

pub(crate) fn render_horizontal_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let (labels, series_list) = extract_2d_series(node);
    if labels.is_empty() || series_list.is_empty() {
        return div().into_any_element();
    }

    let stacked = node.prop_str("variant").as_deref() == Some("stacked");
    let max_val = if stacked {
        (0..labels.len())
            .map(|ci| {
                series_list
                    .iter()
                    .map(|(_, vals)| vals.get(ci).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    } else {
        series_list
            .iter()
            .flat_map(|(_, vals)| vals.iter().map(|v| v.abs()))
            .fold(0.0_f64, f64::max)
            .max(1e-9)
    };

    let names: Vec<String> = series_list.iter().map(|(n, _)| n.clone()).collect();
    let mut wrapper = div().flex().flex_col().w_full().gap(px(10.0));
    if series_list.len() > 1 || node.prop_str("yLabel").is_some() {
        wrapper = wrapper.child(render_legend(&names, node.prop_str("yLabel"), ctx));
    }

    let series_capped = &series_list[..series_list.len().min(16)];
    for (cat_idx, label) in labels.iter().take(128).enumerate() {
        let mut bars = div().flex().flex_col().flex_1().min_w_0().gap(px(4.0));
        if stacked {
            let total: f64 = series_capped
                .iter()
                .map(|(_, vals)| vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0))
                .sum();
            let mut track = div()
                .flex()
                .flex_row()
                .flex_1()
                .h(px(12.0))
                .rounded(px(t.radius_sm))
                .bg(t.bg_subtle)
                .overflow_hidden();
            for (s_idx, (_s_name, vals)) in series_capped.iter().enumerate() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
                let frac = (v / max_val).clamp(0.0, 1.0) as f32;
                if frac > 0.001 {
                    track = track.child(
                        div()
                            .h_full()
                            .w(gpui::relative(frac))
                            .bg(t.chart_color(s_idx)),
                    );
                }
            }
            bars = bars.child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .items_center()
                    .gap(px(8.0))
                    .child(track)
                    .child(
                        div()
                            .w(px(46.0))
                            .flex()
                            .justify_end()
                            .font_family(t.font_mono)
                            .text_size(px(11.0))
                            .text_color(t.text_secondary)
                            .child(format_number(total)),
                    ),
            );
        } else {
            for (s_idx, (_s_name, vals)) in series_capped.iter().enumerate() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0);
                let is_neg = v < 0.0;
                let frac = (v.abs() / max_val).clamp(0.02, 1.0) as f32;
                let fill: Hsla = if is_neg {
                    t.danger.into()
                } else {
                    t.chart_color(s_idx)
                };
                bars = bars.child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_center()
                        .gap(px(8.0))
                        .child(
                            div()
                                .flex_1()
                                .h(px(10.0))
                                .rounded(px(t.radius_sm))
                                .bg(t.bg_subtle)
                                .overflow_hidden()
                                .child(
                                    div()
                                        .h_full()
                                        .w(gpui::relative(frac))
                                        .rounded(px(t.radius_sm))
                                        .bg(fill),
                                ),
                        )
                        .child(
                            div()
                                .w(px(46.0))
                                .flex()
                                .justify_end()
                                .font_family(t.font_mono)
                                .text_size(px(11.0))
                                .text_color(if is_neg { t.danger } else { t.text_secondary })
                                .child(format_number(v)),
                        ),
                );
            }
        }

        wrapper = wrapper.child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .gap(px(12.0))
                .child(
                    div()
                        .w(px(110.0))
                        .text_size(px(12.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child(label.clone()),
                )
                .child(bars),
        );
    }

    if let Some(xl) = render_x_label(node.prop_str("xLabel"), ctx) {
        wrapper = wrapper.child(xl);
    }

    wrapper.into_any_element()
}

pub(crate) fn render_scatter_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    type ScatterDataset = (String, Vec<(f64, f64, f64)>);
    let mut datasets: Vec<ScatterDataset> = Vec::new();
    if let Some(arr) = node.prop_array("datasets") {
        for item in arr {
            if let Value::Element(el) = item {
                let name = el.prop_str("name").unwrap_or_else(|| "Dataset".into());
                let pts: Vec<(f64, f64, f64)> = el
                    .prop_array("points")
                    .map(|p_arr| {
                        p_arr
                            .iter()
                            .filter_map(|p| match p {
                                Value::Element(pe) => Some((
                                    finite_or(pe.prop_f64("x"), 0.0),
                                    finite_or(pe.prop_f64("y"), 0.0),
                                    finite_or(pe.prop_f64("z"), 5.0),
                                )),
                                Value::Object(map) => Some((
                                    finite_or(map.get("x").and_then(Value::as_f64), 0.0),
                                    finite_or(map.get("y").and_then(Value::as_f64), 0.0),
                                    finite_or(map.get("z").and_then(Value::as_f64), 5.0),
                                )),
                                _ => None,
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                datasets.push((name, pts));
            }
        }
    }

    if datasets.is_empty() {
        return div().into_any_element();
    }

    let mut min_x = f64::INFINITY;
    let mut max_x = f64::NEG_INFINITY;
    let mut min_y = f64::INFINITY;
    let mut max_y = f64::NEG_INFINITY;
    for (_, pts) in &datasets {
        for &(x, y, _) in pts {
            if x.is_finite() && y.is_finite() {
                min_x = min_x.min(x);
                max_x = max_x.max(x);
                min_y = min_y.min(y);
                max_y = max_y.max(y);
            }
        }
    }
    if !min_x.is_finite() || !max_x.is_finite() || !min_y.is_finite() || !max_y.is_finite() {
        min_x = 0.0;
        max_x = 100.0;
        min_y = 0.0;
        max_y = 100.0;
    }
    let _ = (max_x - min_x, max_y - min_y);

    let colors: Vec<Hsla> = (0..datasets.len()).map(|i| t.chart_color(i)).collect();
    let grid_color: Hsla = t.border.into();
    let ds_clone = datasets.clone();

    let scatter_canvas = canvas(
        |bounds, _, _| bounds,
        move |bounds, _, window, _| {
            let pad = 16.0_f32;
            let ox = f32::from(bounds.origin.x) + pad;
            let oy = f32::from(bounds.origin.y) + pad;
            let w = (f32::from(bounds.size.width) - pad * 2.0).max(20.0);
            let h = (f32::from(bounds.size.height) - pad * 2.0).max(20.0);

            paint_gridlines(window, PlotRect { ox, oy, w, h }, 3, true, grid_color);

            for (idx, (_, pts)) in ds_clone.iter().enumerate() {
                let color = colors[idx];
                for &(x, y, z) in pts {
                    let nx = crate::charts::geometry::normalize_unit(x, min_x, max_x) as f32;
                    let ny = crate::charts::geometry::normalize_unit(y, min_y, max_y) as f32;
                    let px_x = ox + nx * w;
                    let px_y = oy + h - ny * h;
                    let r = if z.is_finite() {
                        (z as f32).clamp(3.5, 11.0)
                    } else {
                        5.0
                    };
                    paint_circle(window, px_x, px_y, r, color.opacity(0.8));
                }
            }
        },
    )
    .w_full()
    .h(px(165.0));

    let names: Vec<String> = datasets.iter().map(|(n, _)| n.clone()).collect();
    let mut wrapper = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .child(render_legend(&names, node.prop_str("yLabel"), ctx))
        .child(scatter_canvas);

    if let Some(xl) = render_x_label(node.prop_str("xLabel"), ctx) {
        wrapper = wrapper.child(xl);
    }

    wrapper.into_any_element()
}
