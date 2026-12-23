//! Execution runners (`ExecutionRunner` trait + backends).

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use super::recipe::RecipeOutput;
use super::PostprocessError;

/// How to run a graph node — not “LLM config” only.
#[allow(clippy::derive_partial_eq_without_eq)]
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct RunnerSpec {
    #[serde(default, rename = "type", skip_serializing_if = "String::is_empty")]
    pub r#type: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, serde_json::Value>,
}

impl RunnerSpec {
    pub fn with_type(t: impl Into<String>) -> Self {
        Self {
            r#type: t.into(),
            ..Default::default()
        }
    }

    /// Merge `overlay` on top of `self` (overlay fields win when set).
    #[must_use]
    pub fn merge_overlay(&self, overlay: &Self) -> Self {
        Self {
            r#type: if overlay.r#type.is_empty() {
                self.r#type.clone()
            } else {
                overlay.r#type.clone()
            },
            model: overlay.model.clone().or_else(|| self.model.clone()),
            command: overlay.command.clone().or_else(|| self.command.clone()),
            temperature: overlay.temperature.or(self.temperature),
            url: overlay.url.clone().or_else(|| self.url.clone()),
            tool: overlay.tool.clone().or_else(|| self.tool.clone()),
            options: {
                let mut o = self.options.clone();
                o.extend(overlay.options.clone());
                o
            },
        }
    }
}

/// @deprecated use [`RunnerSpec`]
pub type ExecutionProviderSpec = RunnerSpec;

pub struct RunnerInvoke<'a> {
    pub rendered_body: &'a str,
    pub outputs: &'a [RecipeOutput],
    pub output_paths: &'a [std::path::PathBuf],
    pub variables: &'a BTreeMap<String, String>,
}

/// @deprecated use [`RunnerInvoke`]
pub type ProviderInvoke<'a> = RunnerInvoke<'a>;

pub trait ExecutionRunner {
    fn execute(&self, req: &RunnerInvoke<'_>) -> Result<(), PostprocessError>;
}

/// @deprecated use [`ExecutionRunner`]
pub trait ExecutionProvider {
    fn invoke(&self, req: &ProviderInvoke<'_>) -> Result<(), PostprocessError>;
}

impl<T: ExecutionRunner + ?Sized> ExecutionProvider for T {
    fn invoke(&self, req: &ProviderInvoke<'_>) -> Result<(), PostprocessError> {
        self.execute(req)
    }
}

pub fn validate_runner_type(t: &str) -> Result<(), PostprocessError> {
    match t {
        "stub" | "openai" | "anthropic" | "gemini" | "ollama" | "qwen" | "gigachat" | "process"
        | "python" | "bash" | "http" | "grpc" | "mcp" => Ok(()),
        other => Err(PostprocessError::Usage(format!(
            "unknown runner type: {other}"
        ))),
    }
}

/// @deprecated use [`validate_runner_type`]
pub fn validate_provider_type(t: &str) -> Result<(), PostprocessError> {
    validate_runner_type(t)
}

pub fn resolve_runner(spec: &RunnerSpec) -> Result<Box<dyn ExecutionRunner>, PostprocessError> {
    let t = if spec.r#type.is_empty() {
        "stub"
    } else {
        spec.r#type.as_str()
    };
    validate_runner_type(t)?;
    match t {
        "stub" => Ok(Box::new(StubRunner {
            model: spec.model.clone(),
        })),
        "openai" | "anthropic" | "gemini" | "ollama" | "qwen" | "gigachat" | "process"
        | "python" | "bash" | "http" | "grpc" | "mcp" => Err(PostprocessError::Unavailable(
            format!("runner '{t}' is not wired in this build; use --runner stub for local/CI"),
        )),
        other => Err(PostprocessError::Usage(format!(
            "unknown runner type: {other}"
        ))),
    }
}

/// @deprecated use [`resolve_runner`]
pub fn resolve_provider(spec: &RunnerSpec) -> Result<Box<dyn ExecutionRunner>, PostprocessError> {
    resolve_runner(spec)
}

/// Real cloud runners (ADR 0022).
///
/// `resolve_runner` stays untouched (the job-file/recipe-graph path has no
/// credential to give it yet); this is the entry point for the prompt-file
/// flow, which resolves a credential via `config::providers` before calling
/// here. Falls back to `resolve_runner`'s existing `Unavailable` behavior
/// when no `api_key` is supplied, or for any type this ADR hasn't wired
/// real HTTP for.
pub fn resolve_runner_with_credential(
    spec: &RunnerSpec,
    api_key: Option<&str>,
) -> Result<Box<dyn ExecutionRunner>, PostprocessError> {
    let t = if spec.r#type.is_empty() {
        "stub"
    } else {
        spec.r#type.as_str()
    };
    validate_runner_type(t)?;
    let Some(api_key) = api_key else {
        return resolve_runner(spec);
    };
    match t {
        "openai" => Ok(Box::new(OpenAiRunner {
            api_key: api_key.to_string(),
            model: spec.model.clone().unwrap_or_else(|| "gpt-4o-mini".into()),
            url: spec
                .url
                .clone()
                .unwrap_or_else(|| "https://api.openai.com/v1/chat/completions".into()),
        })),
        "anthropic" => Ok(Box::new(AnthropicRunner {
            api_key: api_key.to_string(),
            model: spec
                .model
                .clone()
                .unwrap_or_else(|| "claude-3-5-sonnet-latest".into()),
            url: spec
                .url
                .clone()
                .unwrap_or_else(|| "https://api.anthropic.com/v1/messages".into()),
        })),
        "gigachat" => {
            // GigaChat's chat endpoint only accepts a short-lived Bearer
            // access token, never the static "Authorization key" a user
            // actually holds — so `api_key` here is that static key, and
            // GigaChatRunner does the OAuth2 client-credentials exchange
            // itself before every call (token isn't cached: prompt-chain
            // steps are infrequent, not high-QPS, so a fresh exchange per
            // call is simpler and safer than a stale-token race).
            let oauth_url = spec
                .options
                .get("oauth_url")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| "https://ngw.devices.sberbank.ru:9443/api/v2/oauth".into());
            let scope = spec
                .options
                .get("scope")
                .and_then(|v| v.as_str())
                .map(str::to_string)
                .unwrap_or_else(|| "GIGACHAT_API_PERS".into());
            Ok(Box::new(GigaChatRunner {
                auth_key: api_key.to_string(),
                oauth_url,
                scope,
                model: spec.model.clone().unwrap_or_else(|| "GigaChat".into()),
                url: spec.url.clone().unwrap_or_else(|| {
                    "https://gigachat.devices.sberbank.ru/api/v1/chat/completions".into()
                }),
            }))
        }
        _ => resolve_runner(spec),
    }
}

fn http_post_json(
    url: &str,
    headers: &[(&str, &str)],
    body: &serde_json::Value,
) -> Result<serde_json::Value, PostprocessError> {
    http_post_json_with_agent(&ureq::agent(), url, headers, body)
}

fn http_post_json_with_agent(
    agent: &ureq::Agent,
    url: &str,
    headers: &[(&str, &str)],
    body: &serde_json::Value,
) -> Result<serde_json::Value, PostprocessError> {
    let mut req = agent.post(url);
    for (k, v) in headers {
        req = req.set(k, v);
    }
    let resp = req
        .send_json(body)
        .map_err(|e| PostprocessError::Other(format!("{url}: {e}")))?;
    resp.into_json()
        .map_err(|e| PostprocessError::Other(format!("{url}: invalid JSON response: {e}")))
}

/// Minzdrav/Sber root+sub CA (Russian Trusted Root CA) — GigaChat's
/// endpoints are signed by it and it isn't in Mozilla's public CA list
/// (`webpki-roots`) that `ureq`/rustls trust by default. Embedded rather
/// than relying on the OS trust store — rustls never reads the system
/// keychain.
const SBER_ROOT_CA_PEM: &[u8] = include_bytes!("../../sber_root_ca.pem");
const SBER_SUB_CA_PEM: &[u8] = include_bytes!("../../sber_sub_ca.pem");

fn sber_trusting_agent() -> ureq::Agent {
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
        .tls_config(std::sync::Arc::new(tls_config))
        .build()
}

fn write_all_outputs(req: &RunnerInvoke<'_>, text: &str) -> Result<(), PostprocessError> {
    for path in req.output_paths {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| PostprocessError::Other(e.to_string()))?;
        }
        fs::write(path, text)
            .map_err(|e| PostprocessError::Other(format!("write {}: {e}", path.display())))?;
    }
    Ok(())
}

struct OpenAiRunner {
    api_key: String,
    model: String,
    url: String,
}

impl ExecutionRunner for OpenAiRunner {
    fn execute(&self, req: &RunnerInvoke<'_>) -> Result<(), PostprocessError> {
        let body = serde_json::json!({
            "model": self.model,
            "messages": [{"role": "user", "content": req.rendered_body}],
        });
        let auth = format!("Bearer {}", self.api_key);
        let resp = http_post_json(&self.url, &[("Authorization", &auth)], &body)?;
        let text = resp
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                PostprocessError::Other(format!("openai: unexpected response shape: {resp}"))
            })?;
        write_all_outputs(req, text)
    }
}

struct AnthropicRunner {
    api_key: String,
    model: String,
    url: String,
}

impl ExecutionRunner for AnthropicRunner {
    fn execute(&self, req: &RunnerInvoke<'_>) -> Result<(), PostprocessError> {
        let body = serde_json::json!({
            "model": self.model,
            "max_tokens": 4096,
            "messages": [{"role": "user", "content": req.rendered_body}],
        });
        let resp = http_post_json(
            &self.url,
            &[
                ("x-api-key", self.api_key.as_str()),
                ("anthropic-version", "2023-06-01"),
            ],
            &body,
        )?;
        let text = resp
            .pointer("/content/0/text")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                PostprocessError::Other(format!("anthropic: unexpected response shape: {resp}"))
            })?;
        write_all_outputs(req, text)
    }
}

struct GigaChatRunner {
    /// The static "Authorization key" from Sber's console (base64
    /// `client_id:client_secret`) — never sent to the chat endpoint
    /// directly, only used to mint a Bearer token per call.
    auth_key: String,
    oauth_url: String,
    scope: String,
    model: String,
    url: String,
}

/// OAuth2 client-credentials exchange: static Authorization key → short-lived
/// Bearer access token. Real GigaChat deployments commonly sit behind a
/// Russian-CA TLS chain (Minzdrav/Sber root) that isn't in most default trust
/// stores — an unverified TLS handshake here is a live-environment detail
/// this code can't account for without a real endpoint to test against; if
/// it fails with a TLS error, that's the likely cause, not a bug in the
/// request shape itself.
fn gigachat_oauth_token(
    oauth_url: &str,
    auth_key: &str,
    scope: &str,
) -> Result<String, PostprocessError> {
    let rq_uid = format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        (rand_u64() & 0xffff_ffff) as u32,
        (rand_u64() & 0xffff) as u16,
        (rand_u64() & 0xffff) as u16,
        (rand_u64() & 0xffff) as u16,
        rand_u64() & 0xffff_ffff_ffff
    );
    let auth = format!("Basic {auth_key}");
    let resp = sber_trusting_agent()
        .post(oauth_url)
        .set("Authorization", &auth)
        .set("RqUID", &rq_uid)
        .set("Content-Type", "application/x-www-form-urlencoded")
        .send_form(&[("scope", scope)])
        .map_err(|e| PostprocessError::Other(format!("gigachat oauth {oauth_url}: {e}")))?;
    let v: serde_json::Value = resp.into_json().map_err(|e| {
        PostprocessError::Other(format!("gigachat oauth: invalid JSON response: {e}"))
    })?;
    v.get("access_token")
        .and_then(|t| t.as_str())
        .map(str::to_string)
        .ok_or_else(|| {
            PostprocessError::Other(format!("gigachat oauth: no access_token in response: {v}"))
        })
}

/// Good enough entropy for an `RqUID` (GigaChat just wants a unique-looking
/// UUID-shaped string per request, not a cryptographic guarantee).
fn rand_u64() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    let seed = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos() as u64;
    seed ^ (seed.rotate_left(17)) ^ (std::process::id() as u64)
}

impl ExecutionRunner for GigaChatRunner {
    fn execute(&self, req: &RunnerInvoke<'_>) -> Result<(), PostprocessError> {
        let access_token = gigachat_oauth_token(&self.oauth_url, &self.auth_key, &self.scope)?;
        let body = serde_json::json!({
            "model": self.model,
            "messages": [{"role": "user", "content": req.rendered_body}],
        });
        let auth = format!("Bearer {access_token}");
        let resp = http_post_json_with_agent(
            &sber_trusting_agent(),
            &self.url,
            &[("Authorization", &auth)],
            &body,
        )?;
        let text = resp
            .pointer("/choices/0/message/content")
            .and_then(|v| v.as_str())
            .ok_or_else(|| {
                PostprocessError::Other(format!("gigachat: unexpected response shape: {resp}"))
            })?;
        write_all_outputs(req, text)
    }
}

struct StubRunner {
    model: Option<String>,
}

impl ExecutionRunner for StubRunner {
    fn execute(&self, req: &RunnerInvoke<'_>) -> Result<(), PostprocessError> {
        for (out, path) in req.outputs.iter().zip(req.output_paths.iter()) {
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).map_err(|e| PostprocessError::Other(e.to_string()))?;
            }
            let body = stub_body(out, req.rendered_body, self.model.as_deref(), req.variables);
            fs::write(path, body)
                .map_err(|e| PostprocessError::Other(format!("write {}: {e}", path.display())))?;
        }
        Ok(())
    }
}

fn stub_body(
    out: &RecipeOutput,
    rendered: &str,
    model: Option<&str>,
    variables: &BTreeMap<String, String>,
) -> String {
    let fmt = out.r#type.as_deref().or(out.mime.as_deref()).unwrap_or("");
    let path_hint = out.path.as_deref().unwrap_or(out.artifact.as_str());
    let is_json = fmt.contains("json")
        || Path::new(path_hint)
            .extension()
            .is_some_and(|e| e == "json");
    if is_json {
        let v = serde_json::json!({
            "stub": true,
            "id": out.artifact,
            "artifact": out.artifact,
            "model": model,
            "variables": variables,
            "body": rendered,
        });
        serde_json::to_string_pretty(&v).unwrap_or_else(|_| "{}".into())
    } else {
        format!(
            "<!-- vd-postprocess stub runner -->\n\
             <!-- output: {} -->\n\n\
             {rendered}\n",
            out.artifact
        )
    }
}

#[cfg(test)]
mod cloud_runner_tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};
    use std::net::TcpListener;
    use std::thread;

    /// Minimal single-request mock server (same pattern as vd-fix-ai's Ollama
    /// client tests): reads one HTTP request, ignores its content, replies
    /// with `body` as a 200 JSON response.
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
                // Drain the request body fully before responding — an
                // unread body can trigger a TCP RST under load and surface
                // as a spurious client-side read error.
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

    fn invoke_and_write<'a>(
        runner: &dyn ExecutionRunner,
        rendered_body: &'a str,
        output_path: &'a std::path::Path,
    ) {
        let outputs = vec![RecipeOutput {
            artifact: "out".into(),
            path: None,
            r#type: None,
            mime: None,
            schema: None,
        }];
        let output_paths = vec![output_path.to_path_buf()];
        let variables = BTreeMap::new();
        let req = RunnerInvoke {
            rendered_body,
            outputs: &outputs,
            output_paths: &output_paths,
            variables: &variables,
        };
        runner.execute(&req).unwrap();
    }

    #[test]
    fn openai_runner_parses_chat_completions_response() {
        let url = mock_server(r#"{"choices":[{"message":{"content":"cleaned text"}}]}"#);
        let runner = OpenAiRunner {
            api_key: "sk-test".into(),
            model: "gpt-4o-mini".into(),
            url: format!("{url}/v1/chat/completions"),
        };
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.md");
        invoke_and_write(&runner, "raw transcript", &out);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "cleaned text");
    }

    #[test]
    fn anthropic_runner_parses_messages_response() {
        let url = mock_server(r#"{"content":[{"type":"text","text":"cleaned text"}]}"#);
        let runner = AnthropicRunner {
            api_key: "sk-ant-test".into(),
            model: "claude-3-5-sonnet-latest".into(),
            url: format!("{url}/v1/messages"),
        };
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.md");
        invoke_and_write(&runner, "raw transcript", &out);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "cleaned text");
    }

    #[test]
    fn gigachat_runner_does_oauth_exchange_then_parses_chat_completions_response() {
        let oauth_url = mock_server(r#"{"access_token":"minted-token","expires_at":9999999999}"#);
        let chat_url = mock_server(r#"{"choices":[{"message":{"content":"cleaned text"}}]}"#);
        let runner = GigaChatRunner {
            auth_key: "authkey".into(),
            oauth_url: format!("{oauth_url}/api/v2/oauth"),
            scope: "GIGACHAT_API_PERS".into(),
            model: "GigaChat".into(),
            url: format!("{chat_url}/chat/completions"),
        };
        let dir = tempfile::tempdir().unwrap();
        let out = dir.path().join("out.md");
        invoke_and_write(&runner, "raw transcript", &out);
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "cleaned text");
    }

    #[test]
    fn openai_runner_unreachable_host_is_a_clear_error() {
        let runner = OpenAiRunner {
            api_key: "sk-test".into(),
            model: "gpt-4o-mini".into(),
            url: "http://127.0.0.1:1".into(),
        };
        let outputs = vec![RecipeOutput {
            artifact: "out".into(),
            path: None,
            r#type: None,
            mime: None,
            schema: None,
        }];
        let output_paths = vec![std::path::PathBuf::from("/tmp/never-written.md")];
        let variables = BTreeMap::new();
        let req = RunnerInvoke {
            rendered_body: "x",
            outputs: &outputs,
            output_paths: &output_paths,
            variables: &variables,
        };
        assert!(runner.execute(&req).is_err());
    }

    #[test]
    fn resolve_runner_with_credential_falls_back_without_api_key() {
        let spec = RunnerSpec::with_type("openai");
        match resolve_runner_with_credential(&spec, None) {
            Err(PostprocessError::Unavailable(_)) => {}
            other => panic!("expected Unavailable, got {}", other.is_ok()),
        }
    }

    #[test]
    fn resolve_runner_with_credential_gigachat_builds_with_default_endpoints() {
        let spec = RunnerSpec::with_type("gigachat");
        assert!(resolve_runner_with_credential(&spec, Some("authkey")).is_ok());
    }

    #[test]
    fn resolve_runner_with_credential_builds_openai_runner_with_api_key() {
        let mut spec = RunnerSpec::with_type("openai");
        spec.model = Some("gpt-4o".into());
        let runner = resolve_runner_with_credential(&spec, Some("sk-test"));
        assert!(runner.is_ok());
    }
}
