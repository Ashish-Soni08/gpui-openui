use std::f32::consts::PI;

use gpui::{AnyElement, FontWeight, Hsla, Rgba, Window, canvas, div, prelude::*, px};

use crate::components::render_pill;
use crate::registry::{ComponentRegistry, RenderContext};
use crate::theme::{contrasting_text, mix_rgba, with_alpha};
use crate::value::{Value, format_number};
use crate::{OpenUIChoice, OpenUIComponent};

/// Color ramp palette for the GPU-native `Heatmap` component.
#[derive(Debug, Clone, Copy, PartialEq, Eq, OpenUIChoice)]
pub enum HeatmapPalette {
    Accent,
    Thermal,
    Emerald,
}

/// GPU-native 2D matrix heatmap with theme-driven intensity quads, labels, and scale legend.
#[derive(Debug, Clone, OpenUIComponent)]
#[openui(
    name = "Heatmap",
    group = "GPU Extras",
    description = "2D matrix of GPU quads with theme-driven color intensity ramps and scale legend"
)]
pub struct HeatmapProps {
    pub title: String,
    pub rows: Vec<String>,
    pub columns: Vec<String>,
    pub values: Vec<Vec<f64>>,
    #[openui(default = HeatmapPalette::Accent)]
    pub palette: HeatmapPalette,
    pub unit: Option<String>,
}

/// Semantic arc color override for `Gauge`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, OpenUIChoice)]
pub enum GaugeTone {
    Auto,
    Accent,
    Success,
    Warning,
    Danger,
}

/// GPU canvas semicircular vector arc gauge with threshold arcs and live readout.
#[derive(Debug, Clone, OpenUIComponent)]
#[openui(
    name = "Gauge",
    group = "GPU Extras",
    description = "GPUI canvas semicircular vector arc gauge with threshold bands and bold readout"
)]
pub struct GaugeProps {
    pub label: String,
    pub value: f64,
    #[openui(default = 0.0)]
    pub min: f64,
    #[openui(default = 100.0)]
    pub max: f64,
    pub unit: Option<String>,
    pub subtitle: Option<String>,
    #[openui(default = GaugeTone::Auto)]
    pub tone: GaugeTone,
}

/// Line-numbered syntax-colored unified diff viewer (`+`/`-`/`@@`).
#[derive(Debug, Clone, OpenUIComponent)]
#[openui(
    name = "DiffBlock",
    group = "GPU Extras",
    description = "Line-numbered syntax-colored unified code/config diff viewer with +/- badges"
)]
pub struct DiffBlockProps {
    pub filename: String,
    pub diff: String,
    pub language: Option<String>,
}

/// Vertical density for the `Timeline` milestone rail.
#[derive(Debug, Clone, Copy, PartialEq, Eq, OpenUIChoice)]
pub enum TimelineDensity {
    Comfortable,
    Compact,
}

/// Vertical milestone & event timeline rail with status dots, connecting line, and timestamps.
#[derive(Debug, Clone, OpenUIComponent)]
#[openui(
    name = "Timeline",
    group = "GPU Extras",
    description = "Vertical milestone rail with status dots, connecting rail line, timestamps, and badges"
)]
pub struct TimelineProps {
    pub items: Vec<Value>,
    #[openui(default = TimelineDensity::Comfortable)]
    pub density: TimelineDensity,
}

/// Register the 4 optional GPU-native derived extra components (`Heatmap`, `Gauge`, `DiffBlock`,
/// `Timeline`) onto `registry`.
pub fn register_extra_components(reg: &mut ComponentRegistry) {
    reg.register_typed::<HeatmapProps, _>(render_heatmap);
    reg.register_typed::<GaugeProps, _>(render_gauge);
    reg.register_typed::<DiffBlockProps, _>(render_diff_block);
    reg.register_typed::<TimelineProps, _>(render_timeline);
}

fn heatmap_color(norm: f32, palette: HeatmapPalette, ctx: &RenderContext<'_>) -> Rgba {
    let t = ctx.theme;
    let f = norm.clamp(0.0, 1.0);
    match palette {
        HeatmapPalette::Accent => mix_rgba(t.bg_subtle, t.accent, 0.12 + f * 0.88),
        HeatmapPalette::Emerald => mix_rgba(t.bg_subtle, t.success, 0.12 + f * 0.88),
        HeatmapPalette::Thermal => {
            if f < 0.5 {
                mix_rgba(t.bg_subtle, t.warning, 0.15 + (f * 2.0) * 0.78)
            } else {
                mix_rgba(t.warning, t.danger, (f - 0.5) * 2.0)
            }
        }
    }
}

fn render_heatmap(
    props: HeatmapProps,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let mut min_v = f64::INFINITY;
    let mut max_v = f64::NEG_INFINITY;
    for row in &props.values {
        for &v in row {
            if v.is_finite() {
                min_v = min_v.min(v);
                max_v = max_v.max(v);
            }
        }
    }
    if !min_v.is_finite() || !max_v.is_finite() {
        min_v = 0.0;
        max_v = 1.0;
    }
    let unit = props.unit.as_deref().unwrap_or("");
    const MAX_HEATMAP_ROWS: usize = 64;
    const MAX_HEATMAP_COLS: usize = 64;

    // Scale legend (5 intensity stops)
    let mut legend = div().flex().flex_row().items_center().gap(px(4.0)).child(
        div()
            .font_family(t.font_mono)
            .text_size(px(10.5))
            .text_color(t.text_muted)
            .child(format!("{}{unit}", format_number(min_v))),
    );
    for step in 0..5 {
        let norm = step as f32 / 4.0;
        legend = legend.child(
            div()
                .w(px(12.0))
                .h(px(12.0))
                .rounded(px(2.0))
                .bg(heatmap_color(norm, props.palette, ctx)),
        );
    }
    legend = legend.child(
        div()
            .font_family(t.font_mono)
            .text_size(px(10.5))
            .text_color(t.text_muted)
            .child(format!("{}{unit}", format_number(max_v))),
    );

    let header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .child(
            div()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_primary)
                .child(props.title),
        )
        .child(legend);

    let raw_cols = props
        .columns
        .len()
        .max(props.values.iter().map(Vec::len).max().unwrap_or(0));
    let num_cols = raw_cols.min(MAX_HEATMAP_COLS);
    let raw_rows = props.rows.len().max(props.values.len());
    let num_rows = raw_rows.min(MAX_HEATMAP_ROWS);

    // Column header row
    let mut col_header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .gap(px(4.0))
        .child(div().w(px(88.0)));
    for c_idx in 0..num_cols {
        let label = props
            .columns
            .get(c_idx)
            .cloned()
            .unwrap_or_else(|| format!("C{}", c_idx + 1));
        col_header = col_header.child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .justify_center()
                .font_family(t.font_mono)
                .text_size(px(10.5))
                .text_color(t.text_muted)
                .child(label),
        );
    }

    let mut grid = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(4.0))
        .child(col_header);

    for r_idx in 0..num_rows {
        let row_label = props
            .rows
            .get(r_idx)
            .cloned()
            .unwrap_or_else(|| format!("R{}", r_idx + 1));
        let mut row_div = div()
            .flex()
            .flex_row()
            .w_full()
            .items_center()
            .gap(px(4.0))
            .child(
                div()
                    .w(px(88.0))
                    .font_family(t.font_mono)
                    .text_size(px(11.0))
                    .text_color(t.text_secondary)
                    .child(row_label),
            );

        let row_vals = props.values.get(r_idx);
        for c_idx in 0..num_cols {
            let val = row_vals
                .and_then(|r| r.get(c_idx))
                .copied()
                .filter(|v| v.is_finite())
                .unwrap_or(min_v);
            let norm = crate::charts::geometry::normalize_unit(val, min_v, max_v) as f32;
            let bg = heatmap_color(norm, props.palette, ctx);
            let fg = contrasting_text(bg);
            row_div = row_div.child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h(px(28.0))
                    .rounded(px(t.radius_sm.min(4.0)))
                    .bg(bg)
                    .border_1()
                    .border_color(with_alpha(t.border, 0.35))
                    .flex()
                    .items_center()
                    .justify_center()
                    .font_family(t.font_mono)
                    .text_size(px(10.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(fg)
                    .child(format!("{}{unit}", format_number(val))),
            );
        }
        grid = grid.child(row_div);
    }

    div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(8.0))
        .child(header)
        .child(grid)
        .into_any_element()
}

fn render_gauge(props: GaugeProps, _window: &mut Window, ctx: &RenderContext<'_>) -> AnyElement {
    let t = ctx.theme;
    let min = if props.min.is_finite() {
        props.min
    } else {
        0.0
    };
    let max = if props.max.is_finite() && props.max > min {
        props.max
    } else {
        min + 100.0
    };
    let val = if props.value.is_finite() {
        props.value.clamp(min, max)
    } else {
        min
    };
    let frac = crate::charts::geometry::normalize_unit(val, min, max) as f32;

    let fill_rgba = match props.tone {
        GaugeTone::Accent => t.accent,
        GaugeTone::Success => t.success,
        GaugeTone::Warning => t.warning,
        GaugeTone::Danger => t.danger,
        GaugeTone::Auto => {
            if frac < 0.65 {
                t.success
            } else if frac < 0.85 {
                t.warning
            } else {
                t.danger
            }
        }
    };

    let track_color: Hsla = t.bg_subtle.into();
    let fill_color: Hsla = fill_rgba.into();
    let ok_band: Hsla = with_alpha(t.success, 0.55).into();
    let warn_band: Hsla = with_alpha(t.warning, 0.65).into();
    let crit_band: Hsla = with_alpha(t.danger, 0.7).into();
    let tip_color: Hsla = t.bg_surface.into();

    let gauge_canvas = canvas(
        move |_bounds, _window, _cx| (),
        move |bounds, _, window, _cx| {
            let bw = f32::from(bounds.size.width).max(120.0);
            let bh = f32::from(bounds.size.height).max(76.0);
            let cx = f32::from(bounds.origin.x) + bw * 0.5;
            let cy = f32::from(bounds.origin.y) + bh - 8.0;
            let outer_r = (bw * 0.44).min(bh - 14.0).max(28.0);
            let inner_r = (outer_r - 13.0).max(12.0);
            let halo_inner = outer_r + 3.0;
            let halo_outer = outer_r + 6.0;

            use crate::charts::geometry::{ArcWedge, paint_arc_wedge, paint_circle};

            // Screen-space top semicircle: -PI (left) clockwise over -PI/2 (top) to 0.0 (right).
            paint_arc_wedge(
                window,
                ArcWedge {
                    cx,
                    cy,
                    outer_r: halo_outer,
                    inner_r: halo_inner,
                    start_angle: -PI,
                    end_angle: -PI * 0.35,
                    color: ok_band,
                },
            );
            paint_arc_wedge(
                window,
                ArcWedge {
                    cx,
                    cy,
                    outer_r: halo_outer,
                    inner_r: halo_inner,
                    start_angle: -PI * 0.35,
                    end_angle: -PI * 0.15,
                    color: warn_band,
                },
            );
            paint_arc_wedge(
                window,
                ArcWedge {
                    cx,
                    cy,
                    outer_r: halo_outer,
                    inner_r: halo_inner,
                    start_angle: -PI * 0.15,
                    end_angle: 0.0,
                    color: crit_band,
                },
            );

            // Background track & active value progress sweep
            paint_arc_wedge(
                window,
                ArcWedge {
                    cx,
                    cy,
                    outer_r,
                    inner_r,
                    start_angle: -PI,
                    end_angle: 0.0,
                    color: track_color,
                },
            );
            let end_angle = -PI * (1.0 - frac);
            if frac > 1e-4 {
                paint_arc_wedge(
                    window,
                    ArcWedge {
                        cx,
                        cy,
                        outer_r,
                        inner_r,
                        start_angle: -PI,
                        end_angle,
                        color: fill_color,
                    },
                );
            }

            // Indicator dot centered on active arc tip
            let mid_r = (inner_r + outer_r) * 0.5;
            let tip_x = cx + mid_r * end_angle.cos();
            let tip_y = cy + mid_r * end_angle.sin();
            paint_circle(window, tip_x, tip_y, 3.5, tip_color);
        },
    )
    .w_full()
    .h(px(108.0));

    let unit = props.unit.as_deref().unwrap_or("");
    let readout = format!("{}{unit}", format_number(val));

    div()
        .flex()
        .flex_col()
        .w_full()
        .items_center()
        .gap(px(4.0))
        .p(px(12.0))
        .rounded(px(t.radius_lg))
        .bg(t.bg_surface)
        .border_1()
        .border_color(t.border)
        .child(
            div()
                .text_size(px(12.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(t.text_secondary)
                .child(props.label),
        )
        .child(gauge_canvas)
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(22.0))
                .font_weight(FontWeight::BOLD)
                .text_color(t.text_primary)
                .child(readout),
        )
        .child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .justify_between()
                .px(px(6.0))
                .font_family(t.font_mono)
                .text_size(px(10.5))
                .text_color(t.text_muted)
                .child(format!("{}{unit}", format_number(min)))
                .child(props.subtitle.unwrap_or_default())
                .child(format!("{}{unit}", format_number(max))),
        )
        .into_any_element()
}

fn render_diff_block(
    props: DiffBlockProps,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let lines: Vec<&str> = props.diff.lines().collect();
    let mut additions = 0usize;
    let mut deletions = 0usize;
    for l in &lines {
        if l.starts_with('+') && !l.starts_with("+++") {
            additions += 1;
        } else if l.starts_with('-') && !l.starts_with("---") {
            deletions += 1;
        }
    }

    let mut header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .gap(px(8.0))
        .px(px(12.0))
        .py(px(8.0))
        .bg(t.bg_subtle)
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(8.0))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(12.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(props.filename),
                )
                .when_some(props.language.filter(|l| !l.is_empty()), |d, lang| {
                    d.child(
                        div()
                            .font_family(t.font_mono)
                            .text_size(px(10.5))
                            .text_color(t.text_muted)
                            .child(lang),
                    )
                }),
        );

    let badges = div()
        .flex()
        .flex_row()
        .items_center()
        .gap(px(6.0))
        .child(render_pill(&format!("+{additions}"), "success", ctx))
        .child(render_pill(&format!("-{deletions}"), "danger", ctx));
    header = header.child(badges);

    let mut body = div()
        .flex()
        .flex_col()
        .w_full()
        .py(px(6.0))
        .bg(t.bg_code)
        .font_family(t.font_mono)
        .text_size(px(11.5));

    let mut line_no = 1usize;
    for raw in lines {
        let (row_bg, marker, marker_color, text_color, show_num) = if raw.starts_with("@@") {
            (t.accent_soft, "@@", t.accent, t.accent, false)
        } else if raw.starts_with('+') && !raw.starts_with("+++") {
            (t.success_soft, "+", t.success, t.text_primary, true)
        } else if raw.starts_with('-') && !raw.starts_with("---") {
            (t.danger_soft, "-", t.danger, t.text_primary, true)
        } else {
            (t.bg_code, " ", t.text_muted, t.text_secondary, true)
        };

        let num_str = if show_num {
            let s = format!("{line_no:>3}");
            line_no += 1;
            s
        } else {
            "   ".into()
        };

        let code_text = if marker == "+" || marker == "-" {
            raw[1..].to_string()
        } else {
            raw.to_string()
        };

        body = body.child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .items_center()
                .gap(px(8.0))
                .px(px(10.0))
                .py(px(2.0))
                .bg(row_bg)
                .child(
                    div()
                        .w(px(28.0))
                        .text_size(px(10.5))
                        .text_color(t.text_muted)
                        .child(num_str),
                )
                .child(
                    div()
                        .w(px(16.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(marker_color)
                        .child(marker),
                )
                .child(div().flex_1().min_w_0().text_color(text_color).child(
                    if code_text.is_empty() {
                        " ".to_string()
                    } else {
                        code_text
                    },
                )),
        );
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
        .child(body)
        .into_any_element()
}

fn render_timeline(
    props: TimelineProps,
    _window: &mut Window,
    ctx: &RenderContext<'_>,
) -> AnyElement {
    let t = ctx.theme;
    let compact = props.density == TimelineDensity::Compact;
    let row_pb = if compact { 8.0 } else { 14.0 };

    let mut rail = div().flex().flex_col().w_full();
    let total = props.items.len();

    for (idx, item) in props.items.iter().enumerate() {
        let (title, time, desc, status, badge) = match item.unwrap_binding() {
            Value::Object(map) => (
                map.get("title")
                    .and_then(Value::as_opt_string)
                    .unwrap_or_default(),
                map.get("time").and_then(Value::as_opt_string),
                map.get("description")
                    .or_else(|| map.get("details"))
                    .and_then(Value::as_opt_string),
                map.get("status")
                    .and_then(Value::as_opt_string)
                    .unwrap_or_else(|| "done".into()),
                map.get("badge").and_then(Value::as_opt_string),
            ),
            other => (other.to_display_string(), None, None, "done".into(), None),
        };

        let (dot_color, halo_color, badge_variant) = match status.as_str() {
            "done" | "success" | "completed" => (t.success, t.success_soft, "success"),
            "active" | "in_progress" | "running" => (t.accent, t.accent_soft, "accent"),
            "warning" | "warn" => (t.warning, t.warning_soft, "warning"),
            "danger" | "error" | "failed" => (t.danger, t.danger_soft, "danger"),
            _ => (t.border_strong, t.bg_subtle, "neutral"),
        };

        let is_last = idx + 1 == total;
        let dot = div()
            .w(px(18.0))
            .h(px(18.0))
            .rounded(px(999.0))
            .bg(halo_color)
            .flex()
            .items_center()
            .justify_center()
            .child(div().w(px(8.0)).h(px(8.0)).rounded(px(999.0)).bg(dot_color));

        let mut left_rail = div()
            .flex()
            .flex_col()
            .items_center()
            .w(px(20.0))
            .child(dot);
        if !is_last {
            left_rail = left_rail.child(div().flex_1().w(px(2.0)).min_h(px(18.0)).bg(t.border));
        }

        let mut title_row = div()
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
                    .gap(px(8.0))
                    .child(
                        div()
                            .text_size(px(13.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child(title),
                    )
                    .when_some(badge.filter(|b| !b.is_empty()), |d, b| {
                        d.child(render_pill(&b, badge_variant, ctx))
                    }),
            );

        if let Some(ts) = time.filter(|s| !s.is_empty()) {
            title_row = title_row.child(
                div()
                    .font_family(t.font_mono)
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child(ts),
            );
        }

        let mut right_col = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(3.0))
            .pb(px(if is_last { 2.0 } else { row_pb }))
            .child(title_row);

        if let Some(d_str) = desc.filter(|s| !s.is_empty()) {
            right_col = right_col.child(
                div()
                    .text_size(px(12.0))
                    .text_color(t.text_secondary)
                    .line_height(px(17.5))
                    .child(d_str),
            );
        }

        rail = rail.child(
            div()
                .flex()
                .flex_row()
                .w_full()
                .gap(px(10.0))
                .child(left_rail)
                .child(right_col),
        );
    }

    rail.into_any_element()
}
