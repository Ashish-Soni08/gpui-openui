use std::collections::HashSet;
use std::time::Instant;

use crate::ast::{
    BinaryOp, ErrorCode, Expr, MutationDecl, ParseError, ParseMeta, ParseResult, Program,
    QueryDecl, Statement, StatementKind, UnaryOp,
};
use crate::lexer::{Token, TokenKind, extract_document, tokenize};

/// Parse a complete or partial OpenUI Lang 1.0 document.
pub fn parse(input: &str) -> ParseResult {
    let start = Instant::now();
    let extracted = extract_document(input);
    let lex = tokenize(&extracted.source);

    let mut p = Parser::new(&lex.tokens);
    let mut program = p.parse_program();
    program.host_context = extracted.host_context;
    program.has_end_marker = extracted.has_end_marker;

    let errors = p.errors;
    let incomplete = lex.unterminated_string || extracted.incomplete_fence || p.saw_incomplete;

    let (unresolved, orphaned) = analyze_references(&program);
    let statement_count = program.statements.len();
    let parse_time_us = start.elapsed().as_micros() as u64;

    ParseResult {
        program,
        meta: ParseMeta {
            errors,
            unresolved,
            orphaned,
            incomplete,
            statement_count,
            parse_time_us,
        },
    }
}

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

    pub fn apply_patch(&mut self, patch_source: &str) -> &ParseResult {
        let patch = parse(patch_source);
        let merged = merge_programs(&self.last_result.program, &patch.program);
        let (unresolved, orphaned) = analyze_references(&merged);
        let statement_count = merged.statements.len();
        self.last_result = ParseResult {
            program: merged,
            meta: ParseMeta {
                errors: patch.meta.errors,
                unresolved,
                orphaned,
                incomplete: false,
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

/// Merge an incremental patch program onto a base program (OpenUI Lang 1.0 editing semantics):
/// - Existing statements reassigned in `patch` are replaced in place (preserving declaration order).
/// - Statements assigned to `null` (including `$state = null`) are deleted.
/// - When `root` exists, unreachable non-state statements are garbage-collected.
/// - When `root` does NOT exist, no garbage collection runs (per `editing/006-no-root-statement-no-gc`).
pub fn merge_programs(base: &Program, patch: &Program) -> Program {
    let mut merged = base.clone();

    for name in &patch.order {
        let Some(stmt) = patch.statements.get(name) else {
            continue;
        };
        if matches!(stmt.expr, Expr::Null) {
            merged.statements.shift_remove(name);
            merged.order.retain(|n| n != name);
            merged.queries.shift_remove(name);
            merged.mutations.shift_remove(name);
            if let Some(raw_state) = name.strip_prefix('$') {
                merged.state_declarations.shift_remove(raw_state);
            }
        } else {
            merged.statements.insert(name.clone(), stmt.clone());
            if !merged.order.contains(name) {
                merged.order.push(name.clone());
            }
            if let Some(raw_state) = name.strip_prefix('$')
                && let Some(expr) = patch.state_declarations.get(raw_state)
            {
                merged
                    .state_declarations
                    .insert(raw_state.to_string(), expr.clone());
            }
            if let Some(q) = patch.queries.get(name) {
                merged.queries.insert(name.clone(), q.clone());
            } else {
                merged.queries.shift_remove(name);
            }
            if let Some(m) = patch.mutations.get(name) {
                merged.mutations.insert(name.clone(), m.clone());
            } else {
                merged.mutations.shift_remove(name);
            }
        }
    }

    if merged.statements.contains_key("root") {
        let reachable = collect_reachable(&merged, "root");
        let to_remove: Vec<String> = merged
            .order
            .iter()
            .filter(|k| {
                !k.starts_with('$')
                    && !reachable.contains(*k)
                    && !merged.queries.contains_key(*k)
                    && !merged.mutations.contains_key(*k)
            })
            .cloned()
            .collect();
        for key in to_remove {
            merged.statements.shift_remove(&key);
            merged.order.retain(|n| n != &key);
        }
    }

    merged
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    errors: Vec<ParseError>,
    saw_incomplete: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            pos: 0,
            errors: Vec::new(),
            saw_incomplete: false,
        }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek_kind(&self) -> Option<&TokenKind> {
        self.peek().map(|t| &t.kind)
    }

    fn peek_n_skip_newlines(&self, offset: usize) -> Option<&Token> {
        let mut idx = self.pos;
        let mut seen = 0;
        while idx < self.tokens.len() {
            if !matches!(self.tokens[idx].kind, TokenKind::Newline) {
                if seen == offset {
                    return Some(&self.tokens[idx]);
                }
                seen += 1;
            }
            idx += 1;
        }
        None
    }

    fn advance(&mut self) -> Option<&Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek_kind(), Some(TokenKind::Newline)) {
            self.pos += 1;
        }
    }

    fn at_statement_start(&self) -> bool {
        let first = self.peek_n_skip_newlines(0);
        let second = self.peek_n_skip_newlines(1);
        matches!(
            (first.map(|t| &t.kind), second.map(|t| &t.kind)),
            (
                Some(TokenKind::Ident(_) | TokenKind::StateIdent(_)),
                Some(TokenKind::Assign)
            )
        )
    }

    fn parse_program(&mut self) -> Program {
        let mut program = Program::default();

        loop {
            self.skip_newlines();
            let Some(tok) = self.peek().cloned() else {
                break;
            };

            let stmt_line = tok.line;
            let (id, is_dollar) = match &tok.kind {
                TokenKind::Ident(name) => (name.clone(), false),
                TokenKind::StateIdent(name) => (format!("${name}"), true),
                _ => {
                    self.skip_to_next_line();
                    continue;
                }
            };

            if !matches!(
                self.tokens.get(self.pos + 1).map(|t| &t.kind),
                Some(TokenKind::Assign)
            ) {
                if self.pos + 1 >= self.tokens.len() {
                    self.saw_incomplete = true;
                    break;
                }
                self.skip_to_next_line();
                continue;
            }

            self.pos += 2;
            self.skip_newlines();

            if self.peek().is_none() || self.at_statement_start() {
                self.saw_incomplete = true;
                continue;
            }

            let prev_incomplete = self.saw_incomplete;
            self.saw_incomplete = false;
            let expr = self.parse_expr(0);
            let stmt_incomplete = self.saw_incomplete;
            self.saw_incomplete = prev_incomplete || stmt_incomplete;

            // Per evaluation/012-kind-query-dollar-name: `$items = Query(...)` is a Query, NOT a `$state` declaration!
            let is_query = matches!(&expr, Expr::ComponentCall { name, .. } if name == "Query");
            let is_mutation =
                matches!(&expr, Expr::ComponentCall { name, .. } if name == "Mutation");
            let is_state = is_dollar && !is_query && !is_mutation;

            let kind = if is_query {
                StatementKind::Query
            } else if is_mutation {
                StatementKind::Mutation
            } else if is_state {
                StatementKind::State
            } else {
                classify_expr(&expr)
            };

            if is_state {
                let raw_name = id.trim_start_matches('$').to_string();
                program.state_declarations.insert(raw_name, expr.clone());
            } else if let Expr::ComponentCall { name, args } = &expr {
                if name == "Query" && !args.is_empty() {
                    program.queries.insert(
                        id.clone(),
                        QueryDecl {
                            statement_id: id.clone(),
                            tool_name: args[0].clone(),
                            args: args.get(1).cloned().unwrap_or(Expr::Object(Vec::new())),
                            defaults: args.get(2).cloned(),
                            refresh_secs: args.get(3).cloned(),
                        },
                    );
                } else if name == "Mutation" && !args.is_empty() {
                    program.mutations.insert(
                        id.clone(),
                        MutationDecl {
                            statement_id: id.clone(),
                            tool_name: args[0].clone(),
                            args: args.get(1).cloned().unwrap_or(Expr::Object(Vec::new())),
                        },
                    );
                }
            }

            let stmt = Statement {
                id: id.clone(),
                kind,
                expr,
                line: stmt_line,
                incomplete: stmt_incomplete,
            };

            let existed = program.statements.contains_key(&id);
            program.statements.insert(id.clone(), stmt);
            if !existed {
                program.order.push(id);
            }

            if matches!(self.peek_kind(), Some(TokenKind::Newline)) {
                self.pos += 1;
            }
        }

        program
    }

    fn skip_to_next_line(&mut self) {
        while let Some(tok) = self.peek() {
            let is_nl = matches!(tok.kind, TokenKind::Newline);
            self.pos += 1;
            if is_nl {
                break;
            }
        }
    }

    fn parse_expr(&mut self, min_prec: u8) -> Expr {
        let mut lhs = self.parse_unary();

        loop {
            let saved = self.pos;
            if matches!(self.peek_kind(), Some(TokenKind::Newline)) {
                self.skip_newlines();
                if self.at_statement_start()
                    || !matches!(
                        self.peek_kind(),
                        Some(
                            TokenKind::Question
                                | TokenKind::OrOr
                                | TokenKind::AndAnd
                                | TokenKind::Plus
                                | TokenKind::Dot
                        )
                    )
                {
                    self.pos = saved;
                    break;
                }
            }

            // Ternary operator
            if min_prec <= 1 && matches!(self.peek_kind(), Some(TokenKind::Question)) {
                self.pos += 1;
                self.skip_newlines();
                let then_branch = if self.peek().is_none() || self.at_statement_start() {
                    self.saw_incomplete = true;
                    Expr::Null
                } else {
                    self.parse_expr(0)
                };

                let saved_colon = self.pos;
                self.skip_newlines();
                let else_branch = if matches!(self.peek_kind(), Some(TokenKind::Colon)) {
                    self.pos += 1;
                    self.skip_newlines();
                    if self.peek().is_none() || self.at_statement_start() {
                        self.saw_incomplete = true;
                        Expr::Null
                    } else {
                        self.parse_expr(1)
                    }
                } else {
                    self.pos = saved_colon;
                    self.saw_incomplete = true;
                    Expr::Null
                };

                lhs = Expr::Ternary {
                    condition: Box::new(lhs),
                    then_branch: Box::new(then_branch),
                    else_branch: Box::new(else_branch),
                };
                continue;
            }

            let Some((op, prec)) = self.peek_binary_op() else {
                break;
            };
            if prec < min_prec {
                break;
            }
            self.pos += 1;
            self.skip_newlines();
            if self.peek().is_none() || self.at_statement_start() {
                self.saw_incomplete = true;
                break;
            }
            let rhs = self.parse_expr(prec + 1);
            lhs = Expr::Binary {
                op,
                left: Box::new(lhs),
                right: Box::new(rhs),
            };
        }

        lhs
    }

    fn peek_binary_op(&self) -> Option<(BinaryOp, u8)> {
        match self.peek_kind()? {
            TokenKind::OrOr => Some((BinaryOp::Or, 2)),
            TokenKind::AndAnd => Some((BinaryOp::And, 3)),
            TokenKind::EqEq => Some((BinaryOp::Eq, 4)),
            TokenKind::BangEq => Some((BinaryOp::Neq, 4)),
            TokenKind::Lt => Some((BinaryOp::Lt, 5)),
            TokenKind::Lte => Some((BinaryOp::Lte, 5)),
            TokenKind::Gt => Some((BinaryOp::Gt, 5)),
            TokenKind::Gte => Some((BinaryOp::Gte, 5)),
            TokenKind::Plus => Some((BinaryOp::Add, 6)),
            TokenKind::Minus => Some((BinaryOp::Sub, 6)),
            TokenKind::Star => Some((BinaryOp::Mul, 7)),
            TokenKind::Slash => Some((BinaryOp::Div, 7)),
            TokenKind::Percent => Some((BinaryOp::Mod, 7)),
            _ => None,
        }
    }

    fn parse_unary(&mut self) -> Expr {
        match self.peek_kind() {
            Some(TokenKind::Bang) => {
                self.pos += 1;
                let operand = self.parse_unary();
                Expr::Unary {
                    op: UnaryOp::Not,
                    operand: Box::new(operand),
                }
            }
            Some(TokenKind::Minus) => {
                self.pos += 1;
                if let Some(TokenKind::Number(n)) = self.peek_kind().cloned() {
                    self.pos += 1;
                    Expr::Number(-n)
                } else {
                    let operand = self.parse_unary();
                    Expr::Unary {
                        op: UnaryOp::Neg,
                        operand: Box::new(operand),
                    }
                }
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();

        loop {
            match self.peek_kind() {
                Some(TokenKind::Dot) => {
                    self.pos += 1;
                    match self.peek_kind().cloned() {
                        Some(TokenKind::Ident(field)) => {
                            self.pos += 1;
                            expr = Expr::Member {
                                object: Box::new(expr),
                                field,
                            };
                        }
                        Some(TokenKind::Number(n)) => {
                            self.pos += 1;
                            expr = Expr::Member {
                                object: Box::new(expr),
                                field: format!("{}", n.trunc() as i64),
                            };
                        }
                        Some(TokenKind::Bool(b)) => {
                            self.pos += 1;
                            expr = Expr::Member {
                                object: Box::new(expr),
                                field: b.to_string(),
                            };
                        }
                        Some(TokenKind::Null) => {
                            self.pos += 1;
                            expr = Expr::Member {
                                object: Box::new(expr),
                                field: "null".into(),
                            };
                        }
                        _ => {
                            self.saw_incomplete = true;
                            break;
                        }
                    }
                }
                Some(TokenKind::LBracket) => {
                    // Bracket index access: `rows[1]`, `o["k"]`, `m[1][0]`
                    self.pos += 1;
                    self.skip_newlines();
                    let index = if self.peek().is_none() || self.at_statement_start() {
                        self.saw_incomplete = true;
                        Expr::Null
                    } else {
                        self.parse_expr(0)
                    };
                    self.skip_newlines();
                    if matches!(self.peek_kind(), Some(TokenKind::RBracket)) {
                        self.pos += 1;
                    } else {
                        self.saw_incomplete = true;
                    }
                    expr = Expr::Index {
                        object: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                _ => break,
            }
        }

        expr
    }

    fn parse_primary(&mut self) -> Expr {
        let Some(tok) = self.peek().cloned() else {
            self.saw_incomplete = true;
            return Expr::Null;
        };

        match tok.kind {
            TokenKind::Null => {
                self.pos += 1;
                Expr::Null
            }
            TokenKind::Bool(b) => {
                self.pos += 1;
                Expr::Bool(b)
            }
            TokenKind::Number(n) => {
                self.pos += 1;
                Expr::Number(n)
            }
            TokenKind::String(s) => {
                self.pos += 1;
                Expr::String(s)
            }
            TokenKind::StateIdent(name) => {
                self.pos += 1;
                Expr::StateRef(name)
            }
            TokenKind::AtIdent(name) => {
                self.pos += 1;
                let args = if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    self.parse_arg_list()
                } else {
                    self.saw_incomplete = true;
                    Vec::new()
                };
                Expr::AtCall { name, args }
            }
            TokenKind::Ident(name) => {
                self.pos += 1;
                if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    let args = self.parse_arg_list();
                    Expr::ComponentCall { name, args }
                } else {
                    Expr::Ref(name)
                }
            }
            TokenKind::LParen => {
                self.pos += 1;
                self.skip_newlines();
                let inner = self.parse_expr(0);
                self.skip_newlines();
                if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
                    self.pos += 1;
                } else {
                    self.saw_incomplete = true;
                }
                inner
            }
            TokenKind::LBracket => self.parse_array(),
            TokenKind::LBrace => self.parse_object(),
            _ => {
                self.errors.push(ParseError::simple(
                    ErrorCode::SyntaxError,
                    format!("Unexpected token {:?} on line {}", tok.kind, tok.line),
                    None,
                    Some(tok.line),
                ));
                self.advance();
                Expr::Null
            }
        }
    }

    fn parse_arg_list(&mut self) -> Vec<Expr> {
        self.pos += 1;
        let mut args = Vec::new();

        loop {
            self.skip_newlines();
            match self.peek_kind() {
                None => {
                    self.saw_incomplete = true;
                    break;
                }
                Some(TokenKind::RParen) => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    if self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                    args.push(self.parse_expr(0));
                    self.skip_newlines();
                    if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                        self.pos += 1;
                    } else if matches!(self.peek_kind(), Some(TokenKind::RParen)) {
                        self.pos += 1;
                        break;
                    } else if self.peek().is_none() || self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                    // Otherwise allow comma-less recovery to next arg (per grammar/008).
                }
            }
        }

        args
    }

    fn parse_array(&mut self) -> Expr {
        self.pos += 1;
        let mut items = Vec::new();

        loop {
            self.skip_newlines();
            match self.peek_kind() {
                None => {
                    self.saw_incomplete = true;
                    break;
                }
                Some(TokenKind::RBracket) => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    if self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                    items.push(self.parse_expr(0));
                    self.skip_newlines();
                    if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                        self.pos += 1;
                    } else if matches!(self.peek_kind(), Some(TokenKind::RBracket)) {
                        self.pos += 1;
                        break;
                    } else if self.peek().is_none() || self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                    // Comma-less adjacent element recovery (per grammar/008 `[Table(...) Text("end"),]`).
                }
            }
        }

        Expr::Array(items)
    }

    fn parse_object(&mut self) -> Expr {
        self.pos += 1;
        let mut entries = Vec::new();

        loop {
            self.skip_newlines();
            let key = match self.peek_kind().cloned() {
                None => {
                    self.saw_incomplete = true;
                    break;
                }
                Some(TokenKind::RBrace) => {
                    self.pos += 1;
                    break;
                }
                Some(TokenKind::Ident(k)) | Some(TokenKind::String(k)) => {
                    self.pos += 1;
                    k
                }
                Some(TokenKind::StateIdent(k)) => {
                    self.pos += 1;
                    k
                }
                Some(TokenKind::Number(n)) => {
                    self.pos += 1;
                    format!("{}", n.trunc() as i64)
                }
                Some(TokenKind::Bool(b)) => {
                    self.pos += 1;
                    b.to_string()
                }
                Some(TokenKind::Null) => {
                    self.pos += 1;
                    "null".into()
                }
                _ => {
                    self.saw_incomplete = true;
                    break;
                }
            };

            self.skip_newlines();
            if matches!(self.peek_kind(), Some(TokenKind::Colon)) {
                self.pos += 1;
                self.skip_newlines();
                if self.peek().is_none() || self.at_statement_start() {
                    self.saw_incomplete = true;
                    entries.push((key, Expr::Null));
                    break;
                }
                let val = self.parse_expr(0);
                entries.push((key, val));
            } else {
                self.saw_incomplete = true;
                entries.push((key, Expr::Null));
            }

            self.skip_newlines();
            if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                self.pos += 1;
            } else if matches!(self.peek_kind(), Some(TokenKind::RBrace)) {
                self.pos += 1;
                break;
            } else if self.peek().is_none() || self.at_statement_start() {
                self.saw_incomplete = true;
                break;
            }
        }

        Expr::Object(entries)
    }
}

fn classify_expr(expr: &Expr) -> StatementKind {
    match expr {
        Expr::ComponentCall { name, .. } if name == "Query" => StatementKind::Query,
        Expr::ComponentCall { name, .. } if name == "Mutation" => StatementKind::Mutation,
        Expr::ComponentCall { name, .. } if name != "Action" => StatementKind::Component,
        _ => StatementKind::Value,
    }
}

/// Analyze unresolved references and orphaned statements for a given entry statement.
pub fn analyze_references_for_entry(
    program: &Program,
    entry: Option<&str>,
) -> (Vec<String>, Vec<String>) {
    let mut unresolved = Vec::new();
    let mut unresolved_seen = HashSet::new();

    for stmt in program.statements.values() {
        let mut loop_vars = HashSet::new();
        collect_unresolved(
            &stmt.expr,
            program,
            &mut loop_vars,
            &mut unresolved,
            &mut unresolved_seen,
        );
    }

    let orphaned = if let Some(entry_id) = entry {
        let reachable = collect_reachable(program, entry_id);
        program
            .order
            .iter()
            .filter(|k| {
                *k != entry_id
                    && !k.starts_with('$')
                    && !reachable.contains(*k)
                    && !program.queries.contains_key(*k)
                    && !program.mutations.contains_key(*k)
            })
            .cloned()
            .collect()
    } else {
        Vec::new()
    };

    (unresolved, orphaned)
}

fn analyze_references(program: &Program) -> (Vec<String>, Vec<String>) {
    let entry = if program.statements.contains_key("root") {
        Some("root")
    } else {
        None
    };
    analyze_references_for_entry(program, entry)
}

fn collect_unresolved(
    expr: &Expr,
    program: &Program,
    loop_vars: &mut HashSet<String>,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    match expr {
        Expr::Ref(name) => {
            if !loop_vars.contains(name)
                && !program.statements.contains_key(name)
                && seen.insert(name.clone())
            {
                out.push(name.clone());
            }
        }
        Expr::Array(items) => {
            for item in items {
                collect_unresolved(item, program, loop_vars, out, seen);
            }
        }
        Expr::Object(entries) => {
            for (_, v) in entries {
                collect_unresolved(v, program, loop_vars, out, seen);
            }
        }
        Expr::ComponentCall { args, .. } => {
            for a in args {
                collect_unresolved(a, program, loop_vars, out, seen);
            }
        }
        Expr::AtCall { name, args } => {
            if name == "Each" && args.len() >= 3 {
                collect_unresolved(&args[0], program, loop_vars, out, seen);
                let inserted = if let Expr::String(var) = &args[1] {
                    loop_vars.insert(var.clone());
                    Some(var.clone())
                } else {
                    None
                };
                collect_unresolved(&args[2], program, loop_vars, out, seen);
                if let Some(v) = inserted {
                    loop_vars.remove(&v);
                }
            } else {
                for a in args {
                    collect_unresolved(a, program, loop_vars, out, seen);
                }
            }
        }
        Expr::Member { object, .. } => {
            collect_unresolved(object, program, loop_vars, out, seen);
        }
        Expr::Index { object, index } => {
            collect_unresolved(object, program, loop_vars, out, seen);
            collect_unresolved(index, program, loop_vars, out, seen);
        }
        Expr::Unary { operand, .. } => {
            collect_unresolved(operand, program, loop_vars, out, seen);
        }
        Expr::Binary { left, right, .. } => {
            collect_unresolved(left, program, loop_vars, out, seen);
            collect_unresolved(right, program, loop_vars, out, seen);
        }
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_unresolved(condition, program, loop_vars, out, seen);
            collect_unresolved(then_branch, program, loop_vars, out, seen);
            collect_unresolved(else_branch, program, loop_vars, out, seen);
        }
        Expr::Null | Expr::Bool(_) | Expr::Number(_) | Expr::String(_) | Expr::StateRef(_) => {}
    }
}

/// Collect all `$variable` names referenced anywhere in a `Program` (for auto-declaration).
pub fn collect_referenced_state_vars(program: &Program) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for stmt in program.statements.values() {
        collect_state_vars_expr(&stmt.expr, program, &mut out, &mut seen);
    }
    out
}

fn collect_state_vars_expr(
    expr: &Expr,
    program: &Program,
    out: &mut Vec<String>,
    seen: &mut HashSet<String>,
) {
    match expr {
        Expr::StateRef(name) => {
            let full = format!("${name}");
            // Do not auto-declare a `$query` or `$mutation` as state.
            if !program.queries.contains_key(&full)
                && !program.mutations.contains_key(&full)
                && seen.insert(name.clone())
            {
                out.push(name.clone());
            }
        }
        Expr::Array(items) => items
            .iter()
            .for_each(|i| collect_state_vars_expr(i, program, out, seen)),
        Expr::Object(entries) => entries
            .iter()
            .for_each(|(_, v)| collect_state_vars_expr(v, program, out, seen)),
        Expr::ComponentCall { args, .. } | Expr::AtCall { args, .. } => args
            .iter()
            .for_each(|a| collect_state_vars_expr(a, program, out, seen)),
        Expr::Member { object, .. } => collect_state_vars_expr(object, program, out, seen),
        Expr::Index { object, index } => {
            collect_state_vars_expr(object, program, out, seen);
            collect_state_vars_expr(index, program, out, seen);
        }
        Expr::Unary { operand, .. } => collect_state_vars_expr(operand, program, out, seen),
        Expr::Binary { left, right, .. } => {
            collect_state_vars_expr(left, program, out, seen);
            collect_state_vars_expr(right, program, out, seen);
        }
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_state_vars_expr(condition, program, out, seen);
            collect_state_vars_expr(then_branch, program, out, seen);
            collect_state_vars_expr(else_branch, program, out, seen);
        }
        Expr::Null | Expr::Bool(_) | Expr::Number(_) | Expr::String(_) | Expr::Ref(_) => {}
    }
}

fn collect_reachable(program: &Program, entry: &str) -> HashSet<String> {
    let mut visited = HashSet::new();
    let mut stack = vec![entry.to_string()];

    while let Some(id) = stack.pop() {
        if !visited.insert(id.clone()) {
            continue;
        }
        if let Some(stmt) = program.statements.get(&id) {
            let mut refs = Vec::new();
            collect_refs(&stmt.expr, &mut refs);
            for r in refs {
                if !visited.contains(&r) {
                    stack.push(r);
                }
            }
        }
    }

    visited
}

fn collect_refs(expr: &Expr, out: &mut Vec<String>) {
    match expr {
        Expr::Ref(name) => out.push(name.clone()),
        Expr::StateRef(name) => out.push(format!("${name}")),
        Expr::Array(items) => items.iter().for_each(|i| collect_refs(i, out)),
        Expr::Object(entries) => entries.iter().for_each(|(_, v)| collect_refs(v, out)),
        Expr::ComponentCall { args, .. } | Expr::AtCall { args, .. } => {
            args.iter().for_each(|a| collect_refs(a, out));
        }
        Expr::Member { object, .. } => collect_refs(object, out),
        Expr::Index { object, index } => {
            collect_refs(object, out);
            collect_refs(index, out);
        }
        Expr::Unary { operand, .. } => collect_refs(operand, out),
        Expr::Binary { left, right, .. } => {
            collect_refs(left, out);
            collect_refs(right, out);
        }
        Expr::Ternary {
            condition,
            then_branch,
            else_branch,
        } => {
            collect_refs(condition, out);
            collect_refs(then_branch, out);
            collect_refs(else_branch, out);
        }
        Expr::Null | Expr::Bool(_) | Expr::Number(_) | Expr::String(_) => {}
    }
}
