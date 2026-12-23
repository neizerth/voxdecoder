//! Anthropic Messages API client — optional Tier 2 backend.
//!
//! `--backend anthropic` / `claude`. Same credential surface as ADR 0022
//! cloud postprocess (`providers.anthropic.credentials` /
//! `VOXDECODER_ANTHROPIC_API_KEY`).
//!
//! Tunables via `vdctl config set anthropic.<field>`:
//! `model`, `url`, `temperature`, `timeout_secs`, `max_tokens`.

use std::time::Duration;

use serde::Serialize;
use vd_providers::{ProviderConfig, DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS};

#[derive(Debug, Clone)]
pub struct AnthropicClient {
    api_key: String,
    messages_url: String,
    temperature: f64,
    /// When set, used as a fixed max_tokens instead of the input-based formula.
    max_tokens: Option<u32>,
    agent: ureq::Agent,
}

#[derive(Debug, thiserror::Error)]
pub enum AnthropicError {
    #[error("no Anthropic credential found — set VOXDECODER_ANTHROPIC_API_KEY, or providers.anthropic.credentials.default in voxdecoder.config.json (global ~/.config/voxdecoder/config.json or local next to .voxdecoder/)")]
    MissingCredential,
    #[error("cannot reach Anthropic at {0}: {1}")]
    Unreachable(String, String),
    #[error("Anthropic returned an error: {0}")]
    Backend(String),
    #[error("failed to parse Anthropic response: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct MessagesRequest<'a> {
    model: &'a str,
    max_tokens: u32,
    temperature: f64,
    messages: [ChatMessage<'a>; 1],
}

impl AnthropicClient {
    pub fn default_messages_url() -> &'static str {
        "https://api.anthropic.com/v1/messages"
    }

    pub fn new(api_key: impl Into<String>) -> Self {
        Self::with_settings(
            api_key,
            Self::default_messages_url(),
            DEFAULT_TEMPERATURE,
            DEFAULT_TIMEOUT_SECS,
            None,
        )
    }

    pub fn with_url(api_key: impl Into<String>, messages_url: impl Into<String>) -> Self {
        Self::with_settings(
            api_key,
            messages_url,
            DEFAULT_TEMPERATURE,
            DEFAULT_TIMEOUT_SECS,
            None,
        )
    }

    pub fn with_settings(
        api_key: impl Into<String>,
        messages_url: impl Into<String>,
        temperature: f64,
        timeout_secs: u64,
        max_tokens: Option<u32>,
    ) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .build();
        Self {
            api_key: api_key.into(),
            messages_url: messages_url.into(),
            temperature,
            max_tokens,
            agent,
        }
    }

    pub fn from_config(project_root: Option<&std::path::Path>) -> Result<Self, AnthropicError> {
        let providers = vd_providers::load_providers(project_root)
            .map_err(|_| AnthropicError::MissingCredential)?;
        let api_key = vd_providers::resolve_api_key(&providers, "anthropic", "default")
            .ok_or(AnthropicError::MissingCredential)?;
        let cfg = providers
            .providers
            .get("anthropic")
            .cloned()
            .unwrap_or_default();
        Ok(Self::from_provider_config(api_key, &cfg))
    }

    fn from_provider_config(api_key: String, cfg: &ProviderConfig) -> Self {
        let messages_url = cfg
            .url
            .clone()
            .unwrap_or_else(|| Self::default_messages_url().to_string());
        let max_tokens = cfg
            .option_u64("max_tokens")
            .and_then(|n| u32::try_from(n).ok());
        Self::with_settings(
            api_key,
            messages_url,
            cfg.temperature_or_default(),
            cfg.timeout_secs_or_default(),
            max_tokens,
        )
    }

    pub fn generate(
        &self,
        model: &str,
        prompt: &str,
        input_chars: usize,
    ) -> Result<String, AnthropicError> {
        let max_tokens = self
            .max_tokens
            .unwrap_or_else(|| ((input_chars as u32 * 2 / 5) + 128).clamp(512, 8192));
        let body = MessagesRequest {
            model,
            max_tokens,
            temperature: self.temperature,
            messages: [ChatMessage {
                role: "user",
                content: prompt,
            }],
        };
        let resp = self
            .agent
            .post(&self.messages_url)
            .set("x-api-key", &self.api_key)
            .set("anthropic-version", "2023-06-01")
            .set("content-type", "application/json")
            .send_json(&body)
            .map_err(|e| match e {
                ureq::Error::Transport(t) => {
                    AnthropicError::Unreachable(self.messages_url.clone(), t.to_string())
                }
                ureq::Error::Status(code, resp) => {
                    let text = resp.into_string().unwrap_or_default();
                    AnthropicError::Backend(format!("HTTP {code}: {text}"))
                }
            })?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|e| AnthropicError::InvalidResponse(e.to_string()))?;
        v.pointer("/content/0/text")
            .and_then(|c| c.as_str())
            .map(str::to_string)
            .ok_or_else(|| {
                AnthropicError::InvalidResponse(format!("unexpected response shape: {v}"))
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::thread;

    fn mock_server(body: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((stream, _)) = listener.accept() {
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut content_length = 0usize;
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
                let _ = reader.read_exact(&mut drained);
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
    fn generate_parses_messages_response() {
        let url = mock_server(r#"{"content":[{"type":"text","text":"cleaned text"}]}"#);
        let client = AnthropicClient::with_url("sk-ant-test", format!("{url}/v1/messages"));
        let out = client
            .generate("claude-3-5-sonnet-latest", "prompt", 100)
            .unwrap();
        assert_eq!(out, "cleaned text");
    }

    #[test]
    fn unreachable_endpoint_is_a_clear_error() {
        let client = AnthropicClient::with_url("sk-ant-test", "http://127.0.0.1:1");
        let err = client
            .generate("claude-3-5-sonnet-latest", "p", 10)
            .unwrap_err();
        assert!(matches!(err, AnthropicError::Unreachable(..)));
    }

    #[test]
    fn default_url_is_anthropic_messages() {
        assert!(AnthropicClient::default_messages_url().contains("api.anthropic.com"));
        assert!(AnthropicClient::default_messages_url().ends_with("/v1/messages"));
    }

    #[test]
    fn from_provider_config_applies_tunables() {
        let mut cfg = ProviderConfig::default();
        cfg.options
            .insert("temperature".into(), serde_json::json!(0.3));
        cfg.options
            .insert("max_tokens".into(), serde_json::json!(4096));
        let client = AnthropicClient::from_provider_config("k".into(), &cfg);
        assert!((client.temperature - 0.3).abs() < f64::EPSILON);
        assert_eq!(client.max_tokens, Some(4096));
    }
}
