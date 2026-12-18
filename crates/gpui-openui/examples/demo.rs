mod common;

use gpui::{
    Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Render, SharedString, Window, div,
    prelude::*, px,
};
use gpui_openui::{
    DEMO_PRESETS, OpenUIRenderer, PromptOptions, SseClientConfig, StreamSpeed, Theme, ThemeMode,
    stream_chat_completion, stream_demo_program,
};

use common::{
    ExampleCliArgs, InspectorConfig, StreamController, launch_example_window,
    render_streaming_inspector,
};

struct DemoApp {
    renderer: Entity<OpenUIRenderer>,
    streams: StreamController,
    theme_mode: ThemeMode,
    preset_idx: usize,
    inspector_open: bool,
    speed: StreamSpeed,
    provider: Option<SseClientConfig>,
    prompt_text: String,
    status_banner: Option<String>,
    focus_handle: FocusHandle,
}

impl DemoApp {
    fn new(cli: ExampleCliArgs, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::from_mode(cli.theme_mode);
        let renderer = cx.new(|cx| OpenUIRenderer::with_builtins(theme, cx));
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let mut app = Self {
            renderer,
            streams: StreamController::new(),
            theme_mode: cli.theme_mode,
            preset_idx: cli.preset_idx,
            inspector_open: cli.inspector_open,
            speed: cli.speed,
            provider: SseClientConfig::from_env(),
            prompt_text: String::new(),
            status_banner: None,
            focus_handle,
        };

        app.start_preset(cli.preset_idx, cx);
        app
    }

    fn theme(&self) -> Theme {
        Theme::from_mode(self.theme_mode)
    }

    fn start_preset(&mut self, idx: usize, cx: &mut Context<Self>) {
        self.preset_idx = idx % DEMO_PRESETS.len();
        self.status_banner = None;
        let preset = DEMO_PRESETS[self.preset_idx];
        let rx = stream_demo_program(preset.source, self.speed);
        self.streams.consume(
            self.renderer.clone(),
            rx,
            |app, err| app.status_banner = Some(err),
            cx,
        );
    }

    fn submit_prompt(&mut self, cx: &mut Context<Self>) {
        let prompt = self.prompt_text.trim().to_string();
        if prompt.is_empty() {
            return;
        }
        self.prompt_text.clear();

        if let Some(cfg) = self.provider.clone() {
            let system_prompt = self
                .renderer
                .read(cx)
                .registry()
                .generate_system_prompt(&PromptOptions::default());
            self.status_banner = Some(format!(
                "Streaming live from {} ({})…",
                cfg.provider.display_name(),
                cfg.model
            ));
            let rx = stream_chat_completion(cfg, system_prompt, prompt);
            self.streams.consume(
                self.renderer.clone(),
                rx,
                |app, err| app.status_banner = Some(err),
                cx,
            );
        } else {
            let lower = prompt.to_lowercase();
            let source = if lower.contains("incident")
                || lower.contains("outage")
                || lower.contains("triage")
            {
                self.preset_idx = 1;
                DEMO_PRESETS[1].source.to_string()
            } else if lower.contains("filter") || lower.contains("service") || lower.contains("tab")
            {
                self.preset_idx = 2;
                DEMO_PRESETS[2].source.to_string()
            } else if lower.contains("form") || lower.contains("quota") || lower.contains("pricing")
            {
                self.preset_idx = 3;
                DEMO_PRESETS[3].source.to_string()
            } else if lower.contains("revenue")
                || lower.contains("chart")
                || lower.contains("dashboard")
            {
                self.preset_idx = 0;
                DEMO_PRESETS[0].source.to_string()
            } else {
                // Use JSON string serialization so backslashes, quotes, and newlines are escaped safely.
                let title_lit = serde_json::to_string(&format!("Generated View: {prompt}"))
                    .unwrap_or_else(|_| "\"Generated View\"".into());
                let confirm_lit =
                    serde_json::to_string(&format!("Confirmed generated view for: {prompt}"))
                        .unwrap_or_else(|_| "\"Confirmed generated view\"".into());
                format!(
                    r#"root = Stack([hero, metrics, chartCard, actions], "col", "m")
$confirmed = false
hero = Card([CardHeader({title_lit}, "Zero-key Demo Streamer · Set THESYS_API_KEY, NEBIUS_API_KEY, or OPENAI_API_KEY for live LLM generation", Badge($confirmed ? "Confirmed" : "Demo Stream", $confirmed ? "success" : "accent"))], "default", "col", "s")
metrics = Row([Stat("Parse Latency", "0.14 ms", "Incremental AST", "up"), Stat("Components", "82/82", "Native GPUI", "up"), Stat("Frame Budget", "8.3 ms", "120fps target", "neutral")], "m")
chartCard = Card([CardHeader("Streaming Throughput Comparison", "Tokens parsed per millisecond across payload sizes"), BarChart(["100 tok", "250 tok", "500 tok", "1k tok"], [Series("gpui-openui (rs)", [92, 95, 97, 98])], "grouped", "Stream Size", "Efficiency %", 150)], "default", "col", "m")
actions = Buttons([Button("Confirm Layout", Action([@Set($confirmed, true), @ToAssistant({confirm_lit})]), "primary"), Button("Reset", @Reset($confirmed), "secondary")], "row")
"#
                )
            };
            self.status_banner = Some(
                "Zero-key Demo Streamer active (set THESYS_API_KEY, NEBIUS_API_KEY, or OPENAI_API_KEY for live LLM SSE)".into(),
            );
            let rx = stream_demo_program(&source, self.speed);
            self.streams.consume(
                self.renderer.clone(),
                rx,
                |app, err| app.status_banner = Some(err),
                cx,
            );
        }
    }

    fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.theme_mode = match self.theme_mode {
            ThemeMode::Dark => ThemeMode::Light,
            ThemeMode::Light => ThemeMode::Dark,
        };
        let next = self.theme();
        self.renderer.update(cx, |r, cx| r.set_theme(next, cx));
        cx.notify();
    }

    fn cycle_speed(&mut self, cx: &mut Context<Self>) {
        self.speed = match self.speed {
            StreamSpeed::Normal => StreamSpeed::Fast,
            StreamSpeed::Fast => StreamSpeed::Instant,
            StreamSpeed::Instant => StreamSpeed::Slow,
            StreamSpeed::Slow => StreamSpeed::Normal,
        };
        cx.notify();
    }

    fn handle_key_down(
        &mut self,
        event: &KeyDownEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let key = event.keystroke.key.as_str();
        match key {
            "enter" => {
                self.submit_prompt(cx);
                cx.notify();
            }
            "backspace" => {
                self.prompt_text.pop();
                cx.notify();
            }
            "escape" => {
                self.prompt_text.clear();
                cx.notify();
            }
            "space" => {
                self.prompt_text.push(' ');
                cx.notify();
            }
            _ => {
                if let Some(ch) = &event.keystroke.key_char
                    && !event.keystroke.modifiers.control
                    && !event.keystroke.modifiers.platform
                    && !ch.chars().any(|c| c.is_control())
                {
                    self.prompt_text.push_str(ch);
                    cx.notify();
                }
            }
        }
    }
}

impl Render for DemoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();

        let mut preset_tabs = div()
            .flex()
            .flex_row()
            .items_center()
            .gap(px(4.0))
            .p(px(3.0))
            .rounded(px(8.0))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border);

        for (idx, preset) in DEMO_PRESETS.iter().enumerate() {
            let active = idx == self.preset_idx;
            preset_tabs = preset_tabs.child(
                div()
                    .id(SharedString::from(format!("preset-btn-{}", preset.id)))
                    .cursor_pointer()
                    .px(px(10.0))
                    .py(px(5.0))
                    .rounded(px(6.0))
                    .text_size(px(12.0))
                    .font_weight(FontWeight::MEDIUM)
                    .when(active, |s| {
                        s.bg(t.bg_surface)
                            .text_color(t.text_primary)
                            .border_1()
                            .border_color(t.border_strong)
                    })
                    .when(!active, |s| {
                        s.text_color(t.text_secondary)
                            .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                    })
                    .on_click(cx.listener(move |app, _ev, _window, cx| {
                        app.start_preset(idx, cx);
                    }))
                    .child(preset.title),
            );
        }

        let top_bar = div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(54.0))
            .px(px(16.0))
            .items_center()
            .justify_between()
            .gap(px(12.0))
            .bg(t.bg_surface)
            .border_b_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(9.0))
                    .child(
                        div()
                            .w(px(24.0))
                            .h(px(24.0))
                            .rounded(px(6.0))
                            .bg(t.accent)
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::BOLD)
                            .text_color(t.text_on_accent)
                            .child("G"),
                    )
                    .child(
                        div()
                            .text_size(px(14.0))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child("gpui-openui"),
                    )
                    .child(
                        div()
                            .px(px(7.0))
                            .py(px(2.0))
                            .rounded(px(999.0))
                            .bg(t.bg_subtle)
                            .text_size(px(10.5))
                            .font_family(t.font_mono)
                            .text_color(t.text_secondary)
                            .child("OpenUI 1.0"),
                    ),
            )
            .child(preset_tabs)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(6.0))
                    .child(
                        div()
                            .id("replay-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.bg_hover))
                            .on_click(cx.listener(|app, _ev, _window, cx| {
                                let idx = app.preset_idx;
                                app.start_preset(idx, cx);
                            }))
                            .child("Replay"),
                    )
                    .child(
                        div()
                            .id("speed-btn")
                            .cursor_pointer()
                            .px(px(9.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .font_family(t.font_mono)
                            .text_size(px(11.5))
                            .text_color(t.text_secondary)
                            .hover(|s| s.bg(t.bg_hover).text_color(t.text_primary))
                            .on_click(cx.listener(|app, _ev, _window, cx| {
                                app.cycle_speed(cx);
                            }))
                            .child(self.speed.label()),
                    )
                    .child(
                        div()
                            .id("inspector-toggle-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .border_1()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .when(self.inspector_open, |s| {
                                s.bg(t.accent_soft)
                                    .border_color(t.accent)
                                    .text_color(t.accent)
                            })
                            .when(!self.inspector_open, |s| {
                                s.bg(t.bg_elevated)
                                    .border_color(t.border_strong)
                                    .text_color(t.text_primary)
                                    .hover(|h| h.bg(t.bg_hover))
                            })
                            .on_click(cx.listener(|app, _ev, _window, cx| {
                                app.inspector_open = !app.inspector_open;
                                cx.notify();
                            }))
                            .child("Inspector"),
                    )
                    .child(
                        div()
                            .id("theme-toggle-btn")
                            .cursor_pointer()
                            .px(px(10.0))
                            .py(px(5.0))
                            .rounded(px(6.0))
                            .bg(t.bg_elevated)
                            .border_1()
                            .border_color(t.border_strong)
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.text_primary)
                            .hover(|s| s.bg(t.bg_hover))
                            .on_click(cx.listener(|app, _ev, _window, cx| {
                                app.toggle_theme(cx);
                            }))
                            .child(match self.theme_mode {
                                ThemeMode::Dark => "Light",
                                ThemeMode::Light => "Dark",
                            }),
                    ),
            );

        let mut canvas_inner = div()
            .flex()
            .flex_col()
            .w_full()
            .max_w(px(940.0))
            .mx_auto()
            .gap(px(14.0));

        if let Some(banner) = &self.status_banner {
            canvas_inner = canvas_inner.child(
                div()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(7.0))
                    .bg(t.info_soft)
                    .border_1()
                    .border_color(t.info)
                    .text_size(px(12.0))
                    .text_color(t.text_primary)
                    .child(banner.clone()),
            );
        }

        canvas_inner = canvas_inner.child(self.renderer.clone());

        let main_canvas = div()
            .id("main-viewport")
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_y_scroll()
            .p(px(16.0))
            .child(canvas_inner);

        let mut split = div()
            .flex()
            .flex_row()
            .flex_1()
            .min_h_0()
            .w_full()
            .child(main_canvas);

        if self.inspector_open {
            let r = self.renderer.read(cx);
            let total_lines = r.source().lines().count();
            split = split.child(render_streaming_inspector(
                r,
                &t,
                InspectorConfig {
                    title: "Perf HUD · Streaming Inspector",
                    complete_label: "Complete",
                    stream_heading: format!("OpenUI Lang 1.0 Stream ({total_lines} lines)"),
                    state_heading: "Reactive $state Store",
                    show_action_log: true,
                    footer_note: None,
                    width_px: 396.0,
                    max_lines: 10,
                    max_line_chars: 41,
                },
            ));
        }

        let provider_label = self
            .provider
            .as_ref()
            .map(|p| p.provider.display_name().to_string())
            .unwrap_or_else(|| "Demo Streamer (zero-key)".into());

        let prompt_display = if self.prompt_text.is_empty() {
            "Type a prompt (e.g. 'Build a latency dashboard') and press Enter to stream OpenUI Lang 1.0…".to_string()
        } else {
            format!("{}|", self.prompt_text)
        };

        let bottom_bar = div()
            .flex()
            .flex_row()
            .w_full()
            .h(px(56.0))
            .px(px(16.0))
            .items_center()
            .gap(px(10.0))
            .bg(t.bg_surface)
            .border_t_1()
            .border_color(t.border)
            .child(
                div()
                    .px(px(9.0))
                    .py(px(4.0))
                    .rounded(px(6.0))
                    .bg(if self.provider.is_some() {
                        t.success_soft
                    } else {
                        t.bg_subtle
                    })
                    .text_size(px(11.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if self.provider.is_some() {
                        t.success
                    } else {
                        t.text_secondary
                    })
                    .child(provider_label),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .px(px(12.0))
                    .py(px(8.0))
                    .rounded(px(7.0))
                    .bg(t.bg_canvas)
                    .border_1()
                    .border_color(t.border_strong)
                    .text_size(px(12.5))
                    .text_color(if self.prompt_text.is_empty() {
                        t.text_muted
                    } else {
                        t.text_primary
                    })
                    .child(prompt_display),
            )
            .child(
                div()
                    .id("submit-prompt-btn")
                    .cursor_pointer()
                    .px(px(14.0))
                    .py(px(8.0))
                    .rounded(px(7.0))
                    .bg(t.accent)
                    .hover(|s| s.bg(t.accent_hover))
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(t.text_on_accent)
                    .on_click(cx.listener(|app, _ev, _window, cx| {
                        app.submit_prompt(cx);
                    }))
                    .child("Stream UI"),
            );

        div()
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(Self::handle_key_down))
            .flex()
            .flex_col()
            .size_full()
            .bg(t.bg_canvas)
            .text_color(t.text_primary)
            .child(top_bar)
            .child(split)
            .child(bottom_bar)
    }
}

fn main() {
    let ids: Vec<&str> = DEMO_PRESETS.iter().map(|p| p.id).collect();
    let cli = ExampleCliArgs::parse("--preset", &ids, false, StreamSpeed::Normal, 1320.0, 860.0);
    launch_example_window("gpui-openui", cli.width, cli.height, move |window, cx| {
        DemoApp::new(cli, window, cx)
    });
}
