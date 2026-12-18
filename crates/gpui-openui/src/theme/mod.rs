mod presets;
mod shadcn;
mod zed;

use gpui::{Hsla, Rgba, rgb, rgba};
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use presets::{
    BLOOMBERG_TERMINAL_NAME, CATPPUCCIN_MOCHA_ZED_JSON, SHADCN_PAPER_CSS, SHADCN_ZINC_CSS,
    TOKYO_NIGHT_ZED_JSON,
};

/// Theme polarity for `gpui-openui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Built-in hot-swappable design system presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DesignSystemId {
    ShadcnZincDark,
    ShadcnZincLight,
    ShadcnPaper,
    TokyoNight,
    CatppuccinMocha,
    BloombergTerminal,
}

impl DesignSystemId {
    /// Five distinct showcase design systems shown in the 1-click switcher bar.
    pub const SHOWCASE: &'static [DesignSystemId] = &[
        DesignSystemId::ShadcnZincDark,
        DesignSystemId::ShadcnPaper,
        DesignSystemId::TokyoNight,
        DesignSystemId::CatppuccinMocha,
        DesignSystemId::BloombergTerminal,
    ];

    /// All 6 built-in presets including Zinc Light.
    pub const ALL: &'static [DesignSystemId] = &[
        DesignSystemId::ShadcnZincDark,
        DesignSystemId::ShadcnZincLight,
        DesignSystemId::ShadcnPaper,
        DesignSystemId::TokyoNight,
        DesignSystemId::CatppuccinMocha,
        DesignSystemId::BloombergTerminal,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            DesignSystemId::ShadcnZincDark => "zinc",
            DesignSystemId::ShadcnZincLight => "zinc-light",
            DesignSystemId::ShadcnPaper => "paper",
            DesignSystemId::TokyoNight => "tokyo",
            DesignSystemId::CatppuccinMocha => "catppuccin",
            DesignSystemId::BloombergTerminal => "terminal",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            DesignSystemId::ShadcnZincDark => "Zinc",
            DesignSystemId::ShadcnZincLight => "Zinc Light",
            DesignSystemId::ShadcnPaper => "Paper",
            DesignSystemId::TokyoNight => "Tokyo Night",
            DesignSystemId::CatppuccinMocha => "Catppuccin",
            DesignSystemId::BloombergTerminal => "Terminal",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "zinc" | "zinc-dark" | "shadcn" | "shadcn-dark" | "dark" => {
                Some(DesignSystemId::ShadcnZincDark)
            }
            "zinc-light" | "shadcn-light" | "light" => Some(DesignSystemId::ShadcnZincLight),
            "paper" | "swiss" | "swiss-paper" | "editorial" => Some(DesignSystemId::ShadcnPaper),
            "tokyo" | "tokyo-night" | "tokyonight" => Some(DesignSystemId::TokyoNight),
            "catppuccin" | "catppuccin-mocha" | "mocha" => Some(DesignSystemId::CatppuccinMocha),
            "terminal" | "bloomberg" | "bloomberg-terminal" => {
                Some(DesignSystemId::BloombergTerminal)
            }
            _ => None,
        }
    }
}

/// Errors returned by `Theme::from_shadcn_css` and `Theme::from_zed_theme_json`.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ThemeParseError {
    #[error("theme input is empty")]
    EmptyInput,
    #[error("missing expected CSS selector block `{0}`")]
    MissingBlock(&'static str),
    #[error("invalid color for token `{token}`: `{value}`")]
    InvalidColor { token: String, value: String },
    #[error("invalid theme JSON: {0}")]
    InvalidJson(String),
    #[error("theme `{0}` not found in Zed theme family")]
    ThemeNotFound(String),
    #[error("missing required theme token `{0}`")]
    MissingToken(&'static str),
}

/// Complete visual design token palette for native GPUI rendering.
///
/// Supports direct construction, `Theme::preset(DesignSystemId)`, standard shadcn/ui CSS import
/// (`Theme::from_shadcn_css`), and official Zed GPUI theme JSON import
/// (`Theme::from_zed_theme_json`).
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub mode: ThemeMode,
    // Surfaces
    pub bg_canvas: Rgba,
    pub bg_surface: Rgba,
    pub bg_elevated: Rgba,
    pub bg_subtle: Rgba,
    pub bg_hover: Rgba,
    pub bg_active: Rgba,
    pub bg_code: Rgba,
    // Borders
    pub border: Rgba,
    pub border_strong: Rgba,
    pub border_focus: Rgba,
    // Text
    pub text_primary: Rgba,
    pub text_secondary: Rgba,
    pub text_muted: Rgba,
    pub text_on_accent: Rgba,
    // Accents & semantic states
    pub accent: Rgba,
    pub accent_hover: Rgba,
    pub accent_soft: Rgba,
    pub success: Rgba,
    pub success_soft: Rgba,
    pub warning: Rgba,
    pub warning_soft: Rgba,
    pub danger: Rgba,
    pub danger_soft: Rgba,
    pub info: Rgba,
    pub info_soft: Rgba,
    // Typography & geometry
    pub font_mono: &'static str,
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    // Chart series colors
    pub chart_palette: [Rgba; 5],
}

impl Theme {
    pub fn dark() -> Self {
        Self {
            name: "Zinc Dark".into(),
            mode: ThemeMode::Dark,
            bg_canvas: rgb(0x0b0d12),
            bg_surface: rgb(0x11141c),
            bg_elevated: rgb(0x171b26),
            bg_subtle: rgb(0x1c212e),
            bg_hover: rgb(0x232938),
            bg_active: rgb(0x2b3346),
            bg_code: rgb(0x0d1017),
            border: rgb(0x232938),
            border_strong: rgb(0x333c52),
            border_focus: rgb(0x3b82f6),
            text_primary: rgb(0xf1f5f9),
            text_secondary: rgb(0xa3b1c6),
            text_muted: rgb(0x6b7890),
            text_on_accent: rgb(0xffffff),
            accent: rgb(0x3b82f6),
            accent_hover: rgb(0x2563eb),
            accent_soft: rgba(0x3b82f624),
            success: rgb(0x22c55e),
            success_soft: rgba(0x22c55e22),
            warning: rgb(0xf59e0b),
            warning_soft: rgba(0xf59e0b22),
            danger: rgb(0xef4444),
            danger_soft: rgba(0xef444422),
            info: rgb(0x38bdf8),
            info_soft: rgba(0x38bdf822),
            font_mono: "JetBrains Mono",
            radius_sm: 6.0,
            radius_md: 8.0,
            radius_lg: 10.0,
            chart_palette: [
                rgb(0x3b82f6),
                rgb(0x10b981),
                rgb(0xf59e0b),
                rgb(0x8b5cf6),
                rgb(0xec4899),
            ],
        }
    }

    pub fn light() -> Self {
        Self {
            name: "Zinc Light".into(),
            mode: ThemeMode::Light,
            bg_canvas: rgb(0xf6f7f9),
            bg_surface: rgb(0xffffff),
            bg_elevated: rgb(0xfcfcfd),
            bg_subtle: rgb(0xf0f2f6),
            bg_hover: rgb(0xe7ebf2),
            bg_active: rgb(0xdbe2ee),
            bg_code: rgb(0xf3f5f8),
            border: rgb(0xe2e6ee),
            border_strong: rgb(0xcbd3e1),
            border_focus: rgb(0x2563eb),
            text_primary: rgb(0x0f172a),
            text_secondary: rgb(0x475569),
            text_muted: rgb(0x64748b),
            text_on_accent: rgb(0xffffff),
            accent: rgb(0x2563eb),
            accent_hover: rgb(0x1d4ed8),
            accent_soft: rgba(0x2563eb18),
            success: rgb(0x16a34a),
            success_soft: rgba(0x16a34a1a),
            warning: rgb(0xd97706),
            warning_soft: rgba(0xd977061a),
            danger: rgb(0xdc2626),
            danger_soft: rgba(0xdc26261a),
            info: rgb(0x0284c7),
            info_soft: rgba(0x0284c718),
            font_mono: "JetBrains Mono",
            radius_sm: 6.0,
            radius_md: 8.0,
            radius_lg: 10.0,
            chart_palette: [
                rgb(0x2563eb),
                rgb(0x059669),
                rgb(0xd97706),
                rgb(0x7c3aed),
                rgb(0xdb2777),
            ],
        }
    }

    pub fn from_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self::dark(),
            ThemeMode::Light => Self::light(),
        }
    }

    /// Construct one of the built-in hot-swappable design systems.
    pub fn preset(id: DesignSystemId) -> Self {
        presets::build_preset(id)
    }

    /// Parse standard `ui.shadcn.com/themes` CSS custom properties (`:root` / `.dark`) supporting
    /// hex, bare HSL triplets, `hsl(...)`, `rgb(...)`, CSS Color 4 `oklch(...)`, and `--radius`.
    pub fn from_shadcn_css(css: &str, dark: bool) -> Result<Self, ThemeParseError> {
        shadcn::parse_shadcn_css(css, dark)
    }

    /// Parse an official Zed GPUI theme JSON file (`themes[].{name, appearance, style}`).
    pub fn from_zed_theme_json(
        json: &str,
        theme_name: Option<&str>,
    ) -> Result<Self, ThemeParseError> {
        zed::parse_zed_theme_json(json, theme_name)
    }

    pub fn chart_color(&self, index: usize) -> Hsla {
        self.chart_palette[index % self.chart_palette.len()].into()
    }
}

/// Linearly blend two `Rgba` colors (`t = 0.0` -> `a`, `t = 1.0` -> `b`).
pub(crate) fn mix_rgba(a: Rgba, b: Rgba, t: f32) -> Rgba {
    let f = t.clamp(0.0, 1.0);
    Rgba {
        r: a.r + (b.r - a.r) * f,
        g: a.g + (b.g - a.g) * f,
        b: a.b + (b.b - a.b) * f,
        a: a.a + (b.a - a.a) * f,
    }
}

/// Return a translucent tint of `c` with the given alpha channel (`0.0..=1.0`).
pub(crate) fn with_alpha(c: Rgba, alpha: f32) -> Rgba {
    Rgba {
        r: c.r,
        g: c.g,
        b: c.b,
        a: alpha.clamp(0.0, 1.0),
    }
}

/// Compute perceived sRGB relative luminance (`0.0` black .. `1.0` white).
pub(crate) fn luminance(c: Rgba) -> f32 {
    0.2126 * c.r + 0.7152 * c.g + 0.0722 * c.b
}

/// Pick crisp contrasting foreground text (near-white or near-black) over `bg`.
pub(crate) fn contrasting_text(bg: Rgba) -> Rgba {
    if luminance(bg) > 0.56 {
        rgb(0x09090b)
    } else {
        rgb(0xffffff)
    }
}

/// Parse `#rgb`, `#rgba`, `#rrggbb`, or `#rrggbbaa` hex color strings into `Rgba`.
pub(crate) fn parse_hex_color(raw: &str) -> Option<Rgba> {
    let s = raw.trim().strip_prefix('#')?;
    if !s.is_ascii() || !s.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let parse_byte = |h: &str| u8::from_str_radix(h, 16).ok();
    match s.len() {
        3 => {
            let r = parse_byte(&s[0..1])? * 17;
            let g = parse_byte(&s[1..2])? * 17;
            let b = parse_byte(&s[2..3])? * 17;
            Some(Rgba {
                r: r as f32 / 255.0,
                g: g as f32 / 255.0,
                b: b as f32 / 255.0,
                a: 1.0,
            })
        }
        4 => {
            let r = parse_byte(&s[0..1])? * 17;
            let g = parse_byte(&s[1..2])? * 17;
            let b = parse_byte(&s[2..3])? * 17;
            let a = parse_byte(&s[3..4])? * 17;
            Some(Rgba {
                r: r as f32 / 255.0,
                g: g as f32 / 255.0,
                b: b as f32 / 255.0,
                a: a as f32 / 255.0,
            })
        }
        6 => {
            let r = parse_byte(&s[0..2])?;
            let g = parse_byte(&s[2..4])?;
            let b = parse_byte(&s[4..6])?;
            Some(Rgba {
                r: r as f32 / 255.0,
                g: g as f32 / 255.0,
                b: b as f32 / 255.0,
                a: 1.0,
            })
        }
        8 => {
            let r = parse_byte(&s[0..2])?;
            let g = parse_byte(&s[2..4])?;
            let b = parse_byte(&s[4..6])?;
            let a = parse_byte(&s[6..8])?;
            Some(Rgba {
                r: r as f32 / 255.0,
                g: g as f32 / 255.0,
                b: b as f32 / 255.0,
                a: a as f32 / 255.0,
            })
        }
        _ => None,
    }
}
