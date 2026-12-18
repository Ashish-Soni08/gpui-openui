use crate::ast::{ParseMeta, ParseResult};
use crate::parser::{analysis, format_program, merge_programs, parse};

/// Incremental streaming parser for OpenUI Lang 1.0.
#[derive(Debug, Clone, Default)]
pub struct StreamingParser {
    buffer: String,
    chunk_count: usize,
    finished: bool,
    last_result: ParseResult,
}

impl StreamingParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, chunk: &str) -> &ParseResult {
        if !chunk.is_empty() {
            self.buffer.push_str(chunk);
            self.chunk_count += 1;
            self.last_result = parse(&self.buffer);
            if !self.finished && self.last_result.program.has_end_marker {
                self.finished = true;
            }
        }
        &self.last_result
    }

    pub fn set_source(&mut self, source: &str) -> &ParseResult {
        self.buffer.clear();
        self.buffer.push_str(source);
        self.chunk_count = 1;
        self.finished = false;
        self.last_result = parse(&self.buffer);
        &self.last_result
    }

    /// Merge an incremental patch onto the current program and synchronize `buffer`
    /// so `buffer()` stays accurate and subsequent `push()` / `finish()` preserve all patches.
    pub fn apply_patch(&mut self, patch_source: &str) -> &ParseResult {
        let patch = parse(patch_source);
        let merged = merge_programs(&self.last_result.program, &patch.program);
        let mut buf = format_program(&merged);
        if let Some(ctx) = &merged.host_context
            && let Ok(ctx_json) = serde_json::to_string(ctx)
        {
            if !buf.is_empty() && !buf.ends_with('\n') {
                buf.push('\n');
            }
            buf.push_str("]]>openui:context\n");
            buf.push_str(&ctx_json);
            buf.push('\n');
        }
        if merged.has_end_marker {
            if !buf.is_empty() && !buf.ends_with('\n') {
                buf.push('\n');
            }
            buf.push_str("]]>openui:end\n");
        }
        self.buffer = buf;
        let (unresolved, orphaned) = analysis::analyze_references(&merged);
        let statement_count = merged.statements.len();
        self.last_result = ParseResult {
            program: merged,
            meta: ParseMeta {
                errors: patch.meta.errors,
                unresolved,
                orphaned,
                incomplete: patch.meta.incomplete,
                statement_count,
                parse_time_us: patch.meta.parse_time_us,
            },
        };
        &self.last_result
    }

    /// Mark the stream as complete and run a final parse pass (preserving `incomplete` if syntax
    /// itself is genuinely truncated at EOF, e.g. an unclosed string literal).
    pub fn finish(&mut self) -> &ParseResult {
        self.finished = true;
        self.last_result = parse(&self.buffer);
        &self.last_result
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.chunk_count = 0;
        self.finished = false;
        self.last_result = ParseResult::default();
    }

    pub fn buffer(&self) -> &str {
        &self.buffer
    }

    pub fn chunk_count(&self) -> usize {
        self.chunk_count
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }

    pub fn result(&self) -> &ParseResult {
        &self.last_result
    }
}
