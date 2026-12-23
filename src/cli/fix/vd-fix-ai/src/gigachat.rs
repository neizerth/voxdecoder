//! GigaChat cloud HTTP client — optional Tier 2 backend (`--backend gigachat`).
//!
//! OAuth2 client-credentials exchange (static "Authorization key" → short-lived
//! Bearer token) mirrors the proven flow already shipped in `vd-postprocess`.
//! Credential resolution reuses `vd_providers` (same
//! `providers.gigachat.credentials` / `VOXDECODER_GIGACHAT_API_KEY` as ADR
//! 0022). Tunables via `vdctl config set gigachat.<field>`: `model`, `url`,
//! `oauth_url`, `scope`, `temperature`, `timeout_secs`.

use std::sync::Arc;
use std::time::Duration;

use serde::Serialize;
use vd_providers::{ProviderConfig, DEFAULT_TEMPERATURE, DEFAULT_TIMEOUT_SECS};

/// Minzdrav/Sber root+sub CA (Russian Trusted Root CA), needed because
/// GigaChat's endpoints are signed by it and it isn't in Mozilla's public CA
/// list (`webpki-roots`) that `ureq`/rustls trust by default. Embedded
/// rather than relying on the OS trust store — rustls (unlike native-tls)
/// never reads the system keychain, so installing the cert there (a common
/// first troubleshooting step) doesn't actually help this client.
const SBER_ROOT_CA_PEM: &[u8] = include_bytes!("../sber_root_ca.pem");
const SBER_SUB_CA_PEM: &[u8] = include_bytes!("../sber_sub_ca.pem");

fn sber_trusting_agent(timeout_secs: u64) -> ureq::Agent {
    let mut roots = rustls::RootCertStore::empty();
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
    for pem in [SBER_ROOT_CA_PEM, SBER_SUB_CA_PEM] {
        for cert in rustls_pemfile::certs(&mut &pem[..]).flatten() {
            let _ = roots.add(cert);
        }
    }
    let tls_config = rustls::ClientConfig::builder()
        .with_root_certificates(roots)
        .with_no_client_auth();
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs.max(1)))
        .tls_config(Arc::new(tls_config))
        .build()
}

#[derive(Debug, Clone)]
pub struct GigaChatClient {
    auth_key: String,
    oauth_url: String,
    scope: String,
    chat_url: String,
    temperature: f64,
    agent: ureq::Agent,
}

#[derive(Debug, thiserror::Error)]
pub enum GigaChatError {
    #[error("no GigaChat credential found — set VOXDECODER_GIGACHAT_API_KEY, or providers.gigachat.credentials.default in voxdecoder.config.json (global ~/.config/voxdecoder/config.json or local next to .voxdecoder/)")]
    MissingCredential,
    #[error("GigaChat OAuth exchange failed ({0}) — a real deployment commonly needs the Sber/Minzdrav root CA trusted; a TLS error here is the likely cause, not a bad request shape")]
    Oauth(String),
    #[error("cannot reach GigaChat at {0}: {1}")]
    Unreachable(String, String),
    #[error("GigaChat returned an error: {0}")]
    Backend(String),
    #[error("failed to parse GigaChat response: {0}")]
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
}

impl GigaChatClient {
    pub fn default_oauth_url() -> &'static str {
        "https://ngw.devices.sberbank.ru:9443/api/v2/oauth"
    }

    pub fn default_chat_url() -> &'static str {
        "https://gigachat.devices.sberbank.ru/api/v1/chat/completions"
    }

    pub fn default_scope() -> &'static str {
        "GIGACHAT_API_PERS"
    }

    pub fn new(auth_key: impl Into<String>) -> Self {
        Self::with_endpoints(
            auth_key,
            Self::default_oauth_url(),
            Self::default_chat_url(),
            Self::default_scope(),
        )
    }

    pub fn with_endpoints(
        auth_key: impl Into<String>,
        oauth_url: impl Into<String>,
        chat_url: impl Into<String>,
        scope: impl Into<String>,
    ) -> Self {
        Self::with_settings(
            auth_key,
            oauth_url,
            chat_url,
            scope,
            DEFAULT_TEMPERATURE,
            DEFAULT_TIMEOUT_SECS,
        )
    }

    pub fn with_settings(
        auth_key: impl Into<String>,
        oauth_url: impl Into<String>,
        chat_url: impl Into<String>,
        scope: impl Into<String>,
        temperature: f64,
        timeout_secs: u64,
    ) -> Self {
        Self {
            auth_key: auth_key.into(),
            oauth_url: oauth_url.into(),
            scope: scope.into(),
            chat_url: chat_url.into(),
            temperature,
            agent: sber_trusting_agent(timeout_secs),
        }
    }

    /// Resolve credentials + tunables from `providers.gigachat`.
    pub fn from_config(project_root: Option<&std::path::Path>) -> Result<Self, GigaChatError> {
        let providers = vd_providers::load_providers(project_root)
            .map_err(|_| GigaChatError::MissingCredential)?;
        let api_key = vd_providers::resolve_api_key(&providers, "gigachat", "default")
            .ok_or(GigaChatError::MissingCredential)?;
        let cfg = providers
            .providers
            .get("gigachat")
            .cloned()
            .unwrap_or_default();
        Ok(Self::from_provider_config(api_key, &cfg))
    }

    fn from_provider_config(api_key: String, cfg: &ProviderConfig) -> Self {
        let chat_url = cfg
            .url
            .clone()
            .unwrap_or_else(|| Self::default_chat_url().to_string());
        let oauth_url = cfg
            .option_str("oauth_url")
            .map(str::to_string)
            .unwrap_or_else(|| Self::default_oauth_url().to_string());
        let scope = cfg
            .option_str("scope")
            .map(str::to_string)
            .unwrap_or_else(|| Self::default_scope().to_string());
        Self::with_settings(
            api_key,
            oauth_url,
            chat_url,
            scope,
            cfg.temperature_or_default(),
            cfg.timeout_secs_or_default(),
        )
    }

    fn oauth_token(&self) -> Result<String, GigaChatError> {
        let rq_uid = format!(
            "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
            (rand_u64() & 0xffff_ffff) as u32,
            (rand_u64() & 0xffff) as u16,
            (rand_u64() & 0xffff) as u16,
            (rand_u64() & 0xffff) as u16,
            rand_u64() & 0xffff_ffff_ffff
        );
        let auth = format!("Basic {}", self.auth_key);
        let resp = self
            .agent
            .post(&self.oauth_url)
            .set("Authorization", &auth)
            .set("RqUID", &rq_uid)
            .set("Content-Type", "application/x-www-form-urlencoded")
            .send_form(&[("scope", &self.scope)])
            .map_err(|e| GigaChatError::Oauth(e.to_string()))?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|e| GigaChatError::Oauth(e.to_string()))?;
        v.get("access_token")
            .and_then(|t| t.as_str())
            .map(str::to_string)
            .ok_or_else(|| GigaChatError::Oauth("no access_token in response".into()))
    }

    /// One-shot generation. Signature matches the other fix-ai backends.
    pub fn generate(
        &self,
        model: &str,
        prompt: &str,
        _input_chars: usize,
    ) -> Result<String, GigaChatError> {
        let access_token = self.oauth_token()?;
        let body = ChatRequest {
            model,
            messages: [ChatMessage {
                role: "user",
                content: prompt,
            }],
            temperature: self.temperature,
        };
        let auth = format!("Bearer {access_token}");
        let resp = self
            .agent
            .post(&self.chat_url)
            .set("Authorization", &auth)
            .send_json(&body)
            .map_err(|e| match e {
                ureq::Error::Transport(t) => {
                    GigaChatError::Unreachable(self.chat_url.clone(), t.to_string())
                }
                ureq::Error::Status(code, resp) => {
                    let text = resp.into_string().unwrap_or_default();
                    GigaChatError::Backend(format!("HTTP {code}: {text}"))
                }
            })?;
        let v: serde_json::Value = resp
            .into_json()
            .map_err(|e| GigaChatError::InvalidResponse(e.to_string()))?;
        v.pointer("/choices/0/message/content")
            .and_then(|c| c.as_str())
            .map(str::to_string)
            .ok_or_else(|| {
                GigaChatError::InvalidResponse(format!("unexpected response shape: {v}"))
            })
    }
}

/// Same relaxed-entropy `RqUID` generator as `vd-postprocess`'s GigaChat
/// runner — GigaChat just wants a unique-looking UUID-shaped string per
/// request, not a cryptographic guarantee.
fn rand_u64() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    seed ^ (seed.rotate_left(17)) ^ (std::process::id() as u64)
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
    fn generate_does_oauth_exchange_then_parses_chat_response() {
        let oauth = mock_server(r#"{"access_token":"tok","expires_at":9999999999}"#);
        let chat = mock_server(r#"{"choices":[{"message":{"content":"cleaned text"}}]}"#);
        let client = GigaChatClient::with_endpoints(
            "authkey",
            format!("{oauth}/api/v2/oauth"),
            format!("{chat}/api/v1/chat/completions"),
            "GIGACHAT_API_PERS",
        );
        let out = client.generate("GigaChat", "prompt", 100).unwrap();
        assert_eq!(out, "cleaned text");
    }

    #[test]
    fn unreachable_chat_endpoint_is_a_clear_error() {
        let oauth = mock_server(r#"{"access_token":"tok"}"#);
        let client = GigaChatClient::with_endpoints(
            "authkey",
            format!("{oauth}/api/v2/oauth"),
            "http://127.0.0.1:1",
            "GIGACHAT_API_PERS",
        );
        let err = client.generate("GigaChat", "p", 10).unwrap_err();
        assert!(matches!(err, GigaChatError::Unreachable(..)));
    }

    #[test]
    fn defaults_match_sber_endpoints() {
        assert!(GigaChatClient::default_oauth_url().contains("sberbank"));
        assert!(GigaChatClient::default_chat_url().contains("sberbank"));
    }
}
