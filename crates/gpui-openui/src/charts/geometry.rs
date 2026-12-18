use std::f32::consts::TAU;

use gpui::{Hsla, PathBuilder, Window, point, px};

/// Normalize `val` into `[0.0, 1.0]` across `[min, max]` without overflowing `max - min` or producing `NaN`.
pub(crate) fn normalize_unit(val: f64, min: f64, max: f64) -> f64 {
    if !val.is_finite() || !min.is_finite() || !max.is_finite() || max <= min {
        return 0.0;
    }
    let span = max - min;
    let norm = if span.is_finite() && span > 0.0 {
        (val - min) / span
    } else {
        let half_span = (max * 0.5) - (min * 0.5);
        if half_span.is_finite() && half_span > 0.0 {
            ((val * 0.5) - (min * 0.5)) / half_span
        } else {
            0.0
        }
    };
    if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

pub(crate) fn paint_circle(window: &mut Window, cx: f32, cy: f32, r: f32, color: Hsla) {
    if !cx.is_finite() || !cy.is_finite() || !r.is_finite() || r <= 0.0 {
        return;
    }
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

pub(crate) struct ArcWedge {
    pub cx: f32,
    pub cy: f32,
    pub outer_r: f32,
    pub inner_r: f32,
    pub start_angle: f32,
    pub end_angle: f32,
    pub color: Hsla,
}

pub(crate) fn paint_arc_wedge(window: &mut Window, wedge: ArcWedge) {
    if !wedge.cx.is_finite()
        || !wedge.cy.is_finite()
        || !wedge.outer_r.is_finite()
        || !wedge.inner_r.is_finite()
        || !wedge.start_angle.is_finite()
        || !wedge.end_angle.is_finite()
        || wedge.outer_r <= 0.5
        || wedge.outer_r <= wedge.inner_r + 0.5
    {
        return;
    }
    let span = (wedge.end_angle - wedge.start_angle).clamp(0.001, TAU);
    let steps = ((span / TAU) * 64.0).ceil().clamp(6.0, 96.0) as usize;
    let mut b = PathBuilder::fill();

    for i in 0..=steps {
        let a = wedge.start_angle + (i as f32 / steps as f32) * span;
        let pt = point(
            px(wedge.cx + wedge.outer_r * a.cos()),
            px(wedge.cy + wedge.outer_r * a.sin()),
        );
        if i == 0 {
            b.move_to(pt);
        } else {
            b.line_to(pt);
        }
    }

    if wedge.inner_r > 0.5 {
        for i in (0..=steps).rev() {
            let a = wedge.start_angle + (i as f32 / steps as f32) * span;
            let pt = point(
                px(wedge.cx + wedge.inner_r * a.cos()),
                px(wedge.cy + wedge.inner_r * a.sin()),
            );
            b.line_to(pt);
        }
    } else {
        b.line_to(point(px(wedge.cx), px(wedge.cy)));
    }

    b.close();
    if let Ok(path) = b.build() {
        window.paint_path(path, wedge.color);
    }
}

/// Bounding rectangle in logical pixels for a cartesian chart plot area.
#[derive(Clone, Copy)]
pub(crate) struct PlotRect {
    pub ox: f32,
    pub oy: f32,
    pub w: f32,
    pub h: f32,
}

/// Paint horizontal (and optionally vertical) reference gridlines across a plot rectangle.
pub(crate) fn paint_gridlines(
    window: &mut Window,
    rect: PlotRect,
    levels: usize,
    vertical: bool,
    color: Hsla,
) {
    let denom = levels.max(1) as f32;
    for i in 0..=levels {
        let fy = rect.oy + (i as f32 / denom) * rect.h;
        let mut gh = PathBuilder::stroke(px(1.0));
        gh.move_to(point(px(rect.ox), px(fy)));
        gh.line_to(point(px(rect.ox + rect.w), px(fy)));
        if let Ok(path) = gh.build() {
            window.paint_path(path, color);
        }

        if vertical {
            let fx = rect.ox + (i as f32 / denom) * rect.w;
            let mut gv = PathBuilder::stroke(px(1.0));
            gv.move_to(point(px(fx), px(rect.oy)));
            gv.line_to(point(px(fx), px(rect.oy + rect.h)));
            if let Ok(path) = gv.build() {
                window.paint_path(path, color.opacity(0.6));
            }
        }
    }
}

/// Subdivide a polyline using Catmull-Rom interpolation for `variant = "natural"` smooth curves.
pub(crate) fn smooth_catmull_rom(pts: &[(f32, f32)], min_y: f32, max_y: f32) -> Vec<(f32, f32)> {
    if pts.len() < 3 {
        return pts.to_vec();
    }
    let segs = 6usize;
    let mut out = Vec::with_capacity(pts.len() * segs);
    for i in 0..pts.len() - 1 {
        let p0 = pts[i.saturating_sub(1)];
        let p1 = pts[i];
        let p2 = pts[i + 1];
        let p3 = pts[(i + 2).min(pts.len() - 1)];
        if i == 0 {
            out.push(p1);
        }
        for s in 1..=segs {
            let t = s as f32 / segs as f32;
            let t2 = t * t;
            let t3 = t2 * t;
            let x = 0.5
                * ((2.0 * p1.0)
                    + (-p0.0 + p2.0) * t
                    + (2.0 * p0.0 - 5.0 * p1.0 + 4.0 * p2.0 - p3.0) * t2
                    + (-p0.0 + 3.0 * p1.0 - 3.0 * p2.0 + p3.0) * t3);
            let y = 0.5
                * ((2.0 * p1.1)
                    + (-p0.1 + p2.1) * t
                    + (2.0 * p0.1 - 5.0 * p1.1 + 4.0 * p2.1 - p3.1) * t2
                    + (-p0.1 + 3.0 * p1.1 - 3.0 * p2.1 + p3.1) * t3);
            out.push((x, y.clamp(min_y, max_y)));
        }
    }
    out
}
