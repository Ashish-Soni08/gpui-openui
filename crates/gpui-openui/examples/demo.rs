use std::env;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    App, Bounds, Context, Entity, FocusHandle, FontWeight, KeyDownEvent, Render, SharedString,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_openui::{
    DEMO_PRESETS, OpenUIRenderer, PromptOptions, SseClientConfig, StreamEvent, StreamSpeed, Theme,
    ThemeMode, stream_chat_completion, stream_demo_program,
};
use gpui_platform::application;

static STREAM_GEN: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone)]
struct CliArgs {
    preset_idx: usize,
    theme_mode: ThemeMode,
    inspector_open: bool,
    speed: StreamSpeed,
    width: f32,
    height: f32,
}

impl CliArgs {
    fn parse() -> Self {
        let mut cfg = Self {
            preset_idx: 0,
            theme_mode: ThemeMode::Dark,
            inspector_open: false,
            speed: StreamSpeed::Normal,
            width: 1320.0,
            height: 860.0,
        };
        let args: Vec<String> = env::args().collect();
        let mut i = 1;
        while i < args.len() {
            match args[i].as_str() {
                "--preset" if i + 1 < args.len() => {
                    i += 1;
                    let key = args[i].to_lowercase();
                    if let Some(pos) = DEMO_PRESETS.iter().position(|p| p.id == key) {
                        cfg.preset_idx = pos;
                    }
                }
                "--theme" if i + 1 < args.len() => {
                    i += 1;
                    cfg.theme_mode = if args[i].eq_ignore_ascii_case("light") {
                        ThemeMode::Light
                    } else {
                        ThemeMode::Dark
                    };
                }
                "--inspector" => {
                    cfg.inspector_open = true;
                }
                "--instant" => {
                    cfg.speed = StreamSpeed::Instant;
                }
                "--speed" if i + 1 < args.len() => {
                    i += 1;
                    cfg.speed = match args[i].to_lowercase().as_str() {
                        "slow" => StreamSpeed::Slow,
                        "fast" => StreamSpeed::Fast,
                        "instant" => StreamSpeed::Instant,
                        _ => StreamSpeed::Normal,
                    };
                }
                "--width" if i + 1 < args.len() => {
                    i += 1;
                    if let Ok(w) = args[i].parse::<f32>() {
                        cfg.width = w.clamp(640.0, 2560.0);
                    }
                }
                "--height" if i + 1 < args.len() => {
                    i += 1;
                    if let Ok(h) = args[i].parse::<f32>() {
                        cfg.height = h.clamp(480.0, 1600.0);
                    }
                }
                _ => {}
            }
            i += 1;
        }
        cfg
    }
}

struct DemoApp {
    renderer: Entity<OpenUIRenderer>,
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
    fn new(cli: CliArgs, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let theme = Theme::from_mode(cli.theme_mode);
        let renderer = cx.new(|cx| OpenUIRenderer::with_builtins(theme, cx));
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let mut app = Self {
            renderer,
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
        self.consume_stream(rx, cx);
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
            self.consume_stream(rx, cx);
        } else {
            // Zero-key interactive prompt fallback: match keywords or synthesize a live OpenUI program.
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
                let escaped = prompt.replace('"', "\\\"");
                format!(
                    r#"root = Stack([hero, metrics, chartCard, actions], "col", "m")
$confirmed = false
hero = Card([CardHeader("Generated View: {escaped}", "Zero-key Demo Streamer · Set THESYS_API_KEY, NEBIUS_API_KEY, or OPENAI_API_KEY for live LLM generation", Badge($confirmed ? "Confirmed" : "Demo Stream", $confirmed ? "success" : "accent"))], "default", "col", "s")
metrics = Row([Stat("Parse Latency", "0.14 ms", "Incremental AST", "up"), Stat("Components", "82/82", "Native GPUI", "up"), Stat("Frame Budget", "8.3 ms", "120fps target", "neutral")], "m")
chartCard = Card([CardHeader("Streaming Throughput Comparison", "Tokens parsed per millisecond across payload sizes"), BarChart(["100 tok", "250 tok", "500 tok", "1k tok"], [Series("gpui-openui (rs)", [92, 95, 97, 98])], "grouped", "Stream Size", "Efficiency %", 150)], "default", "col", "m")
actions = Buttons([Button("Confirm Layout", Action([@Set($confirmed, true), @ToAssistant("Confirmed generated view for: {escaped}")]), "primary"), Button("Reset", @Reset($confirmed), "secondary")], "row")
"#
                )
            };
            self.status_banner = Some(
                "Zero-key Demo Streamer active (set THESYS_API_KEY, NEBIUS_API_KEY, or OPENAI_API_KEY for live LLM SSE)".into(),
            );
            let rx = stream_demo_program(&source, self.speed);
            self.consume_stream(rx, cx);
        }
    }

    fn consume_stream(&mut self, rx: async_channel::Receiver<StreamEvent>, cx: &mut Context<Self>) {
        let generation = STREAM_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        self.renderer.update(cx, |r, cx| r.reset(cx));
        let renderer = self.renderer.clone();

        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if STREAM_GEN.load(Ordering::SeqCst) != generation {
                    break;
                }
                match event {
                    StreamEvent::Chunk(chunk) => {
                        renderer.update(cx, |r, cx| r.push_chunk(&chunk, cx));
                        let _ = this.update(cx, |_app, cx| cx.notify());
                    }
                    StreamEvent::Done => {
                        renderer.update(cx, |r, cx| r.finish_stream(cx));
                        let _ = this.update(cx, |_app, cx| cx.notify());
                        break;
                    }
                    StreamEvent::Error(err) => {
                        renderer.update(cx, |r, cx| r.finish_stream(cx));
                        let _ = this.update(cx, |app, cx| {
                            app.status_banner = Some(err);
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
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

    fn render_inspector(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();
        let r = self.renderer.read(cx);
        let eval = r.eval_result();
        let source = r.source();
        let state = r.state();
        let actions = r.action_log();
        let parse_us = r.parse_time_us();
        let eval_us = r.eval_time_us();
        let tps = r.throughput_chunks_per_sec();
        let is_streaming = r.is_streaming();
        let tokens = r.token_count();

        let metric_cell = |label: &'static str, value: String| {
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .p(px(9.0))
                .gap(px(2.0))
                .rounded(px(7.0))
                .bg(t.bg_canvas)
                .border_1()
                .border_color(t.border)
                .child(
                    div()
                        .text_size(px(10.5))
                        .text_color(t.text_muted)
                        .child(label),
                )
                .child(
                    div()
                        .text_size(px(13.0))
                        .font_family("JetBrains Mono")
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_primary)
                        .child(value),
                )
        };

        // Raw OpenUI Lang lines (keep 10 crisp single-line rows so $state and @Action log stay visible)
        let all_lines: Vec<(usize, &str)> = source.lines().enumerate().collect();
        let total_lines = all_lines.len();
        let start_idx = total_lines.saturating_sub(10);
        let visible_lines = &all_lines[start_idx..];

        let mut code_view = div()
            .flex()
            .flex_col()
            .w_full()
            .p(px(9.0))
            .gap(px(2.0))
            .rounded(px(8.0))
            .bg(t.bg_code)
            .border_1()
            .border_color(t.border)
            .font_family("JetBrains Mono")
            .text_size(px(10.5));

        for (idx, line) in visible_lines {
            let is_newest = is_streaming && *idx + 1 == total_lines;
            let truncated = if line.chars().count() > 41 {
                let s: String = line.chars().take(40).collect();
                format!("{s}…")
            } else {
                (*line).to_string()
            };
            code_view = code_view.child(
                div()
                    .flex()
                    .flex_row()
                    .w_full()
                    .gap(px(8.0))
                    .when(is_newest, |s| s.bg(t.accent_soft).rounded(px(3.0)))
                    .child(
                        div()
                            .w(px(22.0))
                            .text_color(t.text_muted)
                            .child(format!("{:>2}", idx + 1)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_color(if is_newest { t.accent } else { t.text_primary })
                            .child(truncated),
                    ),
            );
        }

        // Reactive $state table
        let mut state_box = div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(8.0))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border)
            .overflow_hidden();

        if state.is_empty() {
            state_box = state_box.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .child("No reactive $state variables declared"),
            );
        } else {
            for (idx, (k, v)) in state.iter().enumerate() {
                state_box = state_box.child(
                    div()
                        .flex()
                        .flex_row()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .px(px(10.0))
                        .py(px(6.0))
                        .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                        .font_family("JetBrains Mono")
                        .text_size(px(11.5))
                        .child(div().text_color(t.accent).child(format!("${k}")))
                        .child(
                            div()
                                .text_color(t.text_primary)
                                .child(v.to_display_string()),
                        ),
                );
            }
        }

        // @Action event log
        let mut action_box = div()
            .flex()
            .flex_col()
            .w_full()
            .rounded(px(8.0))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border)
            .overflow_hidden();

        if actions.is_empty() {
            action_box = action_box.child(
                div()
                    .px(px(10.0))
                    .py(px(8.0))
                    .text_size(px(11.5))
                    .text_color(t.text_muted)
                    .child(
                        "Click any Button, Switch, Checkbox, or Tab to inspect live @Action events",
                    ),
            );
        } else {
            for (idx, ev) in actions.iter().rev().take(6).enumerate() {
                action_box = action_box.child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap(px(2.0))
                        .px(px(10.0))
                        .py(px(7.0))
                        .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(11.0))
                                        .font_family("JetBrains Mono")
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.success)
                                        .child(ev.kind.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .text_color(t.text_muted)
                                        .child(ev.form_name.clone().unwrap_or_default()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.5))
                                .text_color(t.text_secondary)
                                .child(ev.message.clone()),
                        ),
                );
            }
        }

        div()
            .id("inspector-drawer")
            .w(px(396.0))
            .h_full()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(14.0))
            .p(px(14.0))
            .bg(t.bg_surface)
            .border_l_1()
            .border_color(t.border)
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_size(px(13.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_primary)
                            .child("Perf HUD · Streaming Inspector"),
                    )
                    .child(
                        div()
                            .px(px(8.0))
                            .py(px(3.0))
                            .rounded(px(999.0))
                            .bg(if is_streaming {
                                t.accent_soft
                            } else {
                                t.success_soft
                            })
                            .text_size(px(11.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if is_streaming { t.accent } else { t.success })
                            .child(if is_streaming {
                                "Streaming"
                            } else {
                                "Complete"
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(metric_cell("Parse", format!("{parse_us} µs")))
                    .child(metric_cell("Eval", format!("{eval_us} µs"))),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap(px(8.0))
                    .child(metric_cell("Components", eval.component_count.to_string()))
                    .child(metric_cell(
                        "Throughput",
                        format!("{tps:.0} ch/s ({tokens})"),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child(format!("OpenUI Lang 1.0 Stream ({total_lines} lines)")),
                    )
                    .child(code_view),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("Reactive $state Store"),
                    )
                    .child(state_box),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .child(
                        div()
                            .text_size(px(11.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(t.text_secondary)
                            .child("@Action Event Log"),
                    )
                    .child(action_box),
            )
    }
}

impl Render for DemoApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = self.theme();

        // ── Top Bar ─────────────────────────────────────────────────────────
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
                            .font_family("JetBrains Mono")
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
                            .font_family("JetBrains Mono")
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

        // ── Main Content Area ───────────────────────────────────────────────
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
            split = split.child(self.render_inspector(cx));
        }

        // ── Bottom Live Prompt Bar ──────────────────────────────────────────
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
    let cli = CliArgs::parse();
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(cli.width), px(cli.height)), cx);
        let cli_clone = cli.clone();
        let debug = env::var("GPUI_OPENUI_DEBUG").is_ok();
        if debug {
            eprintln!("gpui-openui: compositor={}", cx.compositor_name());
        }
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                if debug {
                    window.on_next_frame(|_, _| {
                        eprintln!("gpui-openui: frame 1 painted");
                    });
                }
                cx.new(|cx| DemoApp::new(cli_clone, window, cx))
            },
        );
        cx.spawn(async move |cx| {
            if let Err(err) = opening.await {
                eprintln!("gpui-openui: failed to open window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
