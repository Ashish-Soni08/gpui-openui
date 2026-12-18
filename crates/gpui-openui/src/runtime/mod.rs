mod actions;
mod eval;
mod store;
mod strict;

use crate::ast::{ParseError, Program};
use crate::registry::ComponentRegistry;
use crate::validation::LibrarySchema;
use crate::value::ElementNode;

pub use actions::{execute_action_plan, is_allowed_url};
pub use eval::{
    EvalPolicy, MAX_ACTION_STEPS, MAX_EVAL_DEPTH, MAX_EVAL_NODES, MAX_EVAL_STEPS,
    MAX_EVAL_STRING_BYTES,
};
pub use store::{StateStore, ToolFn, ToolProvider};

/// Result of evaluating a parsed OpenUI Lang 1.0 program against the current state & registry.
#[derive(Debug, Clone, Default)]
pub struct EvalResult {
    pub root: Option<ElementNode>,
    pub entry_statement: Option<String>,
    pub errors: Vec<ParseError>,
    pub unresolved: Vec<String>,
    pub orphaned: Vec<String>,
    pub component_count: usize,
}

/// Evaluate a parsed `Program` permissively against `ComponentRegistry` (for native GPUI rendering).
pub fn evaluate_program(
    program: &Program,
    registry: &ComponentRegistry,
    store: &mut StateStore,
    tools: &ToolProvider,
) -> EvalResult {
    eval::evaluate_internal(
        program,
        registry,
        EvalPolicy::permissive(),
        store,
        tools,
        true,
    )
}

/// Evaluate a parsed `Program` with strict OpenUI Lang 1.0 JSON Schema validation (for official
/// conformance testing and strict host validation).
pub fn evaluate_program_with_schema(
    program: &Program,
    registry: &ComponentRegistry,
    schema: &LibrarySchema,
    store: &mut StateStore,
    tools: &ToolProvider,
    run_queries: bool,
) -> EvalResult {
    eval::evaluate_internal(
        program,
        registry,
        EvalPolicy::strict(schema),
        store,
        tools,
        run_queries,
    )
}
