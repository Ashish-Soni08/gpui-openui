mod cartesian;
pub(crate) mod geometry;
mod inline;
mod polar;

use gpui::{div, prelude::*, px};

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
        cartesian::render_bar_chart,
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
        cartesian::render_line_chart,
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
        cartesian::render_area_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadarChart",
            "Charts (2D)",
            "Native GPU canvas spider/web radar polygon chart for multi-axis comparisons",
        )
        .prop(PropSchema::required("labels", "string[]"))
        .prop(PropSchema::required("series", "Series[]")),
        polar::render_radar_chart,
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
        cartesian::render_horizontal_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "Series",
            "Charts (2D)",
            "Named numeric data series for 2D charts",
        )
        .prop(PropSchema::required("category", "string"))
        .prop(PropSchema::required("values", "number[]")),
        inline::render_series_standalone,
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
        polar::render_pie_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "RadialChart",
            "Charts (1D)",
            "Native GPU canvas concentric radial arc progress rings with legend",
        )
        .prop(PropSchema::required("labels", "string[] | Slice[]"))
        .prop(PropSchema::optional("values", "number[]")),
        polar::render_radial_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "SingleStackedBarChart",
            "Charts (1D)",
            "Proportional single horizontal stacked bar with category percentages",
        )
        .prop(PropSchema::required("labels", "string[] | Slice[]"))
        .prop(PropSchema::optional("values", "number[]")),
        inline::render_single_stacked_bar_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "Slice",
            "Charts (1D)",
            "Single labeled numeric slice for 1D charts",
        )
        .prop(PropSchema::required("category", "string"))
        .prop(PropSchema::required("value", "number")),
        inline::render_slice_standalone,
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
        cartesian::render_scatter_chart,
    );

    reg.register_component(
        ComponentSchema::new(
            "ScatterSeries",
            "Charts (Scatter)",
            "Named dataset of Points for ScatterChart",
        )
        .prop(PropSchema::required("name", "string"))
        .prop(PropSchema::required("points", "Point[]")),
        inline::render_scatter_series_standalone,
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
        inline::render_point_standalone,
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
        inline::render_progress_bar,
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
        inline::render_sparkline,
    );
}

pub(crate) fn finite_or(val: Option<f64>, fallback: f64) -> f64 {
    val.filter(|n| n.is_finite()).unwrap_or(fallback)
}

pub(crate) fn extract_2d_series(node: &ElementNode) -> (Vec<String>, Vec<(String, Vec<f64>)>) {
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
                        .map(|a| a.iter().map(|v| finite_or(v.as_f64(), 0.0)).collect())
                        .unwrap_or_default();
                    series_list.push((name, vals));
                }
            }
        } else {
            let vals: Vec<f64> = raw_series
                .iter()
                .map(|v| finite_or(v.as_f64(), 0.0))
                .collect();
            series_list.push(("Value".into(), vals));
        }
    }
    (labels, series_list)
}

pub(crate) fn extract_1d_slices(node: &ElementNode) -> Vec<(String, f64)> {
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
                        let val = finite_or(el.prop_f64("value"), 0.0).max(0.0);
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
                    .map(|v| finite_or(v.as_f64(), 0.0).max(0.0))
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

pub(crate) fn render_legend(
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

/// Shared vertical swatch + label + monospace value legend used by both `PieChart` and `RadialChart`.
pub(crate) fn render_value_legend(
    slices: &[(String, f64)],
    show_percent_total: Option<f64>,
    round_swatch: bool,
    ctx: &RenderContext<'_>,
) -> gpui::Div {
    let t = ctx.theme;
    let mut legend = div().flex().flex_col().flex_1().min_w_0().gap(px(7.0));
    for (idx, (label, val)) in slices.iter().enumerate() {
        let value_text = match show_percent_total {
            Some(total) => {
                let pct = (*val / total.max(1e-9)) * 100.0;
                format!("{} ({pct:.0}%)", format_number(*val))
            }
            None => format_number(*val),
        };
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
                                .rounded(px(if round_swatch { 999.0 } else { 2.0 }))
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
                        .font_family(t.font_mono)
                        .text_size(px(11.5))
                        .text_color(t.text_secondary)
                        .child(value_text),
                ),
        );
    }
    legend
}

pub(crate) fn render_x_label(label: Option<String>, ctx: &RenderContext<'_>) -> Option<gpui::Div> {
    let xl = label?;
    if xl.is_empty() {
        return None;
    }
    Some(
        div()
            .w_full()
            .flex()
            .justify_center()
            .text_size(px(11.0))
            .text_color(ctx.theme.text_muted)
            .child(xl),
    )
}
