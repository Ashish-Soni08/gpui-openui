use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    App, Bounds, Context, Entity, FontWeight, Render, Window, WindowBounds, WindowOptions, div,
    prelude::*, px, size,
};
use gpui_openui::{OpenUIRenderer, StreamEvent, StreamSpeed, Theme, ThemeMode};
use gpui_platform::application;

/// Shared CLI configuration for native GPUI examples (`demo` and `gtm_brain`).
#[derive(Debug, Clone)]
pub struct ExampleCliArgs {
    pub preset_idx: usize,
    pub theme_mode: ThemeMode,
    pub inspector_open: bool,
    pub speed: StreamSpeed,
    pub width: f32,
    pub height: f32,
}

impl ExampleCliArgs {
    pub fn parse(
        preset_flag: &str,
        preset_ids: &[&str],
        default_inspector: bool,
        default_speed: StreamSpeed,
        default_width: f32,
        default_height: f32,
    ) -> Self {
        let mut cfg = Self {
            preset_idx: 0,
            theme_mode: ThemeMode::Dark,
            inspector_open: default_inspector,
            speed: default_speed,
            width: default_width,
            height: default_height,
        };
        let args: Vec<String> = env::args().collect();
        let mut i = 1;
        while i < args.len() {
            let arg = args[i].as_str();
            if arg == preset_flag && i + 1 < args.len() {
                i += 1;
                let key = args[i].to_lowercase();
                if let Some(pos) = preset_ids.iter().position(|id| *id == key) {
                    cfg.preset_idx = pos;
                }
            } else {
                match arg {
                    "--theme" if i + 1 < args.len() => {
                        i += 1;
                        cfg.theme_mode = if args[i].eq_ignore_ascii_case("light") {
                            ThemeMode::Light
                        } else {
                            ThemeMode::Dark
                        };
                    }
                    "--inspector" => cfg.inspector_open = true,
                    "--no-inspector" => cfg.inspector_open = false,
                    "--instant" => cfg.speed = StreamSpeed::Instant,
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
            }
            i += 1;
        }
        cfg
    }
}

/// Instance-scoped stream generation tracker so multiple views or windows do not
/// cancel each other's active streams.
#[derive(Clone, Default)]
pub struct StreamController {
    generation: Arc<AtomicU64>,
}

impl StreamController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn consume<V: 'static>(
        &self,
        renderer: Entity<OpenUIRenderer>,
        rx: async_channel::Receiver<StreamEvent>,
        on_error: impl Fn(&mut V, String) + 'static,
        cx: &mut Context<V>,
    ) {
        let gen_counter = self.generation.clone();
        let generation = gen_counter.fetch_add(1, Ordering::SeqCst) + 1;
        renderer.update(cx, |r, cx| r.reset(cx));

        // Drain any already-buffered chunks synchronously (e.g. StreamSpeed::Instant)
        // so the very first rendered frame displays the complete UI with zero flicker.
        while let Ok(event) = rx.try_recv() {
            match event {
                StreamEvent::Chunk(chunk) => {
                    renderer.update(cx, |r, cx| r.push_chunk(&chunk, cx));
                }
                StreamEvent::Done => {
                    renderer.update(cx, |r, cx| r.finish_stream(cx));
                    cx.notify();
                    return;
                }
                StreamEvent::Error(err) => {
                    renderer.update(cx, |r, cx| r.finish_stream(cx));
                    cx.notify();
                    let _ = err;
                    return;
                }
            }
        }

        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if gen_counter.load(Ordering::SeqCst) != generation {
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
                            on_error(app, err);
                            cx.notify();
                        });
                        break;
                    }
                }
            }
        })
        .detach();
    }
}

/// Configuration for the shared Perf HUD & Streaming Inspector drawer.
pub struct InspectorConfig<'a> {
    pub title: &'a str,
    pub complete_label: &'a str,
    pub stream_heading: String,
    pub state_heading: &'a str,
    pub show_action_log: bool,
    pub footer_note: Option<&'a str>,
    pub width_px: f32,
    pub max_lines: usize,
    pub max_line_chars: usize,
}

/// Shared scrollable Perf HUD + Streaming Inspector drawer.
pub fn render_streaming_inspector(
    renderer: &OpenUIRenderer,
    t: &Theme,
    cfg: InspectorConfig<'_>,
) -> impl IntoElement {
    let eval = renderer.eval_result();
    let source = renderer.source();
    let state = renderer.state();
    let actions = renderer.action_log();
    let parse_us = renderer.parse_time_us();
    let eval_us = renderer.eval_time_us();
    let tps = renderer.throughput_chunks_per_sec();
    let is_streaming = renderer.is_streaming();
    let tokens = renderer.token_count();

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
                    .font_family(t.font_mono)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(t.text_primary)
                    .child(value),
            )
    };

    let all_lines: Vec<(usize, &str)> = source.lines().enumerate().collect();
    let total_lines = all_lines.len();
    let start_idx = total_lines.saturating_sub(cfg.max_lines);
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
        .font_family(t.font_mono)
        .text_size(px(10.5));

    for (idx, line) in visible_lines {
        let is_newest = is_streaming && *idx + 1 == total_lines;
        let truncated = if line.chars().count() > cfg.max_line_chars {
            let s: String = line
                .chars()
                .take(cfg.max_line_chars.saturating_sub(1))
                .collect();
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
                    .font_family(t.font_mono)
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

    let mut drawer = div()
        .id("inspector-drawer")
        .w(px(cfg.width_px))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(12.0))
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
                        .child(cfg.title.to_string()),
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
                            "Streaming".to_string()
                        } else {
                            cfg.complete_label.to_string()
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
                        .child(cfg.stream_heading),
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
                        .child(cfg.state_heading.to_string()),
                )
                .child(state_box),
        );

    if cfg.show_action_log {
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
                                        .font_family(t.font_mono)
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

        drawer = drawer.child(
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
        );
    }

    if let Some(note) = cfg.footer_note {
        drawer = drawer.child(
            div()
                .p(px(10.0))
                .rounded(px(8.0))
                .bg(t.accent_soft)
                .border_1()
                .border_color(t.accent)
                .text_size(px(11.5))
                .text_color(t.text_primary)
                .child(note.to_string()),
        );
    }

    drawer
}

/// Launch a single-window GPUI example application.
pub fn launch_example_window<V: Render + 'static>(
    app_name: &'static str,
    width: f32,
    height: f32,
    build_view: impl FnOnce(&mut Window, &mut Context<V>) -> V + 'static,
) {
    let mut build_opt = Some(build_view);
    application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();

        let bounds = Bounds::centered(None, size(px(width), px(height)), cx);
        let debug = env::var("GPUI_OPENUI_DEBUG").is_ok();
        if debug {
            eprintln!("{app_name}: compositor={}", cx.compositor_name());
        }
        let build = build_opt
            .take()
            .expect("application().run callback invoked more than once");
        let opening = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            move |window, cx| {
                if debug {
                    window.on_next_frame(move |_, _| {
                        eprintln!("{app_name}: frame 1 painted");
                    });
                }
                cx.new(|cx| build(window, cx))
            },
        );
        cx.spawn(async move |cx| {
            if let Err(err) = opening.await {
                eprintln!("{app_name}: failed to open GPUI window: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
}
