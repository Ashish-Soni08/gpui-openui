//! # `gpui-openui`
//!
//! Native GPU-accelerated Rust **GPUI** (`zed-industries/gpui`) streaming renderer for
//! **OpenUI Lang 1.0**.
//!
//! ## Highlights
//! - **Incremental Streaming Parser & Evaluator:** Parses incomplete OpenUI Lang 1.0 chunks
//!   token-by-token (`StreamingParser`), auto-closing open expressions so the UI renders
//!   progressively while tokens arrive.
//! - **OpenUI Lang 1.0 Coverage:** Assignments, forward references, nested arrays/objects,
//!   `$state` reactive bindings, `@Function` built-ins & custom functions (`@Count`, `@Sum`,
//!   `@Avg`, `@Min`, `@Max`, `@Filter`, `@Sort`, `@Each`, `@Round`, `@Format`, `@If`, …),
//!   `@Action` expressions (`@ToAssistant`, `@OpenUrl`, `@Set`, `@Reset`, `@Run`, custom actions),
//!   `Query`/`Mutation`, stored message markers (`]]>openui:content`), and incremental patching.
//! - **28+ Native GPUI Components:** Crisp Light & Dark themes, interactive buttons/checkboxes/
//!   switches/tabs/selects/forms, tables, code blocks, callouts, and native GPU-rendered charts.
//! - **Live SSE + Zero-Key Demo Streamer:** Supports OpenUI Gateway (`THESYS_API_KEY`),
//!   Nebius Token Factory (`NEBIUS_API_KEY`), and OpenAI (`OPENAI_API_KEY`), plus a built-in
//!   token-by-token Demo Streamer.

pub mod ast;
pub mod charts;
pub mod components;
pub mod derive;
pub mod forms_cards;
pub mod functions;
pub mod lexer;
pub mod parser;
pub mod registry;
pub mod renderer;
pub mod runtime;
pub mod stream;
pub mod theme;
pub mod validation;
pub mod value;

pub use ast::{
    BinaryOp, ErrorCode, Expr, ParseError, ParseMeta, ParseResult, Program, Statement,
    StatementKind, UnaryOp,
};
pub use components::STANDARD_OPENUI_COMPONENTS;
pub use derive::{OpenUIChoice, OpenUIComponentProps, OpenUIFromValue};
pub use functions::{FunctionDef, FunctionRegistry};
pub use gpui;
pub use gpui_openui_macros::{OpenUIChoice, OpenUIComponent};
pub use parser::{StreamingParser, merge_programs, parse};
pub use registry::{
    ActionSchema, ComponentRegistry, ComponentRenderer, ComponentSchema, InteractionCallbacks,
    PromptOptions, PropSchema, RenderContext,
};
pub use renderer::{HostActionCallback, OpenUIRenderer};
pub use runtime::{
    EvalResult, StateStore, ToolProvider, evaluate_program, evaluate_program_with_schema,
    execute_action_plan,
};
pub use serde_json;
pub use stream::{
    DEMO_PRESETS, DemoPreset, LlmProvider, SseClientConfig, StreamEvent, StreamSpeed,
    parse_sse_delta, split_into_llm_tokens, stream_chat_completion, stream_demo_program,
};
pub use theme::{Theme, ThemeMode};
pub use validation::{LibrarySchema, serialize_to_openui, validate_field};
pub use value::{ActionEvent, ActionPlan, ActionStep, ElementNode, Value};
