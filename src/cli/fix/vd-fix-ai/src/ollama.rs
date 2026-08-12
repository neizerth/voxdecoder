//! Ollama HTTP client — local backend only (ADR 0020 Tier 2), `/api/generate`,
//! non-streaming. `vd-postprocess`'s `validate_runner_type()` already recognizes
//! `"ollama"` as a known-but-unwired type string; this crate is the real wiring,
//! kept as its own binary rather than folded into that generic runner system
//! (see ADR 0020 Tier 2's own rationale).

use std::time::Duration;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct OllamaClient {
    host: String,
    agent: ureq::Agent,
}

#[derive(Debug, Serialize)]
struct GenerateRequest<'a> {
    model: &'a str,
    prompt: &'a str,
    stream: bool,
    options: GenerateOptions,
}

#[derive(Debug, Serialize)]
struct GenerateOptions {
    /// Keep edits local; high temperature invites paraphrase/summary.
    temperature: f64,
    /// Must be high enough to emit the full chunk, not a short synopsis.
    num_predict: i32,
    /// Match typical local Ollama `-c 4096` — avoids context-shift thrash.
    num_ctx: i32,
}

#[derive(Debug, Deserialize)]
struct GenerateResponse {
    response: String,
}

#[derive(Debug, thiserror::Error)]
pub enum OllamaError {
    #[error("cannot reach Ollama at {0} — is it running? (`ollama serve`)")]
    Unreachable(String),
    #[error("Ollama returned an error: {0}")]
    Backend(String),
    #[error("failed to parse Ollama response: {0}")]
    InvalidResponse(String),
}

impl OllamaClient {
    /// `host` like `http://localhost:11434` (no trailing slash).
    pub fn new(host: impl Into<String>) -> Self {
        let agent = ureq::AgentBuilder::new()
            // Per-chunk budget — a hung 8B call must not block for 10 minutes.
            .timeout(Duration::from_secs(120))
            .build();
        Self {
            host: host.into(),
            agent,
        }
    }

    pub fn default_host() -> &'static str {
        "http://localhost:11434"
    }

    /// One-shot, non-streaming generation. Returns the model's full response text.
    /// `input_chars` sizes `num_predict` so a full chunk rewrite can fit.
    pub fn generate(
        &self,
        model: &str,
        prompt: &str,
        input_chars: usize,
    ) -> Result<String, OllamaError> {
        let url = format!("{}/api/generate", self.host);
        // Cyrillic ≈ 2–3 chars/token. Enough headroom to rewrite the chunk;
        // too-low caps truncate mid-turn → accept_chunk rejects → wasted time.
        let est_tokens = (input_chars as i32 * 2 / 5).max(1);
        let num_predict = (est_tokens + 128).clamp(384, 1_400);
        let body = GenerateRequest {
            model,
            prompt,
            stream: false,
            options: GenerateOptions {
                temperature: 0.1,
                num_predict,
                num_ctx: 4096,
            },
        };

        let resp = self.agent.post(&url).send_json(&body).map_err(|e| match e {
            ureq::Error::Transport(t) => OllamaError::Unreachable(format!("{}: {t}", self.host)),
            ureq::Error::Status(code, resp) => {
                let text = resp.into_string().unwrap_or_default();
                OllamaError::Backend(format!("HTTP {code}: {text}"))
            }
        })?;

        let parsed: GenerateResponse = resp
            .into_json()
            .map_err(|e| OllamaError::InvalidResponse(e.to_string()))?;
        Ok(parsed.response)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;

    /// Minimal single-request mock server: reads one HTTP request, drains its
    /// body (an unread body can trigger a TCP RST under load and surface as a
    /// spurious client-side read error), replies with `body` as a 200 JSON
    /// response. Good enough to exercise the client's request/response wiring
    /// without a real Ollama.
    fn mock_server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut content_length: usize = 0;
                let mut line = String::new();
                loop {
                    line.clear();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 || line == "\r\n" {
                        break;
                    }
                    if let Some(v) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        content_length = v.trim().parse().unwrap_or(0);
                    }
                }
                let mut drained = vec![0u8; content_length];
                let _ = std::io::Read::read_exact(&mut reader, &mut drained);

                let mut writer = stream;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = writer.write_all(response.as_bytes());
                let _ = writer.flush();
                let _ = writer.shutdown(std::net::Shutdown::Write);
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn generate_parses_response_field() {
        let host = mock_server(r#"{"response":"cleaned text","done":true}"#);
        let client = OllamaClient::new(host);
        let out = client.generate("qwen2.5:3b", "prompt", 100).unwrap();
        assert_eq!(out, "cleaned text");
    }

    #[test]
    fn generate_unreachable_host_is_a_clear_error() {
        // Nothing listening on this port.
        let client = OllamaClient::new("http://127.0.0.1:1");
        let err = client.generate("m", "p", 10).unwrap_err();
        assert!(matches!(err, OllamaError::Unreachable(_)));
    }

    #[test]
    fn default_host_is_standard_ollama_port() {
        assert_eq!(OllamaClient::default_host(), "http://localhost:11434");
    }
}
