use std::env;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Entity, FontWeight, Render, SharedString, Window,
    WindowBounds, WindowOptions, div, prelude::*, px, size,
};
use gpui_openui::{
    ControlAction, ControlRole, DesignSystemId, OpenUIRenderer, StreamEvent, StreamSpeed, Theme,
};
use gpui_platform::application;

/// Shared CLI configuration for native GPUI examples (`demo` and `gtm_brain`).
#[derive(Debug, Clone)]
pub struct ExampleCliArgs {
    pub preset_idx: usize,
    pub design_system: DesignSystemId,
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
            design_system: DesignSystemId::ShadcnZincDark,
            inspector_open: default_inspector,
            speed: default_speed,
            width: default_width,
            height: default_height,
        };
        let mut explicit_ds = false;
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
                    "--design-system" | "--ds" if i + 1 < args.len() => {
                        i += 1;
                        if let Some(ds) = DesignSystemId::parse(&args[i]) {
                            cfg.design_system = ds;
                            explicit_ds = true;
                        }
                    }
                    "--theme" if i + 1 < args.len() => {
                        i += 1;
                        let want_light = args[i].eq_ignore_ascii_case("light");
                        if !explicit_ds
                            || matches!(
                                cfg.design_system,
                                DesignSystemId::ShadcnZincDark | DesignSystemId::ShadcnZincLight
                            )
                        {
                            cfg.design_system = if want_light {
                                DesignSystemId::ShadcnZincLight
                            } else {
                                DesignSystemId::ShadcnZincDark
                            };
                        }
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
                    cx.spawn(async move |this, cx| {
                        let _ = this.update(cx, |app, cx| {
                            on_error(app, err);
                            cx.notify();
                        });
                    })
                    .detach();
                    cx.notify();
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

/// Programmatically drive the next interactive control via `OpenUIRenderer::invoke_control`,
/// returning a human-readable summary for the Perf HUD.
pub fn run_agent_auto_step<V: 'static>(
    renderer: &Entity<OpenUIRenderer>,
    step_counter: &mut usize,
    cx: &mut Context<V>,
) -> String {
    let snap = renderer.read(cx).agent_snapshot();
    let actionable: Vec<_> = snap
        .controls
        .iter()
        .filter(|c| c.enabled && c.role != ControlRole::Form)
        .collect();
    if actionable.is_empty() {
        return "AgentHandle: no interactive controls on screen".into();
    }

    let picked = actionable[*step_counter % actionable.len()].clone();
    *step_counter = step_counter.wrapping_add(1);

    let action = match picked.role {
        ControlRole::Switch | ControlRole::Checkbox => ControlAction::Toggle,
        ControlRole::Button => ControlAction::Click,
        ControlRole::Tabs
        | ControlRole::Select
        | ControlRole::RadioGroup
        | ControlRole::Chips
        | ControlRole::OptionCards
        | ControlRole::Accordion => ControlAction::Click,
        ControlRole::Slider => ControlAction::Click,
        ControlRole::Input | ControlRole::TextArea | ControlRole::DatePicker => {
            ControlAction::SetValue(gpui_openui::Value::String("agent-verified".into()))
        }
        ControlRole::Form => ControlAction::Click,
    };

    let target = picked
        .state_key
        .clone()
        .unwrap_or_else(|| picked.label.clone());

    let res = renderer.update(cx, |r, cx| r.invoke_control(&target, action, cx));
    match res {
        Ok(outcome) => format!(
            "AgentHandle -> {:?} `{}` ({} actions)",
            outcome.matched_control.role,
            outcome.matched_control.label,
            outcome.emitted_actions.len()
        ),
        Err(err) => format!("AgentHandle error: {err}"),
    }
}

/// Slim 1-click hot-swappable Design System switcher bar shared across `demo` and `gtm_brain`.
pub fn render_design_system_bar<V: 'static>(
    active_ds: DesignSystemId,
    t: &Theme,
    on_select: impl Fn(&mut V, DesignSystemId, &mut Context<V>) + Copy + 'static,
    cx: &mut Context<V>,
) -> AnyElement {
    let mut pills = div().flex().flex_row().items_center().gap(px(5.0));

    for &ds in DesignSystemId::SHOWCASE {
        let preview = Theme::preset(ds);
        let is_active = ds == active_ds;
        pills = pills.child(
            div()
                .id(SharedString::from(format!("ds-pill-{}", ds.slug())))
                .cursor_pointer()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .px(px(9.0))
                .py(px(3.0))
                .rounded(px(t.radius_sm))
                .border_1()
                .text_size(px(11.5))
                .font_weight(FontWeight::MEDIUM)
                .when(is_active, |s| {
                    s.bg(t.accent_soft)
                        .border_color(t.accent)
                        .text_color(t.accent)
                })
                .when(!is_active, |s| {
                    s.bg(t.bg_canvas)
                        .border_color(t.border)
                        .text_color(t.text_secondary)
                        .hover(|h| h.bg(t.bg_hover).text_color(t.text_primary))
                })
                .on_click(cx.listener(move |app, _ev, _window, cx| {
                    on_select(app, ds, cx);
                }))
                .child(
                    div()
                        .w(px(9.0))
                        .h(px(9.0))
                        .rounded(px(999.0))
                        .bg(preview.accent)
                        .border_1()
                        .border_color(preview.bg_canvas),
                )
                .child(ds.label()),
        );
    }

    div()
        .flex()
        .flex_row()
        .w_full()
        .h(px(36.0))
        .px(px(16.0))
        .items_center()
        .justify_between()
        .gap(px(12.0))
        .bg(t.bg_subtle)
        .border_b_1()
        .border_color(t.border)
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(10.0))
                .child(
                    div()
                        .font_family(t.font_mono)
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_muted)
                        .child("DESIGN SYSTEM"),
                )
                .child(pills),
        )
        .child(
            div()
                .font_family(t.font_mono)
                .text_size(px(10.5))
                .text_color(t.text_muted)
                .child(format!(
                    "Active: {} · radius {}px · 0ms hot-swap",
                    t.name, t.radius_md as i32
                )),
        )
        .into_any_element()
}

/// Configuration for the shared Perf HUD & Streaming Inspector drawer.
pub struct InspectorConfig<'a> {
    pub title: &'a str,
    pub complete_label: &'a str,
    pub stream_heading: String,
    pub state_heading: &'a str,
    pub show_action_log: bool,
    pub footer_note: Option<&'a str>,
    pub agent_note: Option<&'a str>,
    pub width_px: f32,
    pub max_lines: usize,
    pub max_line_chars: usize,
}

/// Shared scrollable Perf HUD + Streaming Inspector drawer with live `AgentHandle` controls.
pub type AgentStepHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub fn render_streaming_inspector(
    renderer: &OpenUIRenderer,
    t: &Theme,
    cfg: InspectorConfig<'_>,
    on_agent_step: Option<AgentStepHandler>,
) -> AnyElement {
    let eval = renderer.eval_result();
    let source = renderer.source();
    let state = renderer.state();
    let actions = renderer.action_log();
    let snapshot = renderer.agent_snapshot();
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
            .rounded(px(t.radius_sm))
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
        .rounded(px(t.radius_md))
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
        .rounded(px(t.radius_md))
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
                    .py(px(5.0))
                    .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                    .font_family(t.font_mono)
                    .text_size(px(11.0))
                    .child(div().text_color(t.accent).child(format!("${k}")))
                    .child(
                        div()
                            .text_color(t.text_primary)
                            .child(v.to_display_string()),
                    ),
            );
        }
    }

    // AgentHandle Semantic Controls Box
    let mut agent_chips = div().flex().flex_row().flex_wrap().gap(px(4.0));
    for ctrl in snapshot.controls.iter().take(5) {
        let role_tag = format!("{:?}", ctrl.role).to_lowercase();
        let short_label: String = if ctrl.label.chars().count() > 18 {
            let s: String = ctrl.label.chars().take(17).collect();
            format!("{s}…")
        } else {
            ctrl.label.clone()
        };
        agent_chips = agent_chips.child(
            div()
                .px(px(6.0))
                .py(px(2.0))
                .rounded(px(4.0))
                .bg(t.bg_subtle)
                .border_1()
                .border_color(t.border)
                .font_family(t.font_mono)
                .text_size(px(10.0))
                .text_color(t.text_secondary)
                .child(format!("{role_tag}: {short_label}")),
        );
    }

    let mut agent_header = div()
        .flex()
        .flex_row()
        .w_full()
        .items_center()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_row()
                .items_center()
                .gap(px(6.0))
                .child(
                    div()
                        .text_size(px(11.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(t.text_secondary)
                        .child("Agent Controls (AgentHandle)"),
                )
                .child(
                    div()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded(px(999.0))
                        .bg(t.accent_soft)
                        .font_family(t.font_mono)
                        .text_size(px(10.0))
                        .text_color(t.accent)
                        .child(format!("{}", snapshot.controls.len())),
                ),
        );

    if let Some(handler) = on_agent_step {
        agent_header = agent_header.child(
            div()
                .id("agent-auto-step-btn")
                .cursor_pointer()
                .px(px(8.0))
                .py(px(3.0))
                .rounded(px(t.radius_sm))
                .bg(t.accent)
                .hover(|s| s.bg(t.accent_hover))
                .text_size(px(10.5))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(t.text_on_accent)
                .on_click(move |ev, window, cx| handler(ev, window, cx))
                .child("Agent Auto-Step"),
        );
    }

    let mut agent_box = div()
        .flex()
        .flex_col()
        .w_full()
        .gap(px(6.0))
        .p(px(9.0))
        .rounded(px(t.radius_md))
        .bg(t.bg_canvas)
        .border_1()
        .border_color(t.border)
        .child(agent_chips);

    if let Some(note) = cfg.agent_note {
        agent_box = agent_box.child(
            div()
                .font_family(t.font_mono)
                .text_size(px(10.5))
                .text_color(t.success)
                .child(note.to_string()),
        );
    }

    let mut drawer = div()
        .id("inspector-drawer")
        .w(px(cfg.width_px))
        .h_full()
        .overflow_y_scroll()
        .flex()
        .flex_col()
        .gap(px(11.0))
        .p(px(13.0))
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
                        .text_size(px(13.0))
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
                        .text_size(px(10.5))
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
                .gap(px(5.0))
                .child(agent_header)
                .child(agent_box),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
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
                .gap(px(5.0))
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
            .rounded(px(t.radius_md))
            .bg(t.bg_canvas)
            .border_1()
            .border_color(t.border)
            .overflow_hidden();

        if actions.is_empty() {
            action_box = action_box.child(
                div()
                    .px(px(10.0))
                    .py(px(7.0))
                    .text_size(px(11.0))
                    .text_color(t.text_muted)
                    .child("Click any control or Agent Auto-Step to inspect live @Action events"),
            );
        } else {
            for (idx, ev) in actions.iter().rev().take(5).enumerate() {
                action_box = action_box.child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap(px(2.0))
                        .px(px(10.0))
                        .py(px(6.0))
                        .when(idx > 0, |s| s.border_t_1().border_color(t.border))
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    div()
                                        .text_size(px(10.5))
                                        .font_family(t.font_mono)
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(t.success)
                                        .child(ev.kind.clone()),
                                )
                                .child(
                                    div()
                                        .text_size(px(10.0))
                                        .text_color(t.text_muted)
                                        .child(ev.form_name.clone().unwrap_or_default()),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(11.0))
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
                .gap(px(5.0))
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
                .p(px(9.0))
                .rounded(px(t.radius_md))
                .bg(t.accent_soft)
                .border_1()
                .border_color(t.accent)
                .text_size(px(11.0))
                .text_color(t.text_primary)
                .child(note.to_string()),
        );
    }

    drawer.into_any_element()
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
