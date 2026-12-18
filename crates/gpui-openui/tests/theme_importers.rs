use gpui_openui::{
    CATPPUCCIN_MOCHA_ZED_JSON, DesignSystemId, SHADCN_PAPER_CSS, SHADCN_ZINC_CSS,
    TOKYO_NIGHT_ZED_JSON, Theme, ThemeMode, ThemeParseError,
};

#[test]
fn shadcn_css_parses_hex_hsl_rgb_oklch_and_radius() {
    let css = r#"
    /* Tailwind v4 + shadcn/ui style theme */
    :root {
      --background: #F7F5F0;
      --foreground: rgb(20, 20, 19);
      --card: #FDFCFA;
      --primary: oklch(0.62 0.21 28);
      --primary-foreground: #FFFFFF;
      --muted: 40 20% 92%;
      --muted-foreground: hsl(40 5% 38%);
      --border: #DDD7C9;
      --destructive: oklch(0.577 0.245 27.325);
      --radius: 0.75rem;
      --chart-1: #C83E2B;
      --chart-2: hsl(214, 64%, 34%);
      --chart-3: rgb(185, 123, 24);
      --chart-4: oklch(0.49 0.10 155);
      --chart-5: #5B5F6B;
    }

    .dark {
      --background: oklch(0.145 0 0);
      --foreground: oklch(0.985 0 0);
      --card: 240 10% 8%;
      --primary: oklch(0.7 0.18 255);
      --border: 240 3.7% 20%;
      --radius: 0.25rem;
    }
    "#;

    let light = Theme::from_shadcn_css(css, false).expect("light shadcn css");
    assert_eq!(light.mode, ThemeMode::Light);
    assert!((light.bg_canvas.r - 0xF7 as f32 / 255.0).abs() < 0.01);
    assert!((light.radius_md - 12.0).abs() < 0.01);
    assert!(light.accent.r > 0.7 && light.accent.r <= 1.0);
    assert!(light.danger.r > 0.65);

    let dark = Theme::from_shadcn_css(css, true).expect("dark shadcn css");
    assert_eq!(dark.mode, ThemeMode::Dark);
    assert!(dark.bg_canvas.r < 0.15);
    assert!(dark.text_primary.r > 0.9);
    assert!((dark.radius_md - 4.0).abs() < 0.01);
    assert!(dark.accent.b > 0.7);
}

#[test]
fn shadcn_css_error_handling_on_empty_missing_or_invalid_color() {
    assert_eq!(
        Theme::from_shadcn_css("   ", false).unwrap_err(),
        ThemeParseError::EmptyInput
    );
    assert_eq!(
        Theme::from_shadcn_css("body { color: red; }", false).unwrap_err(),
        ThemeParseError::MissingBlock(":root")
    );
    let err = Theme::from_shadcn_css(":root { --primary: not-a-color; }", false).unwrap_err();
    assert!(matches!(err, ThemeParseError::InvalidColor { ref token, .. } if token == "--primary"));
}

#[test]
fn zed_theme_json_parses_official_themes_and_errors_cleanly() {
    let tokyo = Theme::from_zed_theme_json(TOKYO_NIGHT_ZED_JSON, Some("Tokyo Night"))
        .expect("Tokyo Night Zed JSON");
    assert_eq!(tokyo.name, "Tokyo Night");
    assert_eq!(tokyo.mode, ThemeMode::Dark);
    assert!((tokyo.bg_canvas.r - 0x1a as f32 / 255.0).abs() < 0.01);
    assert!((tokyo.accent.b - 0xf7 as f32 / 255.0).abs() < 0.01);

    let mocha = Theme::from_zed_theme_json(CATPPUCCIN_MOCHA_ZED_JSON, None)
        .expect("Catppuccin Mocha Zed JSON");
    assert_eq!(mocha.name, "Catppuccin Mocha");
    assert!((mocha.bg_canvas.b - 0x2e as f32 / 255.0).abs() < 0.01);

    assert_eq!(
        Theme::from_zed_theme_json("", None).unwrap_err(),
        ThemeParseError::EmptyInput
    );
    assert!(matches!(
        Theme::from_zed_theme_json("{ bad json", None).unwrap_err(),
        ThemeParseError::InvalidJson(_)
    ));
    assert_eq!(
        Theme::from_zed_theme_json(TOKYO_NIGHT_ZED_JSON, Some("NonExistent")).unwrap_err(),
        ThemeParseError::ThemeNotFound("NonExistent".into())
    );
}

#[test]
fn all_builtin_design_systems_load_with_distinct_tokens() {
    for &id in DesignSystemId::ALL {
        let t = Theme::preset(id);
        assert!(!t.name.is_empty());
        assert_eq!(DesignSystemId::parse(id.slug()), Some(id));
    }

    let paper = Theme::preset(DesignSystemId::ShadcnPaper);
    assert_eq!(paper.mode, ThemeMode::Light);
    assert!((paper.bg_canvas.r - 0xF7 as f32 / 255.0).abs() < 0.01);

    let term = Theme::preset(DesignSystemId::BloombergTerminal);
    assert_eq!(term.mode, ThemeMode::Dark);
    assert_eq!(term.radius_md, 2.0);
    assert!((term.accent.r - 1.0).abs() < 0.01);

    // Verify embedded shadcn CSS strings parse directly too.
    assert!(Theme::from_shadcn_css(SHADCN_ZINC_CSS, true).is_ok());
    assert!(Theme::from_shadcn_css(SHADCN_ZINC_CSS, false).is_ok());
    assert!(Theme::from_shadcn_css(SHADCN_PAPER_CSS, false).is_ok());
}

#[test]
fn shadcn_css_supports_tailwind_v4_layer_base_and_rejects_nan_colors() {
    let tw4 = r#"
@import "tailwindcss";
@layer base {
  :root {
    --background: #ffffff;
    --foreground: #09090b;
    --primary: oklch(0.55 0.19 255);
    --radius: 0.5rem;
  }
  .dark {
    --background: #09090b;
    --foreground: #fafafa;
    --primary: oklch(0.72 0.17 255);
  }
}
"#;
    let light = Theme::from_shadcn_css(tw4, false).expect("Tailwind v4 @layer base light");
    let dark = Theme::from_shadcn_css(tw4, true).expect("Tailwind v4 @layer base dark");
    assert_eq!(light.mode, ThemeMode::Light);
    assert_eq!(dark.mode, ThemeMode::Dark);
    assert!((light.radius_md - 8.0).abs() < 0.1);

    // Extreme finite inputs must NEVER produce NaN channels
    assert!(Theme::from_shadcn_css(":root { --primary: oklch(0.5 1e200 45); }", false).is_err());
    assert!(Theme::from_shadcn_css(":root { --primary: hsl(1e38turn 50% 50%); }", false).is_err());
}
