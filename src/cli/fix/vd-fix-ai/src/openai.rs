//! OpenAI cloud HTTP client — default Tier 2 backend for `vd-fix-ai`.
//!
//! Overridable via `vdctl config set fix-ai.backend`. Chat Completions
//! (`/v1/chat/completions`), same credential surface as ADR 0022 cloud
//! postprocess (`providers.openai.credentials` / `VOXDECODER_OPENAI_API_KEY`).
//!
//! Tunables via `vdctl config set openai.<field>`:
//! `model`, `url`, `temperature`, `timeout_secs`, `max_tokens`.

use std::time::Duration;

use serde::Serialize;
use vd_providers::{ProviderConfig, DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS};

#[derive(Debug, Clone)]
pub struct OpenAiClient {
    api_key: String,
    chat_url: String,
    temperature: f64,
    max_tokens: Option<u32>,
    agent: ureq::Agent,
}

#[derive(Debug, thiserror::Error)]
pub enum OpenAiError {
    #[error("no OpenAI credential found — set VOXDECODER_OPENAI_API_KEY, or providers.openai.credentials.default in voxdecoder.config.json (global ~/.config/voxdecoder/config.json or local next to .voxdecoder/)")]
    MissingCredential,
    #[error("cannot reach OpenAI at {0}: {1}")]
    Unreachable(String, String),
    #[error("OpenAI returned an error: {0}")]
    Backend(String),
    #[error("failed to parse OpenAI response: {0}")]
    InvalidResponse(String),
}

#[derive(Debug, Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Debug, Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: [ChatMessage<'a>; 1],
    temperature: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
}

impl OpenAiClient {
    pub fn default_chat_url() -> &'static str {
        "https://api.openai.com/v1/chat/completions"
    }

    pub fn new(api_key: impl Into<String>) -> Self {
        Self::with_settings(
            api_key,
            Self::default_chat_url(),
            DEFAULT_TEMPERATURE,
            DEFAULT_TIMEOUT_SECS,
            None,
        )
    }

    pub fn with_url(api_key: impl Into<String>, chat_url: impl Into<String>) -> Self {
        Self::with_settings(
            api_key,
            chat_url,
            DEFAULT_TEMPERATURE,
            DEFAULT_TIMEOUT_SECS,
            None,
        )
    }

    pub fn with_settings(
        api_key: impl Into<String>,
        chat_url: impl Into<String>,
        temperature: f64,
        timeout_secs: u64,
        max_tokens: Option<u32>,
    ) -> Self {
        let agent = ureq::AgentBuilder::new()
            .timeout(Duration::from_secs(timeout_secs.max(1)))
            .build();
        Self {
            api_key: api_key.into(),
            chat_url: chat_url.into(),
            temperature,
            max_tokens,
            agent,
        }
    }

    /// Resolve credentials + tunables from `providers.openai`.
    pub fn from_config(project_root: Option<&std::path::Path>) -> Result<Self, OpenAiError> {
        let providers = vd_providers::load_providers(project_root)
            .map_err(|_| OpenAiError::MissingCredential)?;
        let api_key = vd_providers::resolve_api_key(&providers, "openai", "default")
            .ok_or(OpenAiError::MissingCredential)?;
        let cfg = providers
            .providers
            .get("openai")
            .cloned()
            .unwrap_or_default();
        Ok(Self::from_provider_config(api_key, &cfg))
    }

    fn from_provider_config(api_key: String, cfg: &ProviderConfig) -> Self {
        let chat_url = cfg
            .url
            .clone()
            .unwrap_or_else(|| Self::default_chat_url().to_string());
        let max_tokens = cfg
            .option_u64("max_tokens")
            .and_then(|n| u32::try_from(n).ok());
        Self::with_settings(
            api_key,
            chat_url,
            cfg.temperature_or_default(),
            cfg.timeout_secs_or_default(),
            max_tokens,
        )
    }

    pub fn generate(
        &self,
        model: &str,
        prompt: &str,
        _input_chars: usize,
    ) -> Result<String, OpenAiError> {
        let body = ChatRequest {
            model,
            messages: [ChatMessage {
                role: "user",
                content: prompt,
            }],
            temperature: self.temperature,
            max_tokens: self.max_tokens,
        };
        let auth = format!("Bearer {}", self.api_key);
        let resp = self
            .agent
            .post(&self.chat_url)
            .set("Authorization", &auth)
            .send_json(&body)
            .map_err(|e| match e {
                ureq::Error::Transport(t) => {
                    OpenAiError::Unreachable(self.chat_url.clone(), t.to_string())
                }
                ureq::Error::Status(code, resp) => {
                    let text = resp.into_string().unwrap_or_default();
                    OpenAiError::Backend(format!("HTTP {code}: {text}"))
                }
            })?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|e| OpenAiError::InvalidResponse(e.to_string()))?;
        v.pointer("/choices/0/message/content")
            .and_then(|c| c.as_str())
            .map(str::to_string)
            .ok_or_else(|| OpenAiError::InvalidResponse(format!("unexpected response shape: {v}")))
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
    fn generate_parses_chat_completions_response() {
        let chat = mock_server(r#"{"choices":[{"message":{"content":"cleaned text"}}]}"#);
        let client = OpenAiClient::with_url("sk-test", format!("{chat}/v1/chat/completions"));
        let out = client.generate("gpt-4o", "prompt", 100).unwrap();
        assert_eq!(out, "cleaned text");
    }

    #[test]
    fn unreachable_chat_endpoint_is_a_clear_error() {
        let client = OpenAiClient::with_url("sk-test", "http://127.0.0.1:1");
        let err = client.generate("gpt-4o", "p", 10).unwrap_err();
        assert!(matches!(err, OpenAiError::Unreachable(..)));
    }

    #[test]
    fn default_url_is_openai_chat_completions() {
        assert!(OpenAiClient::default_chat_url().contains("api.openai.com"));
        assert!(OpenAiClient::default_chat_url().ends_with("/v1/chat/completions"));
    }

    #[test]
    fn from_provider_config_applies_tunables() {
        let mut cfg = ProviderConfig {
            url: Some("https://example.com/v1/chat/completions".into()),
            ..ProviderConfig::default()
        };
        cfg.options
            .insert("temperature".into(), serde_json::json!(0.4));
        cfg.options
            .insert("timeout_secs".into(), serde_json::json!(30));
        cfg.options
            .insert("max_tokens".into(), serde_json::json!(1024));
        let client = OpenAiClient::from_provider_config("k".into(), &cfg);
        assert_eq!(client.chat_url, "https://example.com/v1/chat/completions");
        assert!((client.temperature - 0.4).abs() < f64::EPSILON);
        assert_eq!(client.max_tokens, Some(1024));
    }
}
