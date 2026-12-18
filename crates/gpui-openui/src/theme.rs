use gpui::{Hsla, Rgba, rgb, rgba};

/// Theme polarity for `gpui-openui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeMode {
    Dark,
    Light,
}

/// Complete visual design token palette for native GPUI rendering.
///
/// Designed for crisp contrast, hairline borders, calm neutral surfaces,
/// and legible data visualizations in both Light and Dark modes.
#[derive(Debug, Clone)]
pub struct Theme {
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
    // Typography
    pub font_mono: &'static str,
    // Chart series colors
    pub chart_palette: [Rgba; 5],
}

impl Theme {
    pub fn dark() -> Self {
        Self {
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

    pub fn chart_color(&self, index: usize) -> Hsla {
        self.chart_palette[index % self.chart_palette.len()].into()
    }
}
