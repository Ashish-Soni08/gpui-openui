use gpui::{rgb, rgba};

use super::{DesignSystemId, Theme, ThemeMode};

pub const BLOOMBERG_TERMINAL_NAME: &str = "Bloomberg Terminal";

/// Authentic `ui.shadcn.com/themes` Zinc CSS custom properties (`:root` + `.dark`).
pub const SHADCN_ZINC_CSS: &str = r#"
:root {
  --background: 0 0% 98%;
  --foreground: 240 10% 3.9%;
  --card: 0 0% 100%;
  --card-foreground: 240 10% 3.9%;
  --primary: 221.2 83.2% 53.3%;
  --primary-foreground: 210 40% 98%;
  --secondary: 240 4.8% 95.9%;
  --muted: 240 4.8% 95.9%;
  --muted-foreground: 240 3.8% 46.1%;
  --accent: 240 4.8% 93%;
  --destructive: 0 84.2% 50.2%;
  --border: 240 5.9% 89%;
  --ring: 221.2 83.2% 53.3%;
  --radius: 0.5rem;
  --chart-1: 221.2 83.2% 53.3%;
  --chart-2: 160 84% 39%;
  --chart-3: 32 95% 44%;
  --chart-4: 263 70% 50%;
  --chart-5: 330 81% 50%;
}

.dark {
  --background: 224 24% 6%;
  --foreground: 210 40% 96%;
  --card: 224 24% 9%;
  --card-foreground: 210 40% 96%;
  --primary: 217.2 91.2% 59.8%;
  --primary-foreground: 0 0% 100%;
  --secondary: 222 22% 14%;
  --muted: 222 22% 14%;
  --muted-foreground: 215 18% 58%;
  --accent: 222 22% 18%;
  --destructive: 0 84% 60%;
  --border: 222 22% 18%;
  --ring: 217.2 91.2% 59.8%;
  --radius: 0.5rem;
  --chart-1: 217.2 91.2% 59.8%;
  --chart-2: 160 84% 44%;
  --chart-3: 38 92% 50%;
  --chart-4: 258 90% 66%;
  --chart-5: 330 81% 60%;
}
"#;

/// Warm Swiss Editorial alabaster paper theme expressed in standard shadcn CSS tokens.
pub const SHADCN_PAPER_CSS: &str = r#"
:root {
  --background: #F7F5F0;
  --foreground: #141413;
  --card: #FDFCFA;
  --card-foreground: #141413;
  --primary: #C83E2B;
  --primary-foreground: #FDFCFA;
  --secondary: #EFECE4;
  --muted: #EFECE4;
  --muted-foreground: #5E5C56;
  --accent: #E6E1D6;
  --destructive: #B91C1C;
  --border: #DDD7C9;
  --ring: #C83E2B;
  --radius: 0.3rem;
  --chart-1: #C83E2B;
  --chart-2: #1F4E8C;
  --chart-3: #B97B18;
  --chart-4: #256D4A;
  --chart-5: #5B5F6B;
}
"#;

/// Official Tokyo Night Zed GPUI theme JSON.
pub const TOKYO_NIGHT_ZED_JSON: &str = r##"{
  "name": "Tokyo Night",
  "author": "Enkia",
  "themes": [
    {
      "name": "Tokyo Night",
      "appearance": "dark",
      "style": {
        "background": "#1a1b26",
        "surface.background": "#16161e",
        "elevated_surface.background": "#24283b",
        "editor.background": "#16161e",
        "element.background": "#24283b",
        "element.hover": "#292e42",
        "element.selected": "#33467c",
        "border": "#292e42",
        "border.focused": "#7aa2f7",
        "text": "#c0caf5",
        "text.muted": "#737aa2",
        "accent": "#7aa2f7",
        "status.success": "#9ece6a",
        "status.warning": "#e0af68",
        "status.error": "#f7768e",
        "info": "#7dcfff",
        "terminal.ansi.blue": "#7aa2f7",
        "terminal.ansi.green": "#9ece6a",
        "terminal.ansi.yellow": "#e0af68",
        "terminal.ansi.magenta": "#bb9af7",
        "terminal.ansi.cyan": "#7dcfff",
        "terminal.ansi.red": "#f7768e"
      }
    }
  ]
}"##;

/// Official Catppuccin Mocha Zed GPUI theme JSON.
pub const CATPPUCCIN_MOCHA_ZED_JSON: &str = r##"{
  "name": "Catppuccin",
  "author": "Catppuccin",
  "themes": [
    {
      "name": "Catppuccin Mocha",
      "appearance": "dark",
      "style": {
        "background": "#1e1e2e",
        "surface.background": "#181825",
        "elevated_surface.background": "#313244",
        "editor.background": "#11111b",
        "element.background": "#313244",
        "element.hover": "#45475a",
        "element.selected": "#585b70",
        "border": "#313244",
        "border.focused": "#cba6f7",
        "text": "#cdd6f4",
        "text.muted": "#9399b2",
        "accent": "#cba6f7",
        "status.success": "#a6e3a1",
        "status.warning": "#f9e2af",
        "status.error": "#f38ba8",
        "info": "#89dceb",
        "terminal.ansi.blue": "#89b4fa",
        "terminal.ansi.green": "#a6e3a1",
        "terminal.ansi.yellow": "#f9e2af",
        "terminal.ansi.magenta": "#cba6f7",
        "terminal.ansi.cyan": "#94e2d5",
        "terminal.ansi.red": "#f38ba8"
      }
    }
  ]
}"##;

pub(super) fn build_preset(id: DesignSystemId) -> Theme {
    use std::sync::OnceLock;
    static ZINC_DARK: OnceLock<Theme> = OnceLock::new();
    static ZINC_LIGHT: OnceLock<Theme> = OnceLock::new();
    static PAPER: OnceLock<Theme> = OnceLock::new();
    static TOKYO: OnceLock<Theme> = OnceLock::new();
    static CATPPUCCIN: OnceLock<Theme> = OnceLock::new();
    static TERMINAL: OnceLock<Theme> = OnceLock::new();

    let cell = match id {
        DesignSystemId::ShadcnZincDark => &ZINC_DARK,
        DesignSystemId::ShadcnZincLight => &ZINC_LIGHT,
        DesignSystemId::ShadcnPaper => &PAPER,
        DesignSystemId::TokyoNight => &TOKYO,
        DesignSystemId::CatppuccinMocha => &CATPPUCCIN,
        DesignSystemId::BloombergTerminal => &TERMINAL,
    };
    cell.get_or_init(|| build_preset_uncached(id)).clone()
}

fn build_preset_uncached(id: DesignSystemId) -> Theme {
    match id {
        DesignSystemId::ShadcnZincDark => {
            let mut t =
                Theme::from_shadcn_css(SHADCN_ZINC_CSS, true).unwrap_or_else(|_| Theme::dark());
            t.name = "Zinc Dark".into();
            t
        }
        DesignSystemId::ShadcnZincLight => {
            let mut t =
                Theme::from_shadcn_css(SHADCN_ZINC_CSS, false).unwrap_or_else(|_| Theme::light());
            t.name = "Zinc Light".into();
            t
        }
        DesignSystemId::ShadcnPaper => {
            let mut t =
                Theme::from_shadcn_css(SHADCN_PAPER_CSS, false).unwrap_or_else(|_| Theme::light());
            t.name = "Swiss Paper".into();
            t.success = rgb(0x256d4a);
            t.success_soft = rgba(0x256d4a1c);
            t.warning = rgb(0xb97b18);
            t.warning_soft = rgba(0xb97b181c);
            t.info = rgb(0x1f4e8c);
            t.info_soft = rgba(0x1f4e8c18);
            t
        }
        DesignSystemId::TokyoNight => {
            Theme::from_zed_theme_json(TOKYO_NIGHT_ZED_JSON, Some("Tokyo Night"))
                .unwrap_or_else(|_| Theme::dark())
        }
        DesignSystemId::CatppuccinMocha => {
            Theme::from_zed_theme_json(CATPPUCCIN_MOCHA_ZED_JSON, Some("Catppuccin Mocha"))
                .unwrap_or_else(|_| Theme::dark())
        }
        DesignSystemId::BloombergTerminal => Theme {
            name: BLOOMBERG_TERMINAL_NAME.into(),
            mode: ThemeMode::Dark,
            bg_canvas: rgb(0x090b0e),
            bg_surface: rgb(0x0f1318),
            bg_elevated: rgb(0x151b23),
            bg_subtle: rgb(0x12171e),
            bg_hover: rgb(0x1b232e),
            bg_active: rgb(0x232d3b),
            bg_code: rgb(0x07090b),
            border: rgb(0x222b38),
            border_strong: rgb(0x364356),
            border_focus: rgb(0xff9f1c),
            text_primary: rgb(0xedf2f7),
            text_secondary: rgb(0xa9b7c8),
            text_muted: rgb(0x6e7f94),
            text_on_accent: rgb(0x090b0e),
            accent: rgb(0xff9f1c),
            accent_hover: rgb(0xffb44c),
            accent_soft: rgba(0xff9f1c24),
            success: rgb(0x00d084),
            success_soft: rgba(0x00d08420),
            warning: rgb(0xffb703),
            warning_soft: rgba(0xffb70322),
            danger: rgb(0xff4757),
            danger_soft: rgba(0xff475722),
            info: rgb(0x38bdf8),
            info_soft: rgba(0x38bdf820),
            font_mono: "JetBrains Mono",
            radius_sm: 2.0,
            radius_md: 2.0,
            radius_lg: 3.0,
            chart_palette: [
                rgb(0xff9f1c),
                rgb(0x00d084),
                rgb(0x38bdf8),
                rgb(0xff4757),
                rgb(0xc084fc),
            ],
        },
    }
}
