//! # `gpui-openui`
//!
//! Native GPU-accelerated Rust **GPUI** (`zed-industries/gpui`) streaming renderer for
//! **OpenUI Lang 1.0**.
//!
//! ## Highlights
//! - **100% Official OpenUI Lang 1.0 Conformance:** Incremental streaming parser & reactive
//!   evaluator with depth caps, DAG memoization & budgets, strict JSON Schema validation,
//!   lazy composite `@Actions`, `$state` bindings, `@Functions`, `Query`/`Mutation`, and patching.
//! - **82 / 82 Standard OpenUI Components Natively in GPUI:** Crisp Light & Dark themes,
//!   deterministic path-based element IDs, GPU canvas vector charts, GPU quad charts, full forms
//!   with inline validation, tables, cards, and interactive controls.
//! - **Type-Safe `#[derive(OpenUIComponent)]` & `#[derive(OpenUIChoice)]` Macros:** Single-crate
//!   re-export alongside `gpui`.
//! - **Hardened SSE Client + Zero-Key Demo Streamer:** HTTPS-enforced SSE streaming with timeouts,
//!   bounded line reads, and redacted secrets.

extern crate self as gpui_openui;

pub mod agent;
pub mod ast;
pub mod cards;
pub mod charts;
pub mod components;
pub mod derive;
pub mod extras;
pub mod forms;
pub mod functions;
pub mod lexer;
pub mod parser;
pub mod presets;
pub mod registry;
pub mod renderer;
pub mod runtime;
pub mod stream;
pub mod theme;
pub mod validation;
pub mod value;

pub use agent::{
    AgentActionOutcome, AgentError, AgentSnapshot, ControlAction, ControlRole, ControlSnapshot,
    OpenUIRuntime,
};
pub use ast::{
    BinaryOp, ErrorCode, Expr, ParseError, ParseMeta, ParseResult, Program, Statement,
    StatementKind, UnaryOp,
};
pub use components::STANDARD_OPENUI_COMPONENTS;
pub use derive::{OpenUIChoice, OpenUIComponentProps, OpenUIFromValue};
pub use extras::{
    DiffBlockProps, GaugeProps, GaugeTone, HeatmapPalette, HeatmapProps, TimelineDensity,
    TimelineProps, register_extra_components,
};
pub use functions::{FunctionDef, FunctionRegistry};
pub use gpui;
pub use gpui_openui_macros::{OpenUIChoice, OpenUIComponent};
pub use parser::{MAX_PARSE_DEPTH, StreamingParser, format_program, merge_programs, parse};
pub use presets::{DEMO_PRESETS, DemoPreset};
pub use registry::{
    ActionSchema, ComponentRegistry, ComponentRenderer, ComponentSchema, InteractionCallbacks,
    PromptOptions, PropSchema, RenderContext,
};
pub use renderer::{HostActionCallback, OpenUIRenderer};
pub use runtime::{
    EvalPolicy, EvalResult, MAX_EVAL_DEPTH, MAX_EVAL_NODES, MAX_EVAL_STEPS, StateStore,
    ToolProvider, evaluate_program, evaluate_program_with_schema, execute_action_plan,
    is_allowed_url,
};
pub use serde_json;
pub use stream::{
    LlmProvider, MAX_SSE_LINE_BYTES, SseClientConfig, StreamEvent, StreamSpeed, parse_sse_delta,
    split_into_llm_tokens, stream_chat_completion, stream_demo_program,
};
pub use theme::{
    BLOOMBERG_TERMINAL_NAME, CATPPUCCIN_MOCHA_ZED_JSON, DesignSystemId, SHADCN_PAPER_CSS,
    SHADCN_ZINC_CSS, TOKYO_NIGHT_ZED_JSON, Theme, ThemeMode, ThemeParseError,
};
pub use validation::{LibrarySchema, serialize_to_openui, validate_field};
pub use value::{ActionEvent, ActionPlan, ActionStep, ElementNode, StateBinding, Value};
