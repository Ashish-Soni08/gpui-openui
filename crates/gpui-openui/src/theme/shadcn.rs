use std::collections::HashMap;

use gpui::{Rgba, rgb};

use super::{
    Theme, ThemeMode, ThemeParseError, contrasting_text, mix_rgba, parse_hex_color, with_alpha,
};

pub(super) fn parse_shadcn_css(css: &str, dark: bool) -> Result<Theme, ThemeParseError> {
    if css.trim().is_empty() {
        return Err(ThemeParseError::EmptyInput);
    }

    let cleaned = strip_css_comments(css);
    let blocks = extract_css_blocks(&cleaned);
    if blocks.is_empty() {
        return Err(ThemeParseError::MissingBlock(":root"));
    }

    let mut tokens: HashMap<String, String> = HashMap::new();
    let mut found_root = false;
    let mut found_dark = false;

    for (selector, body) in &blocks {
        let is_root = selector
            .split(',')
            .any(|s| s.trim() == ":root" || s.trim() == "html");
        if is_root {
            found_root = true;
            collect_css_vars(body, &mut tokens);
        }
    }

    if dark {
        for (selector, body) in &blocks {
            let is_dark = selector.split(',').any(|s| {
                let st = s.trim();
                st == ".dark"
                    || st.ends_with(".dark")
                    || st.contains("[data-theme=\"dark\"]")
                    || st.contains("[data-theme='dark']")
            });
            if is_dark {
                found_dark = true;
                collect_css_vars(body, &mut tokens);
            }
        }
    }

    if !found_root && !(dark && found_dark) {
        return Err(ThemeParseError::MissingBlock(if dark {
            ".dark"
        } else {
            ":root"
        }));
    }

    let base = if dark { Theme::dark() } else { Theme::light() };
    let parse_opt = |name: &str| -> Result<Option<Rgba>, ThemeParseError> {
        match tokens.get(name) {
            Some(raw) => {
                parse_css_color(raw)
                    .map(Some)
                    .ok_or_else(|| ThemeParseError::InvalidColor {
                        token: name.to_string(),
                        value: raw.clone(),
                    })
            }
            None => Ok(None),
        }
    };

    let bg_canvas = parse_opt("--background")?.unwrap_or(base.bg_canvas);
    let text_primary = parse_opt("--foreground")?.unwrap_or(base.text_primary);
    let bg_surface = parse_opt("--card")?.unwrap_or_else(|| {
        if dark {
            mix_rgba(bg_canvas, text_primary, 0.04)
        } else {
            rgb(0xffffff)
        }
    });
    let card_fg = parse_opt("--card-foreground")?.unwrap_or(text_primary);
    let primary = parse_opt("--primary")?.unwrap_or(base.accent);
    let primary_fg =
        parse_opt("--primary-foreground")?.unwrap_or_else(|| contrasting_text(primary));
    let secondary =
        parse_opt("--secondary")?.unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.07));
    let muted = parse_opt("--muted")?.unwrap_or(secondary);
    let muted_fg =
        parse_opt("--muted-foreground")?.unwrap_or_else(|| mix_rgba(text_primary, bg_canvas, 0.48));
    let accent_token = parse_opt("--accent")?;
    let destructive = parse_opt("--destructive")?.unwrap_or(base.danger);
    let border = parse_opt("--border")?.unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.14));
    let ring = parse_opt("--ring")?.unwrap_or(primary);

    // Chart palette: read --chart-1 .. --chart-5, falling back gracefully to base chart palette.
    let mut chart_palette = base.chart_palette;
    for (idx, key) in [
        "--chart-1",
        "--chart-2",
        "--chart-3",
        "--chart-4",
        "--chart-5",
    ]
    .iter()
    .enumerate()
    {
        if let Some(c) = parse_opt(key)? {
            chart_palette[idx] = c;
        }
    }

    // Derive surfaces, hover/active states, and semantic accents cleanly from parsed tokens.
    let bg_elevated = if dark {
        mix_rgba(bg_surface, text_primary, 0.05)
    } else {
        mix_rgba(bg_surface, bg_canvas, 0.35)
    };
    let bg_subtle = muted;
    let bg_hover = accent_token.unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.09));
    let bg_active = mix_rgba(bg_hover, text_primary, 0.08);
    let bg_code = if dark {
        mix_rgba(bg_canvas, rgb(0x000000), 0.25)
    } else {
        mix_rgba(bg_subtle, bg_canvas, 0.45)
    };
    let border_strong = mix_rgba(border, text_primary, 0.16);
    let text_secondary = mix_rgba(card_fg, muted_fg, 0.55);

    let accent = primary;
    let accent_hover = if dark {
        mix_rgba(accent, rgb(0xffffff), 0.12)
    } else {
        mix_rgba(accent, rgb(0x000000), 0.12)
    };
    let soft_alpha = if dark { 0.16 } else { 0.12 };

    let (radius_sm, radius_md, radius_lg) =
        match tokens.get("--radius").and_then(|r| parse_radius_px(r)) {
            Some(r) => ((r * 0.65).max(0.0), r, (r * 1.25).max(r)),
            None => (base.radius_sm, base.radius_md, base.radius_lg),
        };

    Ok(Theme {
        name: if dark {
            "shadcn Dark".into()
        } else {
            "shadcn Light".into()
        },
        mode: if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        bg_canvas,
        bg_surface,
        bg_elevated,
        bg_subtle,
        bg_hover,
        bg_active,
        bg_code,
        border,
        border_strong,
        border_focus: ring,
        text_primary: card_fg,
        text_secondary,
        text_muted: muted_fg,
        text_on_accent: primary_fg,
        accent,
        accent_hover,
        accent_soft: with_alpha(accent, soft_alpha),
        success: base.success,
        success_soft: with_alpha(base.success, soft_alpha),
        warning: base.warning,
        warning_soft: with_alpha(base.warning, soft_alpha),
        danger: destructive,
        danger_soft: with_alpha(destructive, soft_alpha),
        info: base.info,
        info_soft: with_alpha(base.info, soft_alpha),
        font_mono: base.font_mono,
        radius_sm,
        radius_md,
        radius_lg,
        chart_palette,
    })
}

fn strip_css_comments(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let bytes = input.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(bytes.len());
        } else {
            let ch = input[i..].chars().next().unwrap_or(' ');
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn extract_css_blocks(css: &str) -> Vec<(String, String)> {
    fn extract_inner(css: &str, out: &mut Vec<(String, String)>, nesting: usize) {
        if nesting > 16 {
            return;
        }
        let mut selector = String::new();
        let mut chars = css.chars().peekable();
        let mut quote: Option<char> = None;
        while let Some(ch) = chars.next() {
            if let Some(q) = quote {
                selector.push(ch);
                if ch == '\\' {
                    if let Some(escaped) = chars.next() {
                        selector.push(escaped);
                    }
                } else if ch == q {
                    quote = None;
                }
                continue;
            }
            if ch == '\'' || ch == '"' {
                quote = Some(ch);
                selector.push(ch);
                continue;
            }
            if ch == ';' && selector.trim_start().starts_with('@') {
                // Top-level statement at-rule like `@import ...;` or `@layer base, utilities;`
                selector.clear();
                continue;
            }
            if ch == '{' {
                let mut depth = 1usize;
                let mut body = String::new();
                let mut inner_quote: Option<char> = None;
                while let Some(inner) = chars.next() {
                    if let Some(q) = inner_quote {
                        body.push(inner);
                        if inner == '\\' {
                            if let Some(escaped) = chars.next() {
                                body.push(escaped);
                            }
                        } else if inner == q {
                            inner_quote = None;
                        }
                        continue;
                    }
                    if inner == '\'' || inner == '"' {
                        inner_quote = Some(inner);
                        body.push(inner);
                    } else if inner == '{' {
                        depth += 1;
                        body.push(inner);
                    } else if inner == '}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                        body.push(inner);
                    } else {
                        body.push(inner);
                    }
                }
                let sel = selector.trim().to_string();
                if !sel.is_empty() {
                    if sel.starts_with('@') && body.contains('{') {
                        extract_inner(&body, out, nesting + 1);
                    } else {
                        out.push((sel, body));
                    }
                }
                selector.clear();
            } else if ch == '}' {
                selector.clear();
            } else {
                selector.push(ch);
            }
        }
    }
    let mut blocks = Vec::new();
    extract_inner(css, &mut blocks, 0);
    blocks
}

fn collect_css_vars(body: &str, out: &mut HashMap<String, String>) {
    for decl in body.split(';') {
        let trimmed = decl.trim();
        if let Some((k, v)) = trimmed.split_once(':') {
            let key = k.trim();
            let val = v.trim().trim_end_matches("!important").trim();
            if key.starts_with("--") && !val.is_empty() {
                out.insert(key.to_string(), val.to_string());
            }
        }
    }
}

fn parse_radius_px(raw: &str) -> Option<f32> {
    let s = raw.trim().to_ascii_lowercase();
    if s == "0" {
        return Some(0.0);
    }
    if let Some(num) = s.strip_suffix("rem") {
        let v: f32 = num.trim().parse().ok()?;
        return v.is_finite().then_some((v * 16.0).clamp(0.0, 32.0));
    }
    if let Some(num) = s.strip_suffix("px") {
        let v: f32 = num.trim().parse().ok()?;
        return v.is_finite().then_some(v.clamp(0.0, 32.0));
    }
    None
}

/// Parse any CSS color token supported by shadcn/ui themes:
/// - `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`
/// - `hsl(...)` / `hsla(...)` or bare shadcn HSL triplets (`240 5.9% 10%`)
/// - `rgb(...)` / `rgba(...)`
/// - CSS Color 4 `oklch(L C H [/ alpha])`
pub(crate) fn parse_css_color(raw: &str) -> Option<Rgba> {
    let s = raw.trim();
    if s.is_empty() {
        return None;
    }
    if s.starts_with('#') {
        return parse_hex_color(s);
    }
    let lower = s.to_ascii_lowercase();
    if let Some(inner) = strip_fn(&lower, "oklch") {
        return parse_oklch(inner);
    }
    if let Some(inner) = strip_fn(&lower, "hsla").or_else(|| strip_fn(&lower, "hsl")) {
        return parse_hsl_args(inner);
    }
    if let Some(inner) = strip_fn(&lower, "rgba").or_else(|| strip_fn(&lower, "rgb")) {
        return parse_rgb_args(inner);
    }
    // Bare shadcn v3 HSL triplet: e.g. `240 5.9% 10%` or `240 5.9% 10% / 0.8`
    if lower.contains('%') {
        return parse_hsl_args(&lower);
    }
    None
}

fn strip_fn<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(name)?.trim_start();
    rest.strip_prefix('(')?.strip_suffix(')').map(str::trim)
}

fn split_channels_and_alpha(inner: &str) -> (Vec<&str>, Option<&str>) {
    if let Some((lhs, rhs)) = inner.split_once('/') {
        let channels: Vec<&str> = lhs
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .collect();
        (channels, Some(rhs.trim()))
    } else {
        let parts: Vec<&str> = inner
            .split(|c: char| c.is_whitespace() || c == ',')
            .filter(|t| !t.is_empty())
            .collect();
        if parts.len() == 4 {
            (parts[0..3].to_vec(), Some(parts[3]))
        } else {
            (parts, None)
        }
    }
}

fn parse_alpha(raw: Option<&str>) -> Option<f32> {
    let Some(s) = raw else {
        return Some(1.0);
    };
    if let Some(pct) = s.strip_suffix('%') {
        let v: f32 = pct.trim().parse().ok()?;
        v.is_finite().then_some((v / 100.0).clamp(0.0, 1.0))
    } else {
        let v: f32 = s.trim().parse().ok()?;
        v.is_finite().then_some(v.clamp(0.0, 1.0))
    }
}

fn parse_angle_degrees(raw: &str) -> Option<f32> {
    let s = raw.trim();
    let deg = if let Some(n) = s.strip_suffix("deg") {
        n.trim().parse::<f32>().ok()?
    } else if let Some(n) = s.strip_suffix("turn") {
        n.trim().parse::<f32>().ok()? * 360.0
    } else if let Some(n) = s.strip_suffix("rad") {
        n.trim().parse::<f32>().ok()?.to_degrees()
    } else {
        s.parse::<f32>().ok()?
    };
    deg.is_finite().then_some(deg)
}

fn parse_percent_01(raw: &str) -> Option<f32> {
    let num = raw.trim().strip_suffix('%')?;
    let v: f32 = num.trim().parse().ok()?;
    v.is_finite().then_some((v / 100.0).clamp(0.0, 1.0))
}

fn parse_hsl_args(inner: &str) -> Option<Rgba> {
    let (ch, alpha_raw) = split_channels_and_alpha(inner);
    if ch.len() != 3 {
        return None;
    }
    let h = parse_angle_degrees(ch[0])?.rem_euclid(360.0);
    let s = parse_percent_01(ch[1])?;
    let l = parse_percent_01(ch[2])?;
    let a = parse_alpha(alpha_raw)?;
    let (r, g, b) = hsl_to_srgb(h, s, l);
    Some(Rgba { r, g, b, a })
}

fn hsl_to_srgb(h_deg: f32, s: f32, l: f32) -> (f32, f32, f32) {
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h_deg / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r1, g1, b1) = match h_deg {
        h if h < 60.0 => (c, x, 0.0),
        h if h < 120.0 => (x, c, 0.0),
        h if h < 180.0 => (0.0, c, x),
        h if h < 240.0 => (0.0, x, c),
        h if h < 300.0 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    (
        (r1 + m).clamp(0.0, 1.0),
        (g1 + m).clamp(0.0, 1.0),
        (b1 + m).clamp(0.0, 1.0),
    )
}

fn parse_rgb_args(inner: &str) -> Option<Rgba> {
    let (ch, alpha_raw) = split_channels_and_alpha(inner);
    if ch.len() != 3 {
        return None;
    }
    let parse_chan = |tok: &str| -> Option<f32> {
        if let Some(p) = tok.strip_suffix('%') {
            let v: f32 = p.trim().parse().ok()?;
            v.is_finite().then_some((v / 100.0).clamp(0.0, 1.0))
        } else {
            let v: f32 = tok.trim().parse().ok()?;
            v.is_finite().then_some((v / 255.0).clamp(0.0, 1.0))
        }
    };
    let r = parse_chan(ch[0])?;
    let g = parse_chan(ch[1])?;
    let b = parse_chan(ch[2])?;
    let a = parse_alpha(alpha_raw)?;
    Some(Rgba { r, g, b, a })
}

/// Pure-Rust CSS Color 4 `oklch(L C H [/ alpha])` -> sRGB `Rgba` conversion
/// using Björn Ottosson's Oklab -> LMS -> linear sRGB -> gamma sRGB matrices.
fn parse_oklch(inner: &str) -> Option<Rgba> {
    let (ch, alpha_raw) = split_channels_and_alpha(inner);
    if ch.len() != 3 {
        return None;
    }
    let l = if let Some(p) = ch[0].strip_suffix('%') {
        let v: f64 = p.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        (v / 100.0).clamp(0.0, 1.0)
    } else {
        let v: f64 = ch[0].trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        v.clamp(0.0, 1.0)
    };

    let c: f64 = if let Some(p) = ch[1].strip_suffix('%') {
        let v: f64 = p.trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        (v / 100.0 * 0.4).max(0.0)
    } else {
        let v: f64 = ch[1].trim().parse().ok()?;
        if !v.is_finite() {
            return None;
        }
        v.max(0.0)
    };

    let h_deg = if ch[2] == "none" {
        0.0
    } else {
        parse_angle_degrees(ch[2])? as f64
    };
    let alpha = parse_alpha(alpha_raw)?;

    let h_rad = h_deg.to_radians();
    let a_lab = c * h_rad.cos();
    let b_lab = c * h_rad.sin();

    let l_ = l + 0.396_337_777_4 * a_lab + 0.215_803_757_3 * b_lab;
    let m_ = l - 0.105_561_345_8 * a_lab - 0.063_854_172_8 * b_lab;
    let s_ = l - 0.089_484_177_5 * a_lab - 1.291_485_548_0 * b_lab;

    let l3 = l_ * l_ * l_;
    let m3 = m_ * m_ * m_;
    let s3 = s_ * s_ * s_;

    let r_lin = 4.076_741_662_1 * l3 - 3.307_711_591_3 * m3 + 0.230_969_929_2 * s3;
    let g_lin = -1.268_438_004_6 * l3 + 2.609_757_401_1 * m3 - 0.341_319_396_5 * s3;
    let b_lin = -0.004_196_086_3 * l3 - 0.703_418_614_7 * m3 + 1.707_614_701_0 * s3;
    if !r_lin.is_finite() || !g_lin.is_finite() || !b_lin.is_finite() {
        return None;
    }

    Some(Rgba {
        r: linear_to_srgb(r_lin) as f32,
        g: linear_to_srgb(g_lin) as f32,
        b: linear_to_srgb(b_lin) as f32,
        a: alpha,
    })
}

fn linear_to_srgb(x: f64) -> f64 {
    if !x.is_finite() {
        return 0.0;
    }
    let clamped = x.clamp(0.0, 1.0);
    if clamped <= 0.003_130_8 {
        12.92 * clamped
    } else {
        1.055 * clamped.powf(1.0 / 2.4) - 0.055
    }
}
