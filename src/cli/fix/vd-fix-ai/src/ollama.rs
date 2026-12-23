//! Ollama HTTP client — local backend only (ADR 0020 Tier 2), `/api/generate`,
//! non-streaming.
//!
//! Tunables via `vdctl config set ollama.<field>`:
//! `model`, `url` or `host`, `temperature`, `timeout_secs`, `num_ctx`,
//! `num_predict` (max clamp for auto-sized predict).

use std::time::Duration;

use serde::{Deserialize, Serialize};
use vd_providers::{ProviderConfig, DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS};

#[derive(Debug, Clone)]
pub struct OllamaClient {
    host: String,
    temperature: f64,
    num_ctx: i32,
    /// Upper clamp for auto-sized `num_predict` (default 1400).
    num_predict_max: i32,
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
    temperature: f64,
    num_predict: i32,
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
        Self::with_settings(host, DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS, 4096, 1_400)
    }

    pub fn with_settings(
        host: impl Into<String>,
        temperature: f64,
        timeout_secs: u64,
        num_ctx: i32,
        num_predict_max: i32,
    ) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .build();
        Self {
            host: host.into().trim_end_matches('/').to_string(),
            temperature,
            num_ctx: num_ctx.max(1),
            num_predict_max: num_predict_max.max(384),
            agent,
        }
    }

    pub fn default_host() -> &'static str {
        "http://localhost:11434"
    }

    /// Resolve host + tunables from `providers.ollama` (`url` or `options.host`).
    pub fn from_config(project_root: Option<&std::path::Path>) -> Self {
        let Ok(providers) = vd_providers::load_providers(project_root) else {
            return Self::new(Self::default_host());
        };
        let cfg = providers
            .providers
            .get("ollama")
            .cloned()
            .unwrap_or_default();
        Self::from_provider_config(&cfg)
    }

    fn from_provider_config(cfg: &ProviderConfig) -> Self {
        let host = cfg
            .url
            .as_deref()
            .or_else(|| cfg.option_str("host"))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| Self::default_host())
            .to_string();
        let num_ctx = cfg
            .option_i64("num_ctx")
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(4096);
        let num_predict_max = cfg
            .option_i64("num_predict")
            .and_then(|n| i32::try_from(n).ok())
            .unwrap_or(1_400);
        Self::with_settings(
            host,
            cfg.temperature_or_default(),
            cfg.timeout_secs_or_default(),
            num_ctx,
            num_predict_max,
        )
    }

    pub fn host(&self) -> &str {
        &self.host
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
        let est_tokens = i32::try_from(input_chars).unwrap_or(i32::MAX) * 2 / 5;
        let est_tokens = est_tokens.max(1);
        let num_predict = (est_tokens + 128).clamp(384, self.num_predict_max);
        let body = GenerateRequest {
            model,
            prompt,
            stream: false,
            options: GenerateOptions {
                temperature: self.temperature,
                num_predict,
                num_ctx: self.num_ctx,
            },
        };

        let resp = self
            .agent
            .post(&url)
            .send_json(&body)
            .map_err(|e| match e {
                ureq::Error::Transport(t) => {
                    OllamaError::Unreachable(format!("{}: {t}", self.host))
                }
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
        let client = OllamaClient::new("http://127.0.0.1:1");
        let err = client.generate("m", "p", 10).unwrap_err();
        assert!(matches!(err, OllamaError::Unreachable(_)));
    }

    #[test]
    fn default_host_is_standard_ollama_port() {
        assert_eq!(OllamaClient::default_host(), "http://localhost:11434");
    }

    #[test]
    fn from_provider_config_prefers_url_then_host_option() {
        let mut cfg = ProviderConfig {
            url: Some("http://ollama.local:11434/".into()),
            ..ProviderConfig::default()
        };
        cfg.options
            .insert("temperature".into(), serde_json::json!(0.2));
        cfg.options
            .insert("num_ctx".into(), serde_json::json!(8192));
        let client = OllamaClient::from_provider_config(&cfg);
        assert_eq!(client.host(), "http://ollama.local:11434");
        assert!((client.temperature - 0.2).abs() < f64::EPSILON);
        assert_eq!(client.num_ctx, 8192);
    }
}
