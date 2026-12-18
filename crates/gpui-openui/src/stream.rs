use std::fmt;
use std::io::{BufRead, BufReader};
use std::thread;
use std::time::Duration;

use async_channel::{Receiver, unbounded};
use serde_json::{Value as JsonValue, json};

/// Maximum byte length allowed for a single SSE line (256 KiB) to prevent unbounded OOM.
pub const MAX_SSE_LINE_BYTES: usize = 256 * 1024;
const SSE_CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const SSE_RECV_RESPONSE_TIMEOUT: Duration = Duration::from_secs(60);
const SSE_RECV_BODY_TIMEOUT: Duration = Duration::from_secs(120);

/// Streaming event emitted by either a live SSE provider or the built-in Demo Streamer.
#[derive(Debug, Clone)]
pub enum StreamEvent {
    Chunk(String),
    Done,
    Error(String),
}

/// Supported live LLM streaming providers (all OpenAI-compatible SSE endpoints).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LlmProvider {
    OpenUIGateway,
    NebiusTokenFactory,
    OpenAI,
    Custom(String),
}

impl LlmProvider {
    pub fn display_name(&self) -> &str {
        match self {
            LlmProvider::OpenUIGateway => "OpenUI Gateway",
            LlmProvider::NebiusTokenFactory => "Nebius Token Factory",
            LlmProvider::OpenAI => "OpenAI",
            LlmProvider::Custom(name) => name.as_str(),
        }
    }
}

/// Configuration for streaming OpenUI Lang 1.0 over Server-Sent Events (SSE).
#[derive(Clone)]
pub struct SseClientConfig {
    pub provider: LlmProvider,
    pub endpoint: String,
    pub api_key: String,
    pub model: String,
    /// When `false` (default), non-loopback `http://` endpoints are rejected to prevent
    /// plaintext bearer-token transmission.
    pub allow_insecure_http: bool,
}

impl fmt::Debug for SseClientConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SseClientConfig")
            .field("provider", &self.provider)
            .field("endpoint", &self.endpoint)
            .field("api_key", &"[REDACTED]")
            .field("model", &self.model)
            .field("allow_insecure_http", &self.allow_insecure_http)
            .finish()
    }
}

struct ProviderEnvSpec {
    provider: LlmProvider,
    key_var: &'static str,
    url_var: &'static str,
    default_url: &'static str,
    model_var: &'static str,
    default_model: &'static str,
}

impl SseClientConfig {
    /// Detect the first configured provider from standard environment variables:
    /// 1. `THESYS_API_KEY` (OpenUI Gateway)
    /// 2. `NEBIUS_API_KEY` (Nebius Token Factory)
    /// 3. `OPENAI_API_KEY` (OpenAI)
    pub fn from_env() -> Option<Self> {
        let specs = [
            ProviderEnvSpec {
                provider: LlmProvider::OpenUIGateway,
                key_var: "THESYS_API_KEY",
                url_var: "OPENUI_GATEWAY_URL",
                default_url: "https://api.thesys.dev/v1",
                model_var: "OPENUI_MODEL",
                default_model: "openai/gpt-5",
            },
            ProviderEnvSpec {
                provider: LlmProvider::NebiusTokenFactory,
                key_var: "NEBIUS_API_KEY",
                url_var: "NEBIUS_API_URL",
                default_url: "https://api.tokenfactory.nebius.com/v1",
                model_var: "NEBIUS_MODEL",
                default_model: "deepseek-ai/DeepSeek-V4.1-Flash-1017",
            },
            ProviderEnvSpec {
                provider: LlmProvider::OpenAI,
                key_var: "OPENAI_API_KEY",
                url_var: "OPENAI_API_URL",
                default_url: "https://api.openai.com/v1",
                model_var: "OPENAI_MODEL",
                default_model: "gpt-4.1",
            },
        ];

        for spec in specs {
            if let Ok(raw_key) = std::env::var(spec.key_var) {
                let api_key = raw_key.trim().to_string();
                if !api_key.is_empty() {
                    let endpoint = std::env::var(spec.url_var)
                        .ok()
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| spec.default_url.into());
                    let model = std::env::var(spec.model_var)
                        .ok()
                        .map(|v| v.trim().to_string())
                        .filter(|v| !v.is_empty())
                        .unwrap_or_else(|| spec.default_model.into());
                    return Some(Self {
                        provider: spec.provider,
                        endpoint,
                        api_key,
                        model,
                        allow_insecure_http: false,
                    });
                }
            }
        }
        None
    }

    /// Resolve the concrete OpenAI-compatible `/chat/completions` POST URL whether
    /// `endpoint` is a base URL (e.g. `https://api.openai.com/v1`) or a full path.
    pub fn chat_completions_url(&self) -> String {
        let trimmed = self.endpoint.trim().trim_end_matches('/');
        if trimmed.ends_with("/chat/completions") {
            trimmed.to_string()
        } else {
            format!("{trimmed}/chat/completions")
        }
    }

    /// Validate that `endpoint` satisfies HTTPS-only transport policy (allowing explicit loopback
    /// `http://localhost`, `http://127.0.0.1`, or `http://[::1]` for local inference servers).
    /// Strictly rejects RFC 3986 userinfo (`@`) in the authority so spoofing such as
    /// `http://localhost:80@evil.com/v1` can never bypass HTTPS enforcement.
    pub fn validate_endpoint(&self) -> Result<(), String> {
        let ep = self.endpoint.trim();
        let uri: ureq::http::Uri = ep
            .parse()
            .map_err(|err| format!("Invalid SSE endpoint `{ep}`: {err}"))?;
        let scheme = uri
            .scheme_str()
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if scheme != "https" && scheme != "http" {
            return Err(format!(
                "Refusing SSE endpoint `{ep}`: unsupported scheme `{scheme}` (expected https or http)"
            ));
        }
        let Some(authority) = uri.authority() else {
            return Err(format!(
                "Refusing SSE endpoint `{ep}`: missing host authority"
            ));
        };
        if authority.as_str().contains('@') {
            return Err(format!(
                "Refusing SSE endpoint `{ep}`: URI userinfo (`@`) is forbidden"
            ));
        }
        let host = authority.host().to_ascii_lowercase();
        if host.is_empty() {
            return Err(format!("Refusing SSE endpoint `{ep}`: empty host"));
        }
        if scheme == "https" {
            return Ok(());
        }
        let is_loopback_http = matches!(host.as_str(), "localhost" | "127.0.0.1" | "[::1]");
        if is_loopback_http || self.allow_insecure_http {
            return Ok(());
        }
        Err(format!(
            "Refusing insecure SSE endpoint `{ep}`: HTTPS is required (set allow_insecure_http=true or use localhost)"
        ))
    }
}

/// Start an asynchronous SSE chat-completion stream on a background thread and return a
/// `Receiver<StreamEvent>` suitable for consumption directly inside GPUI `cx.spawn(...)`.
pub fn stream_chat_completion(
    config: SseClientConfig,
    system_prompt: String,
    user_prompt: String,
) -> Receiver<StreamEvent> {
    let (tx, rx) = unbounded();

    if let Err(err) = config.validate_endpoint() {
        let _ = tx.try_send(StreamEvent::Error(err));
        return rx;
    }

    thread::spawn(move || {
        let is_https = config
            .endpoint
            .trim()
            .to_ascii_lowercase()
            .starts_with("https://");
        let agent_cfg = ureq::Agent::config_builder()
            .https_only(is_https)
            .timeout_connect(Some(SSE_CONNECT_TIMEOUT))
            .timeout_recv_response(Some(SSE_RECV_RESPONSE_TIMEOUT))
            .timeout_recv_body(Some(SSE_RECV_BODY_TIMEOUT))
            .build();
        let agent: ureq::Agent = agent_cfg.into();

        let body = json!({
            "model": config.model,
            "stream": true,
            "temperature": 0.2,
            "messages": [
                { "role": "system", "content": system_prompt },
                { "role": "user", "content": user_prompt }
            ]
        });

        let post_url = config.chat_completions_url();
        let response = agent
            .post(&post_url)
            .header(
                "Authorization",
                &format!("Bearer {}", config.api_key.trim()),
            )
            .header("Content-Type", "application/json")
            .header("Accept", "text/event-stream")
            .send_json(body);

        let resp = match response {
            Ok(r) => r,
            Err(err) => {
                let _ = tx.send_blocking(StreamEvent::Error(format!(
                    "{} request failed: {err}",
                    config.provider.display_name()
                )));
                return;
            }
        };

        let mut reader = BufReader::new(resp.into_body().into_reader());
        let mut raw_buf = Vec::new();

        loop {
            if tx.is_closed() {
                return;
            }
            raw_buf.clear();
            match read_bounded_line(&mut reader, &mut raw_buf, MAX_SSE_LINE_BYTES) {
                Ok(0) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&raw_buf);
                    let trimmed = line.trim();
                    if trimmed.is_empty() || trimmed.starts_with(':') {
                        continue;
                    }
                    if let Some(payload) = trimmed.strip_prefix("data:") {
                        let data = payload.trim();
                        if data == "[DONE]" {
                            break;
                        }
                        if let Some(delta) = parse_sse_delta(data)
                            && !delta.is_empty()
                            && tx.send_blocking(StreamEvent::Chunk(delta)).is_err()
                        {
                            return;
                        }
                    }
                }
                Err(err) => {
                    let _ = tx.send_blocking(StreamEvent::Error(format!(
                        "{} stream I/O error: {err}",
                        config.provider.display_name()
                    )));
                    return;
                }
            }
        }

        let _ = tx.send_blocking(StreamEvent::Done);
    });

    rx
}

fn read_bounded_line<R: BufRead>(
    reader: &mut R,
    buf: &mut Vec<u8>,
    max_bytes: usize,
) -> std::io::Result<usize> {
    let mut total = 0usize;
    loop {
        let available = reader.fill_buf()?;
        if available.is_empty() {
            return Ok(total);
        }
        let (consume, found_nl) = match available.iter().position(|&b| b == b'\n') {
            Some(pos) => (pos + 1, true),
            None => (available.len(), false),
        };
        if total + consume > max_bytes {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!("SSE line exceeded maximum allowed size ({max_bytes} bytes)"),
            ));
        }
        buf.extend_from_slice(&available[..consume]);
        reader.consume(consume);
        total += consume;
        if found_nl {
            return Ok(total);
        }
    }
}

/// Parse an OpenAI-compatible SSE `data:` JSON chunk and extract `choices[0].delta.content`.
pub fn parse_sse_delta(json_payload: &str) -> Option<String> {
    let parsed: JsonValue = serde_json::from_str(json_payload).ok()?;
    parsed
        .get("choices")?
        .get(0)?
        .get("delta")?
        .get("content")?
        .as_str()
        .map(str::to_string)
}

/// Playback speed for the zero-key token-by-token Demo Streamer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreamSpeed {
    Slow,
    Normal,
    Fast,
    Instant,
}

impl StreamSpeed {
    pub fn delay(&self) -> Duration {
        match self {
            StreamSpeed::Slow => Duration::from_millis(28),
            StreamSpeed::Normal => Duration::from_millis(12),
            StreamSpeed::Fast => Duration::from_millis(4),
            StreamSpeed::Instant => Duration::ZERO,
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            StreamSpeed::Slow => "0.5x",
            StreamSpeed::Normal => "1x",
            StreamSpeed::Fast => "2.5x",
            StreamSpeed::Instant => "Instant",
        }
    }
}

/// Stream a local OpenUI Lang 1.0 program token-by-token into a `Receiver<StreamEvent>`,
/// allowing zero-key interactive streaming demos and automated tests.
pub fn stream_demo_program(source: &str, speed: StreamSpeed) -> Receiver<StreamEvent> {
    let (tx, rx) = unbounded();
    let owned = source.to_string();

    if speed == StreamSpeed::Instant {
        let _ = tx.try_send(StreamEvent::Chunk(owned));
        let _ = tx.try_send(StreamEvent::Done);
        return rx;
    }

    thread::spawn(move || {
        let chunks = split_into_llm_tokens(&owned);
        let delay = speed.delay();
        for chunk in chunks {
            if tx.send_blocking(StreamEvent::Chunk(chunk)).is_err() {
                return;
            }
            thread::sleep(delay);
        }
        let _ = tx.send_blocking(StreamEvent::Done);
    });

    rx
}

/// Split an OpenUI Lang program into realistic ~4–10 character LLM token slices.
pub fn split_into_llm_tokens(source: &str) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for ch in source.chars() {
        current.push(ch);
        let should_flush = ch == '\n'
            || ch == ','
            || ch == '('
            || ch == ')'
            || ch == '['
            || ch == ']'
            || current.len() >= 10;
        if should_flush {
            chunks.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        chunks.push(current);
    }
    chunks
}
