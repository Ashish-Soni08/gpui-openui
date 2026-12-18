use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Instant;

use async_channel::Sender;
use gpui::{Context, FontWeight, Render, Window, div, prelude::*, px};
use indexmap::IndexMap;

use crate::ast::ParseMeta;
use crate::parser::StreamingParser;
use crate::registry::{ComponentRegistry, InteractionCallbacks, RenderContext};
use crate::runtime::{EvalResult, StateStore, ToolProvider, evaluate_program, execute_action_plan};
use crate::theme::Theme;
use crate::value::{ActionEvent, ActionPlan, Value};

const MAX_ACTION_LOG_LEN: usize = 50;

/// Internal UI interaction messages dispatched from rendered GPUI components back to `OpenUIRenderer`.
enum UiInteraction {
    Action {
        trigger_label: String,
        form_name: Option<String>,
        plan: ActionPlan,
    },
    SetState {
        name: String,
        value: Value,
    },
    SetFormField {
        form_name: Option<String>,
        field: String,
        value: Value,
        component_type: &'static str,
    },
    UpdateField {
        state_key: Option<String>,
        form_name: Option<String>,
        field_name: Option<String>,
        value: Value,
        component_type: &'static str,
    },
}

/// Host callback invoked whenever an `@Action` emits an `ActionEvent`.
pub type HostActionCallback = Arc<dyn Fn(&ActionEvent) + Send + Sync>;

/// Native GPU-accelerated GPUI view that incrementally parses and renders OpenUI Lang 1.0 streams.
pub struct OpenUIRenderer {
    parser: StreamingParser,
    registry: ComponentRegistry,
    store: StateStore,
    tools: ToolProvider,
    theme: Theme,
    eval: EvalResult,
    last_eval_us: u64,
    stream_started_at: Option<Instant>,
    stream_elapsed_secs: f64,
    is_streaming: bool,
    token_count: usize,
    action_log: VecDeque<ActionEvent>,
    empty_state_message: String,
    on_host_action: Option<HostActionCallback>,
    callbacks: InteractionCallbacks,
    _tx: Sender<UiInteraction>,
}

impl OpenUIRenderer {
    /// Create a new `OpenUIRenderer` view wired to GPUI's foreground async executor.
    pub fn new(registry: ComponentRegistry, theme: Theme, cx: &mut Context<Self>) -> Self {
        let (tx, rx) = async_channel::unbounded::<UiInteraction>();

        cx.spawn(async move |this, cx| {
            while let Ok(interaction) = rx.recv().await {
                let updated = this.update(cx, |renderer, cx| {
                    renderer.handle_interaction(interaction, cx);
                });
                if updated.is_err() {
                    break;
                }
            }
        })
        .detach();

        let tx_action = tx.clone();
        let tx_state = tx.clone();
        let tx_form = tx.clone();
        let tx_field = tx.clone();

        let callbacks = InteractionCallbacks {
            on_action: Arc::new(move |trigger_label, form_name, plan| {
                let _ = tx_action.try_send(UiInteraction::Action {
                    trigger_label,
                    form_name,
                    plan,
                });
            }),
            on_state_change: Arc::new(move |name, value| {
                let _ = tx_state.try_send(UiInteraction::SetState { name, value });
            }),
            on_form_field: Arc::new(move |form_name, field, value| {
                let _ = tx_form.try_send(UiInteraction::SetFormField {
                    form_name,
                    field,
                    value,
                    component_type: "input",
                });
            }),
            on_field_update: Arc::new(
                move |state_key, form_name, field_name, value, component_type| {
                    let _ = tx_field.try_send(UiInteraction::UpdateField {
                        state_key,
                        form_name,
                        field_name,
                        value,
                        component_type,
                    });
                },
            ),
        };

        Self {
            parser: StreamingParser::new(),
            registry,
            store: StateStore::new(),
            tools: ToolProvider::new(),
            theme,
            eval: EvalResult::default(),
            last_eval_us: 0,
            stream_started_at: None,
            stream_elapsed_secs: 0.0,
            is_streaming: false,
            token_count: 0,
            action_log: VecDeque::new(),
            empty_state_message: "Push OpenUI Lang 1.0 chunks or call set_source() to render."
                .into(),
            on_host_action: None,
            callbacks,
            _tx: tx,
        }
    }

    pub fn with_builtins(theme: Theme, cx: &mut Context<Self>) -> Self {
        Self::new(ComponentRegistry::with_builtins(), theme, cx)
    }

    /// Create a new `OpenUIRenderer` preloaded with all 82 standard components plus the 4 GPU extras.
    pub fn with_builtins_and_extras(theme: Theme, cx: &mut Context<Self>) -> Self {
        let mut reg = ComponentRegistry::with_builtins();
        reg.register_extras();
        Self::new(reg, theme, cx)
    }

    pub fn set_empty_state_message(&mut self, message: impl Into<String>) {
        self.empty_state_message = message.into();
    }

    pub fn set_on_action<F>(&mut self, cb: F)
    where
        F: Fn(&ActionEvent) + Send + Sync + 'static,
    {
        self.on_host_action = Some(Arc::new(cb));
    }

    pub fn set_tools(&mut self, tools: ToolProvider) {
        self.tools = tools;
    }

    pub fn registry(&self) -> &ComponentRegistry {
        &self.registry
    }

    pub fn registry_mut(&mut self) -> &mut ComponentRegistry {
        &mut self.registry
    }

    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    pub fn set_theme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        self.theme = theme;
        cx.notify();
    }

    /// Push a streaming chunk (1 token, partial line, or multiple lines) and re-render immediately.
    pub fn push_chunk(&mut self, chunk: &str, cx: &mut Context<Self>) {
        if self.stream_started_at.is_none() {
            self.stream_started_at = Some(Instant::now());
        }
        self.is_streaming = true;
        self.token_count += 1;
        if let Some(t0) = self.stream_started_at {
            self.stream_elapsed_secs = t0.elapsed().as_secs_f64().max(0.001);
        }
        self.parser.push(chunk);
        self.reevaluate();
        cx.notify();
    }

    /// Replace the document with a full OpenUI Lang 1.0 program and evaluate immediately (single parse).
    pub fn set_source(&mut self, source: &str, cx: &mut Context<Self>) {
        self.store.clear();
        self.action_log.clear();
        self.is_streaming = false;
        self.stream_started_at = None;
        self.stream_elapsed_secs = 0.0;
        self.token_count = source.split_whitespace().count();
        self.parser.set_source(source);
        self.reevaluate();
        cx.notify();
    }

    /// Apply an incremental edit patch on top of the current program.
    pub fn apply_patch(&mut self, patch: &str, cx: &mut Context<Self>) {
        self.parser.apply_patch(patch);
        self.reevaluate();
        cx.notify();
    }

    /// Mark the active stream finished and perform a final evaluation pass.
    pub fn finish_stream(&mut self, cx: &mut Context<Self>) {
        self.is_streaming = false;
        if let Some(t0) = self.stream_started_at {
            self.stream_elapsed_secs = t0.elapsed().as_secs_f64().max(0.001);
        }
        self.parser.finish();
        self.reevaluate();
        cx.notify();
    }

    /// Reset parser, reactive state, and action log for a fresh stream.
    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.parser.reset();
        self.store.clear();
        self.eval = EvalResult::default();
        self.last_eval_us = 0;
        self.stream_started_at = None;
        self.stream_elapsed_secs = 0.0;
        self.is_streaming = false;
        self.token_count = 0;
        self.action_log.clear();
        cx.notify();
    }

    pub fn set_state(&mut self, name: &str, value: Value, cx: &mut Context<Self>) {
        self.store.set(name, value);
        self.reevaluate();
        cx.notify();
    }

    /// Produce a structured semantic snapshot of all interactive controls & live `$state` for
    /// embedded AI agents or headless integration tests.
    pub fn agent_snapshot(&self) -> crate::agent::AgentSnapshot {
        crate::agent::build_agent_snapshot(&self.eval, &self.store)
    }

    /// Programmatically operate an interactive control by `id`, `state_key`, or case-insensitive
    /// `label`, running the exact same `$state` + `@Action` + re-evaluation pipeline as a click.
    pub fn invoke_control(
        &mut self,
        target: &str,
        action: crate::agent::ControlAction,
        cx: &mut Context<Self>,
    ) -> Result<crate::agent::AgentActionOutcome, crate::agent::AgentError> {
        let program = self.parser.result().program.clone();
        let start = Instant::now();
        let outcome = crate::agent::invoke_control_internal(
            target,
            action,
            &program,
            &self.registry,
            &mut self.store,
            &self.tools,
            &mut self.eval,
        )?;
        self.last_eval_us = start.elapsed().as_micros() as u64;
        for ev in &outcome.emitted_actions {
            if let Some(cb) = &self.on_host_action {
                cb(ev);
            }
            self.action_log.push_back(ev.clone());
            if self.action_log.len() > MAX_ACTION_LOG_LEN {
                self.action_log.pop_front();
            }
        }
        cx.notify();
        Ok(outcome)
    }

    pub fn source(&self) -> &str {
        self.parser.buffer()
    }

    pub fn meta(&self) -> &ParseMeta {
        &self.parser.result().meta
    }

    pub fn eval_result(&self) -> &EvalResult {
        &self.eval
    }

    pub fn state(&self) -> &IndexMap<String, Value> {
        self.store.all_state()
    }

    pub fn action_log(&self) -> &VecDeque<ActionEvent> {
        &self.action_log
    }

    pub fn is_streaming(&self) -> bool {
        self.is_streaming
    }

    pub fn token_count(&self) -> usize {
        self.token_count
    }

    pub fn parse_time_us(&self) -> u64 {
        self.parser.result().meta.parse_time_us
    }

    pub fn eval_time_us(&self) -> u64 {
        self.last_eval_us
    }

    pub fn total_parse_eval_us(&self) -> u64 {
        self.parser.result().meta.parse_time_us + self.last_eval_us
    }

    pub fn throughput_chunks_per_sec(&self) -> f64 {
        if self.token_count == 0 || self.stream_elapsed_secs <= 0.0 {
            0.0
        } else {
            self.token_count as f64 / self.stream_elapsed_secs.max(0.001)
        }
    }

    fn reevaluate(&mut self) {
        let start = Instant::now();
        self.eval = evaluate_program(
            &self.parser.result().program,
            &self.registry,
            &mut self.store,
            &self.tools,
        );
        self.last_eval_us = start.elapsed().as_micros() as u64;
    }

    fn handle_interaction(&mut self, interaction: UiInteraction, cx: &mut Context<Self>) {
        match interaction {
            UiInteraction::Action {
                trigger_label,
                form_name,
                plan,
            } => {
                let events = execute_action_plan(
                    &plan,
                    &trigger_label,
                    form_name.as_deref(),
                    &self.parser.result().program,
                    &self.registry,
                    &mut self.store,
                    &self.tools,
                );
                for ev in events {
                    if let Some(cb) = &self.on_host_action {
                        cb(&ev);
                    }
                    self.action_log.push_back(ev);
                    if self.action_log.len() > MAX_ACTION_LOG_LEN {
                        self.action_log.pop_front();
                    }
                }
                self.reevaluate();
                cx.notify();
            }
            UiInteraction::SetState { name, value } => {
                self.store.set(&name, value);
                self.reevaluate();
                cx.notify();
            }
            UiInteraction::SetFormField {
                form_name,
                field,
                value,
                component_type,
            } => {
                self.store.set_form_field_typed(
                    form_name.as_deref(),
                    &field,
                    value,
                    component_type,
                );
                self.reevaluate();
                cx.notify();
            }
            UiInteraction::UpdateField {
                state_key,
                form_name,
                field_name,
                value,
                component_type,
            } => {
                if let Some(key) = state_key {
                    self.store.set(&key, value.clone());
                }
                if let Some(field) = field_name {
                    self.store.set_form_field_typed(
                        form_name.as_deref(),
                        &field,
                        value,
                        component_type,
                    );
                }
                self.reevaluate();
                cx.notify();
            }
        }
    }
}

impl Render for OpenUIRenderer {
    fn render(&mut self, window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let t = &self.theme;

        let Some(root) = &self.eval.root else {
            return div()
                .flex()
                .flex_col()
                .w_full()
                .p(px(28.0))
                .items_center()
                .justify_center()
                .gap(px(8.0))
                .rounded(px(10.0))
                .border_1()
                .border_color(t.border)
                .bg(t.bg_surface)
                .child(
                    div()
                        .text_size(px(14.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(t.text_primary)
                        .child(if self.is_streaming {
                            "Streaming OpenUI Lang 1.0…"
                        } else {
                            "Ready for OpenUI Lang 1.0 stream"
                        }),
                )
                .child(
                    div()
                        .text_size(px(12.5))
                        .text_color(t.text_muted)
                        .child(self.empty_state_message.clone()),
                )
                .into_any_element();
        };

        let ctx = RenderContext {
            registry: &self.registry,
            theme: &self.theme,
            state: self.store.all_state(),
            callbacks: &self.callbacks,
            form_name: None,
            depth: 0,
            id_path: 0x517c_c1b7_2722_0a95,
        };

        let rendered_tree = self.registry.render_element(root, window, &ctx);

        let mut container = div()
            .flex()
            .flex_col()
            .w_full()
            .min_w_0()
            .gap(px(12.0))
            .child(rendered_tree);

        if self.is_streaming {
            container = container.child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .gap(px(8.0))
                    .px(px(10.0))
                    .py(px(6.0))
                    .rounded(px(6.0))
                    .bg(t.accent_soft)
                    .child(div().w(px(7.0)).h(px(7.0)).rounded(px(999.0)).bg(t.accent))
                    .child(
                        div()
                            .text_size(px(12.0))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(t.accent)
                            .child(format!(
                                "Streaming progressively… {} statements, {} components",
                                self.parser.result().meta.statement_count,
                                self.eval.component_count
                            )),
                    ),
            );
        }

        container.into_any_element()
    }
}
