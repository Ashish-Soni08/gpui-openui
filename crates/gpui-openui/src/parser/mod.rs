mod analysis;
mod merge;
mod stream;

use std::time::Instant;

use crate::ast::{
    BinaryOp, ErrorCode, Expr, MutationDecl, ParseError, ParseMeta, ParseResult, Program,
    QueryDecl, Statement, StatementKind, UnaryOp,
};
use crate::lexer::{Token, TokenKind, extract_document, tokenize};

pub use analysis::{analyze_references_for_entry, collect_referenced_state_vars};
pub use merge::{format_program, merge_programs};
pub use stream::StreamingParser;

/// Maximum recursive expression nesting depth accepted by the parser.
pub const MAX_PARSE_DEPTH: usize = 128;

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
    let incomplete = lex.unterminated_string || p.saw_incomplete;

    let (unresolved, orphaned) = analysis::analyze_references(&program);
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

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
    depth: usize,
    depth_exceeded: bool,
    errors: Vec<ParseError>,
    saw_incomplete: bool,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self {
            tokens,
            pos: 0,
            depth: 0,
            depth_exceeded: false,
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

    fn record_depth_exceeded(&mut self) {
        if !self.depth_exceeded {
            self.depth_exceeded = true;
            let line = self.peek().map(|t| t.line);
            self.errors.push(ParseError::simple(
                ErrorCode::SyntaxError,
                format!("Maximum expression nesting depth ({MAX_PARSE_DEPTH}) exceeded"),
                None,
                line,
            ));
        }
        self.skip_to_next_line();
    }

    fn enter_depth(&mut self) -> bool {
        if self.depth >= MAX_PARSE_DEPTH {
            self.record_depth_exceeded();
            return false;
        }
        self.depth += 1;
        true
    }

    fn leave_depth(&mut self) {
        self.depth = self.depth.saturating_sub(1);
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
            self.depth = 0;
            self.depth_exceeded = false;
            let expr = self.parse_expr(0);
            let stmt_incomplete = self.saw_incomplete;
            self.saw_incomplete = prev_incomplete || stmt_incomplete;

            // Per evaluation/012-kind-query-dollar-name: `$items = Query(...)` is a Query, NOT `$state`.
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

            // Clear any prior classification for `id` so last-definition-wins leaves no stale metadata.
            program.queries.shift_remove(&id);
            program.mutations.shift_remove(&id);
            if let Some(raw_name) = id.strip_prefix('$') {
                program.state_declarations.shift_remove(raw_name);
            }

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

            program.statements.insert(id, stmt);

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
        if !self.enter_depth() {
            return Expr::Null;
        }
        let mut lhs = self.parse_unary();
        let mut chain_len = 0usize;

        loop {
            if self.depth_exceeded {
                break;
            }
            if self.depth + chain_len >= MAX_PARSE_DEPTH {
                self.record_depth_exceeded();
                break;
            }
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
                chain_len += 1;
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
            chain_len += 1;
        }

        self.leave_depth();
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
        if !self.enter_depth() {
            return Expr::Null;
        }
        let expr = match self.peek_kind() {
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
        };
        self.leave_depth();
        expr
    }

    fn parse_postfix(&mut self) -> Expr {
        let mut expr = self.parse_primary();
        let mut chain_len = 0usize;

        loop {
            if self.depth_exceeded {
                break;
            }
            match self.peek_kind() {
                Some(TokenKind::Dot) => {
                    chain_len += 1;
                    if self.depth + chain_len >= MAX_PARSE_DEPTH {
                        self.record_depth_exceeded();
                        break;
                    }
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
                    chain_len += 1;
                    if self.depth + chain_len >= MAX_PARSE_DEPTH {
                        self.record_depth_exceeded();
                        break;
                    }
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
                    self.parse_delimited_list(TokenKind::RParen)
                } else {
                    self.saw_incomplete = true;
                    Vec::new()
                };
                Expr::AtCall { name, args }
            }
            TokenKind::Ident(name) => {
                self.pos += 1;
                if matches!(self.peek_kind(), Some(TokenKind::LParen)) {
                    let args = self.parse_delimited_list(TokenKind::RParen);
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
            TokenKind::LBracket => Expr::Array(self.parse_delimited_list(TokenKind::RBracket)),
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

    fn parse_delimited_list(&mut self, closing: TokenKind) -> Vec<Expr> {
        self.pos += 1;
        let mut items = Vec::new();

        loop {
            if self.depth_exceeded {
                break;
            }
            self.skip_newlines();
            match self.peek_kind() {
                None => {
                    self.saw_incomplete = true;
                    break;
                }
                Some(k) if k == &closing => {
                    self.pos += 1;
                    break;
                }
                _ => {
                    if self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                    let before = self.pos;
                    items.push(self.parse_expr(0));
                    if self.pos == before {
                        self.advance();
                    }
                    self.skip_newlines();
                    if matches!(self.peek_kind(), Some(TokenKind::Comma)) {
                        self.pos += 1;
                    } else if self.peek_kind() == Some(&closing) {
                        self.pos += 1;
                        break;
                    } else if self.peek().is_none() || self.at_statement_start() {
                        self.saw_incomplete = true;
                        break;
                    }
                }
            }
        }

        items
    }

    fn parse_object(&mut self) -> Expr {
        self.pos += 1;
        let mut entries = Vec::new();

        loop {
            if self.depth_exceeded {
                break;
            }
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
