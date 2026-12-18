use gpui::Rgba;
use serde_json::Value as JsonValue;

use super::{
    Theme, ThemeMode, ThemeParseError, contrasting_text, mix_rgba, parse_hex_color, with_alpha,
};

pub(super) fn parse_zed_theme_json(
    json: &str,
    theme_name: Option<&str>,
) -> Result<Theme, ThemeParseError> {
    if json.trim().is_empty() {
        return Err(ThemeParseError::EmptyInput);
    }

    let root: JsonValue =
        serde_json::from_str(json).map_err(|e| ThemeParseError::InvalidJson(e.to_string()))?;

    // Support both official Zed theme family JSON (`{ "themes": [...] }`) and single-theme objects.
    let entry: &JsonValue = if let Some(themes) = root.get("themes").and_then(JsonValue::as_array) {
        if themes.is_empty() {
            return Err(ThemeParseError::MissingToken("themes"));
        }
        if let Some(target) = theme_name {
            themes
                .iter()
                .find(|t| {
                    t.get("name")
                        .and_then(JsonValue::as_str)
                        .is_some_and(|n| n.eq_ignore_ascii_case(target))
                })
                .ok_or_else(|| ThemeParseError::ThemeNotFound(target.to_string()))?
        } else {
            &themes[0]
        }
    } else if root.get("style").is_some() {
        if let Some(target) = theme_name {
            let found = root
                .get("name")
                .and_then(JsonValue::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(target));
            if !found {
                return Err(ThemeParseError::ThemeNotFound(target.to_string()));
            }
        }
        &root
    } else {
        return Err(ThemeParseError::MissingToken("themes"));
    };

    let name = entry
        .get("name")
        .and_then(JsonValue::as_str)
        .unwrap_or("Zed Theme")
        .to_string();

    let is_light = entry
        .get("appearance")
        .and_then(JsonValue::as_str)
        .is_some_and(|a| a.eq_ignore_ascii_case("light"));
    let base = if is_light {
        Theme::light()
    } else {
        Theme::dark()
    };

    let style = entry
        .get("style")
        .and_then(JsonValue::as_object)
        .ok_or(ThemeParseError::MissingToken("style"))?;

    let get_color = |keys: &[&str]| -> Result<Option<Rgba>, ThemeParseError> {
        for key in keys {
            if let Some(val) = style.get(*key).and_then(JsonValue::as_str) {
                let parsed = parse_hex_color(val).ok_or_else(|| ThemeParseError::InvalidColor {
                    token: (*key).to_string(),
                    value: val.to_string(),
                })?;
                return Ok(Some(parsed));
            }
        }
        Ok(None)
    };

    let bg_canvas = get_color(&["background", "editor.background"])?.unwrap_or(base.bg_canvas);
    let bg_surface = get_color(&["surface.background", "panel.background"])?
        .unwrap_or_else(|| mix_rgba(bg_canvas, base.text_primary, 0.04));
    let bg_elevated = get_color(&["elevated_surface.background", "toolbar.background"])?
        .unwrap_or_else(|| mix_rgba(bg_surface, base.text_primary, 0.05));
    let bg_code = get_color(&["editor.background", "terminal.background"])?.unwrap_or(bg_canvas);

    let text_primary = get_color(&["text"])?.unwrap_or(base.text_primary);
    let text_muted = get_color(&["text.muted", "text.placeholder"])?
        .unwrap_or_else(|| mix_rgba(text_primary, bg_canvas, 0.45));
    let text_secondary = mix_rgba(text_primary, text_muted, 0.55);

    let border = get_color(&["border", "border.variant"])?
        .unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.14));
    let border_strong = get_color(&["border.focused", "border.selected"])?
        .unwrap_or_else(|| mix_rgba(border, text_primary, 0.16));

    let bg_subtle = get_color(&["element.background", "ghost_element.background"])?
        .filter(|c| c.a > 0.5)
        .unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.06));
    let bg_hover = get_color(&["element.hover", "ghost_element.hover"])?
        .filter(|c| c.a > 0.5)
        .unwrap_or_else(|| mix_rgba(bg_surface, text_primary, 0.1));
    let bg_active = get_color(&["element.selected", "element.active"])?
        .filter(|c| c.a > 0.5)
        .unwrap_or_else(|| mix_rgba(bg_hover, text_primary, 0.08));

    let accent = get_color(&[
        "accent",
        "text.accent",
        "terminal.ansi.blue",
        "border.focused",
    ])?
    .unwrap_or(base.accent);
    let accent_hover = if is_light {
        mix_rgba(accent, gpui::rgb(0x000000), 0.12)
    } else {
        mix_rgba(accent, gpui::rgb(0xffffff), 0.12)
    };
    let text_on_accent = contrasting_text(accent);

    let success =
        get_color(&["status.success", "created", "terminal.ansi.green"])?.unwrap_or(base.success);
    let warning =
        get_color(&["status.warning", "warning", "terminal.ansi.yellow"])?.unwrap_or(base.warning);
    let danger = get_color(&["status.error", "error", "conflict", "terminal.ansi.red"])?
        .unwrap_or(base.danger);
    let info =
        get_color(&["info", "terminal.ansi.cyan", "terminal.ansi.blue"])?.unwrap_or(base.info);

    let soft_alpha = if is_light { 0.13 } else { 0.16 };

    let c0 = get_color(&["terminal.ansi.blue", "accent"])?.unwrap_or(accent);
    let c1 = get_color(&["terminal.ansi.green"])?.unwrap_or(success);
    let c2 = get_color(&["terminal.ansi.yellow"])?.unwrap_or(warning);
    let c3 = get_color(&["terminal.ansi.magenta"])?.unwrap_or(base.chart_palette[3]);
    let c4 =
        get_color(&["terminal.ansi.cyan", "terminal.ansi.red"])?.unwrap_or(base.chart_palette[4]);

    Ok(Theme {
        name,
        mode: if is_light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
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
        border_focus: accent,
        text_primary,
        text_secondary,
        text_muted,
        text_on_accent,
        accent,
        accent_hover,
        accent_soft: with_alpha(accent, soft_alpha),
        success,
        success_soft: with_alpha(success, soft_alpha),
        warning,
        warning_soft: with_alpha(warning, soft_alpha),
        danger,
        danger_soft: with_alpha(danger, soft_alpha),
        info,
        info_soft: with_alpha(info, soft_alpha),
        font_mono: base.font_mono,
        radius_sm: base.radius_sm,
        radius_md: base.radius_md,
        radius_lg: base.radius_lg,
        chart_palette: [c0, c1, c2, c3, c4],
    })
}
