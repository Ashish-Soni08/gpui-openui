/// Token produced by the streaming-resilient OpenUI Lang 1.0 lexer.
#[derive(Debug, Clone, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Ident(String),
    StateIdent(String),
    AtIdent(String),
    String(String),
    Number(f64),
    Bool(bool),
    Null,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Question,
    Assign,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Bang,
    EqEq,
    BangEq,
    Lt,
    Lte,
    Gt,
    Gte,
    AndAnd,
    OrOr,
    Newline,
}

/// Result of unwrapping stored-message markers and fenced code blocks.
#[derive(Debug, Clone, PartialEq)]
pub struct ExtractedDocument {
    pub source: String,
    pub host_context: Option<serde_json::Value>,
    pub has_end_marker: bool,
    pub incomplete_fence: bool,
}

/// Unwrap OpenUI Lang 1.0 stored message markers (`]]>openui:content`, `]]>openui:context`,
/// `]]>openui:end`) and extract fenced OpenUI code blocks (` ```openui ` / ` ```openui-lang ` / ` ``` `)
/// when prose surrounds the program.
pub fn extract_document(raw: &str) -> ExtractedDocument {
    // Normalize CRLF -> LF.
    let normalized = raw.replace("\r\n", "\n");

    // Per 1.0 spec: a `]]>openui:content` marker in the middle of a line is moved onto its own line.
    let normalized = normalized.replace("]]>openui:content", "\n]]>openui:content");

    let mut has_markers = false;
    let mut active_section = "content";
    let mut content_sections: Vec<String> = Vec::new();
    let mut current_content = String::new();
    let mut context_buf = String::new();
    let mut has_end_marker = false;

    for line in normalized.lines() {
        if let Some(rest) = line.strip_prefix("]]>openui:") {
            has_markers = true;
            let section_name = rest.split(['?', ' ', '\t']).next().unwrap_or("");
            match section_name {
                "content" => {
                    if !current_content.is_empty() {
                        content_sections.push(std::mem::take(&mut current_content));
                    }
                    active_section = "content";
                }
                "context" => {
                    if !current_content.is_empty() {
                        content_sections.push(std::mem::take(&mut current_content));
                    }
                    active_section = "context";
                }
                "end" => {
                    has_end_marker = true;
                    active_section = "end";
                }
                _ => {}
            }
            continue;
        }

        match active_section {
            "content" => {
                if !current_content.is_empty() {
                    current_content.push('\n');
                }
                current_content.push_str(line);
            }
            "context" => {
                if !context_buf.is_empty() {
                    context_buf.push('\n');
                }
                context_buf.push_str(line);
            }
            _ => {}
        }
    }

    if !current_content.is_empty() {
        content_sections.push(current_content);
    }

    // Per 1.0 spec: with several `content` sections, the last one wins.
    let body = if has_markers {
        content_sections.pop().unwrap_or_default()
    } else {
        normalized
    };

    let host_context = if context_buf.trim().is_empty() {
        None
    } else {
        serde_json::from_str::<serde_json::Value>(context_buf.trim()).ok()
    };

    // Extract fenced code blocks if present (joining multiple blocks per conformance grammar/003).
    let (source, incomplete_fence) = extract_fenced_blocks(&body);

    ExtractedDocument {
        source,
        host_context,
        has_end_marker,
        incomplete_fence,
    }
}

fn extract_fenced_blocks(input: &str) -> (String, bool) {
    let mut blocks: Vec<String> = Vec::new();
    let mut in_fence = false;
    let mut current = String::new();
    let mut saw_any_fence = false;

    for line in input.lines() {
        let trimmed = line.trim();
        if let Some(after) = trimmed.strip_prefix("```") {
            if !in_fence {
                let lang = after.trim().to_ascii_lowercase();
                if lang.is_empty()
                    || lang == "openui"
                    || lang == "openui-lang"
                    || lang == "oui"
                    || lang == "lang"
                {
                    in_fence = true;
                    saw_any_fence = true;
                    current.clear();
                    continue;
                }
            } else if after.trim().is_empty() {
                in_fence = false;
                if !current.is_empty() {
                    blocks.push(std::mem::take(&mut current));
                }
                continue;
            }
        }

        if in_fence {
            if !current.is_empty() {
                current.push('\n');
            }
            current.push_str(line);
        }
    }

    if saw_any_fence {
        if in_fence && !current.is_empty() {
            blocks.push(current);
        }
        (blocks.join("\n"), in_fence)
    } else {
        (input.to_string(), false)
    }
}

/// Output of lexing an OpenUI Lang 1.0 source string.
#[derive(Debug, Clone)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    /// True if a string literal or escape sequence was still open at EOF.
    pub unterminated_string: bool,
}

/// Tokenize an OpenUI Lang 1.0 document with streaming resilience:
/// - Strips `//` line comments outside string literals
/// - Handles escape sequences (`\"`, `\\`, `\n`, `\t`, `\r`, `\uXXXX`)
/// - Safely recovers from truncated strings or trailing backslashes at EOF
pub fn tokenize(input: &str) -> LexOutput {
    let bytes = input.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut line = 1usize;
    let mut tokens = Vec::new();
    let mut unterminated_string = false;

    while i < len {
        let b = bytes[i];

        // Horizontal whitespace
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            continue;
        }

        // Newline
        if b == b'\n' {
            tokens.push(Token {
                kind: TokenKind::Newline,
                line,
            });
            line += 1;
            i += 1;
            continue;
        }

        // Line comment `// ...`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }

        // String literal `"..."` (or `'...'` for resilience)
        if b == b'"' || b == b'\'' {
            let quote = b;
            let start_line = line;
            i += 1;
            let mut out = String::new();
            let mut closed = false;

            while i < len {
                let ch = bytes[i];
                if ch == quote {
                    i += 1;
                    closed = true;
                    break;
                }
                if ch == b'\\' {
                    i += 1;
                    if i >= len {
                        // Truncated escape sequence at EOF during streaming.
                        unterminated_string = true;
                        break;
                    }
                    match bytes[i] {
                        b'"' => {
                            out.push('"');
                            i += 1;
                        }
                        b'\'' => {
                            out.push('\'');
                            i += 1;
                        }
                        b'\\' => {
                            out.push('\\');
                            i += 1;
                        }
                        b'n' => {
                            out.push('\n');
                            i += 1;
                        }
                        b'r' => {
                            out.push('\r');
                            i += 1;
                        }
                        b't' => {
                            out.push('\t');
                            i += 1;
                        }
                        b'/' => {
                            out.push('/');
                            i += 1;
                        }
                        b'u' => {
                            i += 1;
                            if i + 4 <= len {
                                let hex = &input[i..i + 4];
                                if let Ok(code) = u32::from_str_radix(hex, 16)
                                    && let Some(c) = char::from_u32(code)
                                {
                                    out.push(c);
                                    i += 4;
                                    continue;
                                }
                            } else {
                                // Partial \uXX at end of streaming chunk.
                                unterminated_string = true;
                                i = len;
                                break;
                            }
                        }
                        other => {
                            out.push(other as char);
                            i += 1;
                        }
                    }
                } else {
                    if ch == b'\n' {
                        line += 1;
                    }
                    // Decode UTF-8 char properly.
                    if let Some(c) = input[i..].chars().next() {
                        out.push(c);
                        i += c.len_utf8();
                    } else {
                        break;
                    }
                }
            }

            if !closed {
                unterminated_string = true;
            }
            tokens.push(Token {
                kind: TokenKind::String(out),
                line: start_line,
            });
            continue;
        }

        // Number literal (`42`, `3.14`, `1e5`)
        if b.is_ascii_digit() {
            let start = i;
            while i < len && bytes[i].is_ascii_digit() {
                i += 1;
            }
            if i < len && bytes[i] == b'.' && i + 1 < len && bytes[i + 1].is_ascii_digit() {
                i += 1;
                while i < len && bytes[i].is_ascii_digit() {
                    i += 1;
                }
            }
            if i < len && (bytes[i] == b'e' || bytes[i] == b'E') {
                let exp_pos = i;
                i += 1;
                if i < len && (bytes[i] == b'+' || bytes[i] == b'-') {
                    i += 1;
                }
                if i < len && bytes[i].is_ascii_digit() {
                    while i < len && bytes[i].is_ascii_digit() {
                        i += 1;
                    }
                } else {
                    i = exp_pos;
                }
            }
            if let Ok(n) = input[start..i].parse::<f64>() {
                tokens.push(Token {
                    kind: TokenKind::Number(n),
                    line,
                });
            }
            continue;
        }

        // Reactive state identifier (`$days`)
        if b == b'$' && i + 1 < len && is_ident_start(bytes[i + 1]) {
            i += 1;
            let start = i;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::StateIdent(input[start..i].to_string()),
                line,
            });
            continue;
        }

        // `@Function` or `@Action` identifier (`@Count`, `@ToAssistant`)
        if b == b'@' && i + 1 < len && is_ident_start(bytes[i + 1]) {
            i += 1;
            let start = i;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            tokens.push(Token {
                kind: TokenKind::AtIdent(input[start..i].to_string()),
                line,
            });
            continue;
        }

        // Identifier or keyword (`true`, `false`, `null`)
        if is_ident_start(b) {
            let start = i;
            while i < len && is_ident_continue(bytes[i]) {
                i += 1;
            }
            let text = &input[start..i];
            let kind = match text {
                "true" => TokenKind::Bool(true),
                "false" => TokenKind::Bool(false),
                "null" => TokenKind::Null,
                _ => TokenKind::Ident(text.to_string()),
            };
            tokens.push(Token { kind, line });
            continue;
        }

        // Two-character operators
        if i + 1 < len {
            let two = (b, bytes[i + 1]);
            let two_kind = match two {
                (b'=', b'=') => Some(TokenKind::EqEq),
                (b'!', b'=') => Some(TokenKind::BangEq),
                (b'<', b'=') => Some(TokenKind::Lte),
                (b'>', b'=') => Some(TokenKind::Gte),
                (b'&', b'&') => Some(TokenKind::AndAnd),
                (b'|', b'|') => Some(TokenKind::OrOr),
                _ => None,
            };
            if let Some(kind) = two_kind {
                tokens.push(Token { kind, line });
                i += 2;
                continue;
            }
        }

        // Single-character punctuation & operators
        let one_kind = match b {
            b'(' => Some(TokenKind::LParen),
            b')' => Some(TokenKind::RParen),
            b'[' => Some(TokenKind::LBracket),
            b']' => Some(TokenKind::RBracket),
            b'{' => Some(TokenKind::LBrace),
            b'}' => Some(TokenKind::RBrace),
            b',' => Some(TokenKind::Comma),
            b':' => Some(TokenKind::Colon),
            b'.' => Some(TokenKind::Dot),
            b'?' => Some(TokenKind::Question),
            b'=' => Some(TokenKind::Assign),
            b'+' => Some(TokenKind::Plus),
            b'-' => Some(TokenKind::Minus),
            b'*' => Some(TokenKind::Star),
            b'/' => Some(TokenKind::Slash),
            b'%' => Some(TokenKind::Percent),
            b'!' => Some(TokenKind::Bang),
            b'<' => Some(TokenKind::Lt),
            b'>' => Some(TokenKind::Gt),
            _ => None,
        };

        if let Some(kind) = one_kind {
            tokens.push(Token { kind, line });
        }
        // Unknown characters are skipped cleanly per grammar resilience rules.
        i += 1;
    }

    LexOutput {
        tokens,
        unterminated_string,
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}
