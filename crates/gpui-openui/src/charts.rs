use std::f32::consts::{FRAC_PI_2, PI, TAU};

use gpui::{AnyElement, FontWeight, Hsla, PathBuilder, Window, canvas, div, point, prelude::*, px};

use crate::components::{render_pill, semantic_colors};
use crate::registry::{ComponentRegistry, ComponentSchema, PropSchema, RenderContext};
use crate::value::{ElementNode, Value, format_number};

/// Register all 13 standard OpenUI chart components + `ProgressBar` & `Sparkline`.
pub fn register_chart_components(reg: &mut ComponentRegistry) {
    // ── Charts (2D) (6) ─────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "BarChart",
            "Charts (2D)",
            "Vertical grouped or stacked bar chart with GPU bars, axis labels, and legend",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[] | number[]"))
        .prop(
            PropSchema::optional("variant", "\"grouped\" | \"stacked\"")
                .with_default(Value::String("grouped".into())),
        )
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string"))
        .prop(PropSchema::optional("height", "number").with_default(Value::Number(170.0)))
        .prop(PropSchema::optional("stackGroups", "string[]")),
        render_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "LineChart",
            "Charts (2D)",
            "Native GPU canvas vector polyline chart supporting linear, natural, and step modes",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[] | number[]"))
        .prop(
            PropSchema::optional("variant", "\"linear\" | \"natural\" | \"step\"")
                .with_default(Value::String("linear".into())),
        )
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string"))
        .prop(PropSchema::optional("height", "number").with_default(Value::Number(170.0))),
        render_line_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "AreaChart",
            "Charts (2D)",
            "Native GPU canvas filled area chart with translucent fills, strokes, and legend",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[] | number[]"))
        .prop(
            PropSchema::optional("variant", "\"linear\" | \"natural\" | \"step\"")
                .with_default(Value::String("linear".into())),
        )
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string"))
        .prop(PropSchema::optional("height", "number").with_default(Value::Number(170.0))),
        render_area_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadarChart",
            "Charts (2D)",
            "Native GPU canvas spider/web radar polygon chart for multi-axis comparisons",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[]")),
        render_radar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "HorizontalBarChart",
            "Charts (2D)",
            "Horizontal grouped or stacked bar chart for ranked categories and long labels",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[] | number[]"))
        .prop(
            PropSchema::optional("variant", "\"grouped\" | \"stacked\"")
                .with_default(Value::String("grouped".into())),
        )
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string")),
        render_horizontal_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "Series",
            "Charts (2D)",
            "Named numeric data series for 2D charts",
        )
        .prop(PropSchema::required("category", "string"))
        .prop(PropSchema::required("values", "number[]")),
        render_series_standalone,
    );

    // ── Charts (1D) (4) ─────────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "PieChart",
            "Charts (1D)",
            "Native GPU canvas circular, donut, or semicircular pie chart with percentage legend",
        )
        .prop(PropSchema::required("labels", "string[] | Slice[]"))
        .prop(PropSchema::optional("values", "number[]"))
        .prop(
            PropSchema::optional("variant", "\"pie\" | \"donut\"")
                .with_default(Value::String("donut".into())),
        )
        .prop(
            PropSchema::optional("appearance", "\"circular\" | \"semiCircular\"")
                .with_default(Value::String("circular".into())),
        ),
        render_pie_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadialChart",
            "Charts (1D)",
            "Native GPU canvas concentric radial arc progress rings with legend",
        )
        .prop(PropSchema::required("labels", "string[] | Slice[]"))
        .prop(PropSchema::optional("values", "number[]")),
        render_radial_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "SingleStackedBarChart",
            "Charts (1D)",
            "Proportional single horizontal stacked bar with category percentages",
        )
        .prop(PropSchema::required("labels", "string[] | Slice[]"))
        .prop(PropSchema::optional("values", "number[]")),
        render_single_stacked_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "Slice",
            "Charts (1D)",
            "Single labeled numeric slice for 1D charts",
        )
        .prop(PropSchema::required("category", "string"))
        .prop(PropSchema::required("value", "number")),
        render_slice_standalone,
    );

    // ── Charts (Scatter) (3) ────────────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "ScatterChart",
            "Charts (Scatter)",
            "Native GPU canvas X/Y coordinate scatter and bubble plot",
        )
        .prop(PropSchema::required("datasets", "ScatterSeries[]"))
        .prop(PropSchema::optional("xLabel", "string"))
        .prop(PropSchema::optional("yLabel", "string")),
        render_scatter_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "ScatterSeries",
            "Charts (Scatter)",
            "Named dataset of Points for ScatterChart",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("points", "Point[]")),
        render_scatter_series_standalone,
    );

    reg.register_component(
        ComponentSchema::new(
            "Point",
            "Charts (Scatter)",
            "Numeric (x, y, z?) coordinate point",
        )
        .prop(PropSchema::required("x", "number"))
        .prop(PropSchema::required("y", "number"))
        .prop(PropSchema::optional("z", "number")),
        render_point_standalone,
    );

    // ── Convenience Data Vis Aliases ────────────────────────────────────────
    reg.register_component(
        ComponentSchema::new(
            "ProgressBar",
            "Charts (1D)",
            "Determinate progress indicator with label and percentage",
        )
        .prop(PropSchema::required("value", "number"))
        .prop(PropSchema::optional("max", "number").with_default(Value::Number(100.0)))
        .prop(PropSchema::optional("label", "string"))
        .prop(
            PropSchema::optional(
                "variant",
                "\"accent\" | \"success\" | \"warning\" | \"danger\"",
            )
            .with_default(Value::String("accent".into())),
        ),
        render_progress_bar,
    );

    reg.register_component(
        ComponentSchema::new(
            "Sparkline",
            "Charts (1D)",
            "Compact inline trend bar visualization",
        )
        .prop(PropSchema::required("values", "number[]"))
        .prop(PropSchema::optional("label", "string"))
        .prop(PropSchema::optional(
            "variant",
            "\"accent\" | \"success\" | \"warning\" | \"danger\"",
        )),
        render_sparkline,
    );
}

// ── Shared Extraction Helpers ───────────────────────────────────────────────

fn extract_2d_series(node: &ElementNode) -> (Vec<String>, Vec<(String, Vec<f64>)>) {
    let labels: Vec<String> = node
        .prop_array("labels")
        .map(|arr| arr.iter().map(Value::to_display_string).collect())
        .unwrap_or_default();

    let mut series_list: Vec<(String, Vec<f64>)> = Vec::new();
    if let Some(raw_series) = node.prop_array("series") {
        let has_series_nodes = raw_series
            .iter()
            .any(|v| matches!(v, Value::Element(el) if el.component == "Series"));

        if has_series_nodes {
            for item in raw_series {
                if let Value::Element(el) = item {
                    let name = el.prop_str("category").unwrap_or_else(|| "Series".into());
                    let vals = el
                        .prop_array("values")
                        .map(|a| a.iter().map(|v| v.as_f64().unwrap_or(0.0)).collect())
                        .unwrap_or_default();
                    series_list.push((name, vals));
                }
            }
        } else {
            let vals: Vec<f64> = raw_series
                .iter()
                .map(|v| v.as_f64().unwrap_or(0.0))
                .collect();
            series_list.push(("Value".into(), vals));
        }
    }
    (labels, series_list)
}

fn extract_1d_slices(node: &ElementNode) -> Vec<(String, f64)> {
    // Supports both `PieChart(labels, values)` AND `PieChart([Slice("A", 40), Slice("B", 60)])`.
    if let Some(first_arr) = node.prop_array("labels") {
        let is_slice_nodes = first_arr
            .iter()
            .any(|v| matches!(v, Value::Element(el) if el.component == "Slice"));
        if is_slice_nodes {
            return first_arr
                .iter()
                .filter_map(|v| match v {
                    Value::Element(el) => {
                        let cat = el.prop_str("category").unwrap_or_else(|| "Slice".into());
                        let val = el.prop_f64("value").unwrap_or(0.0).max(0.0);
                        Some((cat, val))
                    }
                    _ => None,
                })
                .collect();
        }

        let labels: Vec<String> = first_arr.iter().map(Value::to_display_string).collect();
        let vals: Vec<f64> = node
            .prop_array("values")
            .map(|a| {
                a.iter()
                    .map(|v| v.as_f64().unwrap_or(0.0).max(0.0))
                    .collect()
            })
            .unwrap_or_default();
        return labels
            .into_iter()
            .enumerate()
            .map(|(i, l)| (l, vals.get(i).copied().unwrap_or(0.0)))
            .collect();
    }
    Vec::new()
}

fn render_legend(
    series_names: &[String],
    y_label: Option<String>,
    ctx: &RenderContext<'_>,
) -> gpui::Div {
    let t = ctx.theme;
    let mut legend = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(12.0));

    let mut items = div().flex().flex_row().flex_wrap().gap(px(14.0));
    for (idx, name) in series_names.iter().enumerate() {
        items = items.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .w(px(9.0))
                        .h(px(9.0))
                        .rounded(px(2.0))
                        .bg(t.chart_color(idx)),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(name.clone()),
                ),
        );
    }
    legend = legend.child(items);
    if let Some(yl) = y_label
        && !yl.is_empty()
    {
        legend = legend.child(div().text_size(px(11.0)).text_color(t.text_muted).child(yl));
    }
    legend
}

fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: Hsla) {
    let mut b = PathBuilder::fill();
    let segs = 16;
    for i in 0..segs {
        let a = (i as f32 / segs as f32) * TAU;
        let pt = point(px(cx + r * a.cos()), px(cy + r * a.sin()));
        if i == 0 {
            b.move_to(pt);
        } else {
            b.line_to(pt);
        }
    }
    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_arc_wedge(
    window: &mut Window,
    cx: f32,
    cy: f32,
    outer_r: f32,
    inner_r: f32,
    start_angle: f32,
    end_angle: f32,
    color: Hsla,
) {
    let span = (end_angle - start_angle).max(0.001);
    let steps = ((span / TAU) * 64.0).ceil().max(6.0) as usize;
    let mut b = PathBuilder::fill();

    for i in 0..=steps {
        let a = start_angle + (i as f32 / steps as f32) * span;
        let pt = point(px(cx + outer_r * a.cos()), px(cy + outer_r * a.sin()));
        if i == 0 {
            b.move_to(pt);
        } else {
            b.line_to(pt);
        }
    }

    if inner_r > 0.5 {
        for i in (0..=steps).rev() {
            let a = start_angle + (i as f32 / steps as f32) * span;
            let pt = point(px(cx + inner_r * a.cos()), px(cy + inner_r * a.sin()));
            b.line_to(pt);
        }
    } else {
        b.line_to(point(px(cx), px(cy)));
    }

    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, color);
    }
}

// ── 2D Charts ───────────────────────────────────────────────────────────────

fn render_bar_chart(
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
    let chart_height = node
        .prop_f64("height")
        .map(|h| h.clamp(100.0, 320.0) as f32)
        .unwrap_or(160.0);

    let max_val = if stacked {
        (0..labels.len())
            .map(|ci| {
                series_list
                    .iter()
                    .map(|(_, vals)| vals.get(ci).copied().unwrap_or(0.0).max(0.0))
                    .sum::<f64>()
            })
            .fold(0.0_f64, f64::max)
            .max(1.0)
    } else {
        series_list
            .iter()
            .flat_map(|(_, vals)| vals.iter().copied())
            .fold(0.0_f64, f64::max)
            .max(1.0)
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

    for cat_idx in 0..labels.len() {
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
            let total: f64 = series_list
                .iter()
                .map(|(_, vals)| vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0))
                .sum();
            stack_col = stack_col.child(
                div()
                    .pb(px(3.0))
                    .text_size(px(10.5))
                    .font_family("JetBrains Mono")
                    .text_color(t.text_muted)
                    .child(format_number(total)),
            );
            for (s_idx, (_name, vals)) in series_list.iter().enumerate().rev() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
                let h = ((v / max_val) as f32 * bar_max_px).max(2.0);
                stack_col = stack_col.child(
                    div()
                        .w_full()
                        .h(px(h))
                        .when(s_idx == series_list.len() - 1, |s| s.rounded_t(px(4.0)))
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

            for (s_idx, (_s_name, vals)) in series_list.iter().enumerate() {
                let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
                let bar_h = ((v / max_val) as f32 * bar_max_px).max(4.0);
                let color = t.chart_color(s_idx);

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
                            .font_family("JetBrains Mono")
                            .text_color(t.text_muted)
                            .child(format_number(v)),
                    )
                    .child(div().w_full().h(px(bar_h)).rounded_t(px(4.0)).bg(color));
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

    if let Some(xl) = node.prop_str("xLabel")
        && !xl.is_empty()
    {
        wrapper = wrapper.child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(xl),
        );
    }

    wrapper.into_any_element()
}

fn render_line_chart(
    node: &ElementNode,
    window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    render_line_or_area(node, window, ctx, false)
}

fn render_area_chart(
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

    let step_mode = node.prop_str("variant").as_deref() == Some("step");
    let chart_height = node
        .prop_f64("height")
        .map(|h| h.clamp(110.0, 320.0) as f32)
        .unwrap_or(160.0);

    let max_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1.0);
    let min_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::min)
        .min(0.0);
    let span = (max_val - min_val).max(1.0);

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

            // Horizontal reference gridlines (4 levels)
            for i in 0..=3 {
                let y = oy + (i as f32 / 3.0) * h;
                let mut g = PathBuilder::stroke(px(1.0));
                g.move_to(point(px(ox), px(y)));
                g.line_to(point(px(ox + w), px(y)));
                if let Ok(path) = g.build() {
                    window.paint_path(path, grid_color);
                }
            }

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
                        let norm = ((v - min_val) / span) as f32;
                        let x = ox + i as f32 * step_x;
                        let y = oy + h - norm * h;
                        (x, y)
                    })
                    .collect();

                if pts.len() >= 2 {
                    if fill_area {
                        let mut area = PathBuilder::fill();
                        area.move_to(point(px(pts[0].0), px(oy + h)));
                        for (i, &(x, y)) in pts.iter().enumerate() {
                            if step_mode && i > 0 {
                                area.line_to(point(px(x), px(pts[i - 1].1)));
                            }
                            area.line_to(point(px(x), px(y)));
                        }
                        area.line_to(point(px(pts[pts.len() - 1].0), px(oy + h)));
                        area.close();
                        if let Ok(path) = area.build() {
                            window.paint_path(path, color.opacity(0.20));
                        }
                    }

                    let mut line = PathBuilder::stroke(px(2.2));
                    line.move_to(point(px(pts[0].0), px(pts[0].1)));
                    for i in 1..pts.len() {
                        if step_mode {
                            line.line_to(point(px(pts[i].0), px(pts[i - 1].1)));
                        }
                        line.line_to(point(px(pts[i].0), px(pts[i].1)));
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
                    .font_family("JetBrains Mono")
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
    wrapper.into_any_element()
}

fn render_radar_chart(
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
        .max(1.0);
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

            // 4 concentric rings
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

            // Spokes
            for i in 0..axes {
                let a = -FRAC_PI_2 + i as f32 * (TAU / axes as f32);
                let mut s = PathBuilder::stroke(px(1.0));
                s.move_to(point(px(cx), px(cy)));
                s.line_to(point(px(cx + radius * a.cos()), px(cy + radius * a.sin())));
                if let Ok(path) = s.build() {
                    window.paint_path(path, grid_color.opacity(0.55));
                }
            }

            // Series polygons
            for (s_idx, (_name, vals)) in series_clone.iter().enumerate() {
                let color = colors[s_idx];
                let mut fill_b = PathBuilder::fill();
                let mut stroke_b = PathBuilder::stroke(px(2.0));
                let mut pts = Vec::with_capacity(axes);
                for i in 0..axes {
                    let v = vals.get(i).copied().unwrap_or(0.0).max(0.0);
                    let r = radius * (v / max_val) as f32;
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

fn render_horizontal_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let (labels, series_list) = extract_2d_series(node);
    if labels.is_empty() || series_list.is_empty() {
        return div().into_any_element();
    }

    let max_val = series_list
        .iter()
        .flat_map(|(_, vals)| vals.iter().copied())
        .fold(0.0_f64, f64::max)
        .max(1.0);

    let names: Vec<String> = series_list.iter().map(|(n, _)| n.clone()).collect();
    let mut wrapper = div().flex().flex_col().w_full().gap(px(10.0));
    if series_list.len() > 1 {
        wrapper = wrapper.child(render_legend(&names, node.prop_str("xLabel"), ctx));
    }

    for (cat_idx, label) in labels.iter().enumerate() {
        let mut bars = div().flex().flex_col().flex_1().min_w_0().gap(px(4.0));
        for (s_idx, (_s_name, vals)) in series_list.iter().enumerate() {
            let v = vals.get(cat_idx).copied().unwrap_or(0.0).max(0.0);
            let frac = (v / max_val).clamp(0.02, 1.0) as f32;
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
                            .rounded(px(4.0))
                            .bg(t.bg_subtle)
                            .overflow_hidden()
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(frac))
                                    .rounded(px(4.0))
                                    .bg(t.chart_color(s_idx)),
                            ),
                    )
                    .child(
                        div()
                            .w(px(46.0))
                            .flex()
                            .justify_end()
                            .font_family("JetBrains Mono")
                            .text_size(px(11.0))
                            .text_color(t.text_secondary)
                            .child(format_number(v)),
                    ),
            );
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

    wrapper.into_any_element()
}

fn render_series_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let name = node.prop_str("category").unwrap_or_else(|| "Series".into());
    render_pill(&name, "accent", ctx).into_any_element()
}

// ── 1D Charts ───────────────────────────────────────────────────────────────

fn render_pie_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let slices = extract_1d_slices(node);
    if slices.is_empty() {
        return div().into_any_element();
    }

    let total: f64 = slices.iter().map(|(_, v)| *v).sum::<f64>().max(1e-6);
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
                let frac = (*val / total) as f32;
                let sweep = frac * full_span;
                if sweep > 0.005 {
                    paint_arc_wedge(
                        window,
                        cx,
                        cy,
                        outer_r,
                        inner_r,
                        cursor,
                        cursor + sweep - 0.015,
                        colors[idx],
                    );
                }
                cursor += sweep;
            }
        },
    )
    .w(px(156.0))
    .h(px(148.0));

    let mut legend = div().flex().flex_col().flex_1().min_w_0().gap(px(7.0));
    for (idx, (label, val)) in slices.iter().enumerate() {
        let pct = (*val / total) * 100.0;
        legend = legend.child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .justify_between()
                .gap(px(8.0))
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .w(px(9.0))
                                .h(px(9.0))
                                .rounded(px(2.0))
                                .bg(t.chart_color(idx)),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
                                .child(label.clone()),
                        ),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(format!("{} ({pct:.0}%)", format_number(*val))),
                ),
        );
    }

    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(18.0))
        .child(pie_canvas)
        .child(legend)
        .into_any_element()
}

fn render_radial_chart(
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
        .max(1.0);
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
            let thickness = ((max_r * 0.65) / ring_count as f32).clamp(6.0, 13.0);

            for (idx, (_label, val)) in slices_clone.iter().take(ring_count).enumerate() {
                let outer = max_r - idx as f32 * (thickness + 4.0);
                let inner = (outer - thickness).max(6.0);
                paint_arc_wedge(
                    window,
                    cx,
                    cy,
                    outer,
                    inner,
                    -FRAC_PI_2,
                    -FRAC_PI_2 + TAU - 0.01,
                    track_color,
                );
                let frac = (*val / max_val).clamp(0.04, 1.0) as f32;
                paint_arc_wedge(
                    window,
                    cx,
                    cy,
                    outer,
                    inner,
                    -FRAC_PI_2,
                    -FRAC_PI_2 + frac * TAU * 0.88,
                    colors[idx],
                );
            }
        },
    )
    .w(px(156.0))
    .h(px(148.0));

    let mut legend = div().flex().flex_col().flex_1().min_w_0().gap(px(7.0));
    for (idx, (label, val)) in slices.iter().enumerate() {
        legend = legend.child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .gap(px(7.0))
                        .child(
                            div()
                                .w(px(9.0))
                                .h(px(9.0))
                                .rounded(px(999.0))
                                .bg(t.chart_color(idx)),
                        )
                        .child(
                            div()
                                .text_size(px(12.0))
                                .text_color(t.text_primary)
                                .child(label.clone()),
                        ),
                )
                .child(
                    div()
                        .font_family("JetBrains Mono")
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(format_number(*val)),
                ),
        );
    }

    div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(16.0))
        .child(radial_canvas)
        .child(legend)
        .into_any_element()
}

fn render_single_stacked_bar_chart(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let slices = extract_1d_slices(node);
    if slices.is_empty() {
        return div().into_any_element();
    }
    let total: f64 = slices.iter().map(|(_, v)| *v).sum::<f64>().max(1e-6);

    let mut bar = div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(18.0))
        .rounded(px(6.0))
        .overflow_hidden()
        .bg(t.bg_subtle);

    for (idx, (_label, val)) in slices.iter().enumerate() {
        let frac = (*val / total) as f32;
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

fn render_slice_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let cat = node.prop_str("category").unwrap_or_else(|| "Slice".into());
    let val = node.prop_f64("value").unwrap_or(0.0);
    render_pill(&format!("{cat}: {}", format_number(val)), "accent", ctx).into_any_element()
}

// ── Scatter Charts ──────────────────────────────────────────────────────────

fn render_scatter_chart(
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
                                    pe.prop_f64("x").unwrap_or(0.0),
                                    pe.prop_f64("y").unwrap_or(0.0),
                                    pe.prop_f64("z").unwrap_or(5.0),
                                )),
                                Value::Object(map) => Some((
                                    map.get("x").and_then(Value::as_f64).unwrap_or(0.0),
                                    map.get("y").and_then(Value::as_f64).unwrap_or(0.0),
                                    map.get("z").and_then(Value::as_f64).unwrap_or(5.0),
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
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    if !min_x.is_finite() {
        min_x = 0.0;
        max_x = 100.0;
        min_y = 0.0;
        max_y = 100.0;
    }
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);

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

            for i in 0..=3 {
                let fy = oy + (i as f32 / 3.0) * h;
                let mut gh = PathBuilder::stroke(px(1.0));
                gh.move_to(point(px(ox), px(fy)));
                gh.line_to(point(px(ox + w), px(fy)));
                if let Ok(p) = gh.build() {
                    window.paint_path(p, grid_color);
                }

                let fx = ox + (i as f32 / 3.0) * w;
                let mut gv = PathBuilder::stroke(px(1.0));
                gv.move_to(point(px(fx), px(oy)));
                gv.line_to(point(px(fx), px(oy + h)));
                if let Ok(p) = gv.build() {
                    window.paint_path(p, grid_color.opacity(0.6));
                }
            }

            for (idx, (_, pts)) in ds_clone.iter().enumerate() {
                let color = colors[idx];
                for &(x, y, z) in pts {
                    let px_x = ox + ((x - min_x) / span_x) as f32 * w;
                    let px_y = oy + h - ((y - min_y) / span_y) as f32 * h;
                    let r = (z as f32).clamp(3.5, 11.0);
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

    if let Some(xl) = node.prop_str("xLabel")
        && !xl.is_empty()
    {
        wrapper = wrapper.child(
            div()
                .w_full()
                .flex()
                .justify_center()
                .text_size(px(11.0))
                .text_color(t.text_muted)
                .child(xl),
        );
    }

    wrapper.into_any_element()
}

fn render_scatter_series_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let name = node
        .prop_str("name")
        .unwrap_or_else(|| "ScatterSeries".into());
    render_pill(&name, "accent", ctx).into_any_element()
}

fn render_point_standalone(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let x = node.prop_f64("x").unwrap_or(0.0);
    let y = node.prop_f64("y").unwrap_or(0.0);
    render_pill(
        &format!("({}, {})", format_number(x), format_number(y)),
        "neutral",
        ctx,
    )
    .into_any_element()
}

// ── ProgressBar & Sparkline ─────────────────────────────────────────────────

fn render_progress_bar(
    node: &ElementNode,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let value = node.prop_f64("value").unwrap_or(0.0);
    let max = node.prop_f64("max").unwrap_or(100.0).max(1e-6);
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
                .font_family("JetBrains Mono")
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

fn render_sparkline(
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
    let max_val = vals.iter().copied().fold(0.0_f64, f64::max).max(1.0);

    let mut bars = div().flex().flex_row().items_end().h(px(28.0)).gap(px(3.0));
    for v in vals {
        let h = ((v.max(0.0) / max_val) as f32 * 26.0).max(3.0);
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
