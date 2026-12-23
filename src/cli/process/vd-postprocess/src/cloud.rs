//! Cloud postprocess execution (ADR 0022 layer 4).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::config::providers::{load_providers, resolve_api_key, ProvidersFile};
use crate::postprocess::recipe::RecipeOutput;
use crate::postprocess::{
    resolve_runner_with_credential, PostprocessError, RunnerInvoke, RunnerSpec,
};
use crate::prompts::{discover_prompts, PromptError, PromptFile};

impl From<PromptError> for PostprocessError {
    fn from(e: PromptError) -> Self {
        Self::Usage(e.to_string())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudRunOutcome {
    /// Final chained result, written to `out/{stem}.ai.md` (ADR 0023
    /// Decision 1: consistent `.ai.md` naming for any AI-touched final,
    /// whether that's Tier 2 alone or Tier 2 + this chain) — `None` when no
    /// numbered prompt files exist.
    pub chain_output: Option<PathBuf>,
    /// One `out/{name}.{provider}.md` per unnumbered prompt file (Decision 9).
    pub parallel_outputs: Vec<PathBuf>,
}

/// Discover `prompts_dir`, run its chain and parallel steps, write results.
///
/// Chain steps see only the previous step's output (Decision 10). Parallel
/// steps each run against the raw transcript, independently (Decision 9).
/// Results go to `out/` (Decision 11). No-op (empty outcome) when
/// `prompts_dir` has no prompt files — callers should treat that as
/// "nothing to do," not an error.
pub fn run_cloud_postprocess(
    transcript_path: &Path,
    prompts_dir: &Path,
    project_root: Option<&Path>,
) -> Result<CloudRunOutcome, PostprocessError> {
    let plan = discover_prompts(prompts_dir)?;
    if plan.chain.is_empty() && plan.parallel.is_empty() {
        return Ok(CloudRunOutcome {
            chain_output: None,
            parallel_outputs: Vec::new(),
        });
    }

    let providers = load_providers(project_root).map_err(PostprocessError::Other)?;
    run_with_providers(transcript_path, prompts_dir, &providers)
}

fn run_with_providers(
    transcript_path: &Path,
    prompts_dir: &Path,
    providers: &ProvidersFile,
) -> Result<CloudRunOutcome, PostprocessError> {
    let plan = discover_prompts(prompts_dir)?;
    if plan.chain.is_empty() && plan.parallel.is_empty() {
        return Ok(CloudRunOutcome {
            chain_output: None,
            parallel_outputs: Vec::new(),
        });
    }

    let transcript_text = std::fs::read_to_string(transcript_path)
        .map_err(|e| PostprocessError::Other(format!("read {}: {e}", transcript_path.display())))?;
    let work_dir = vd_artifact::paths::work_dir_for_input(transcript_path);
    std::fs::create_dir_all(&work_dir)
        .map_err(|e| PostprocessError::Other(format!("mkdir {}: {e}", work_dir.display())))?;
    let mut transcript_text = transcript_text;
    let chain_output = if plan.chain.is_empty() {
        None
    } else {
        let mut current = if plan.parallel.is_empty() {
            std::mem::take(&mut transcript_text)
        } else {
            transcript_text.clone()
        };
        for step in &plan.chain {
            current = run_one_step(step, &current, providers, &work_dir)?;
        }
        let out_dir = vd_artifact::paths::out_dir_for_input(transcript_path);
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| PostprocessError::Other(format!("mkdir {}: {e}", out_dir.display())))?;
        let stem = transcript_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("out");
        let final_path = out_dir.join(format!("{stem}.ai.md"));
        std::fs::write(&final_path, &current)
            .map_err(|e| PostprocessError::Other(format!("write {}: {e}", final_path.display())))?;
        Some(final_path)
    };

    let mut parallel_outputs = Vec::new();
    if !plan.parallel.is_empty() {
        let out_dir = vd_artifact::paths::out_dir_for_input(transcript_path);
        std::fs::create_dir_all(&out_dir)
            .map_err(|e| PostprocessError::Other(format!("mkdir {}: {e}", out_dir.display())))?;
        for step in &plan.parallel {
            let result_text = run_one_step(step, &transcript_text, providers, &work_dir)?;
            let final_path = out_dir.join(format!("{}.{}.md", step.name, step.provider_type));
            std::fs::write(&final_path, &result_text).map_err(|e| {
                PostprocessError::Other(format!("write {}: {e}", final_path.display()))
            })?;
            parallel_outputs.push(final_path);
        }
    }

    Ok(CloudRunOutcome {
        chain_output,
        parallel_outputs,
    })
}

fn scratch_path(work_dir: &Path, step: &PromptFile) -> PathBuf {
    let tag = step
        .order
        .map(|n| n.to_string())
        .unwrap_or_else(|| step.name.clone());
    work_dir.join(format!(
        "prompt-step.{tag}.{}.{}.md",
        step.provider_type, step.credential_label
    ))
}

fn run_one_step(
    step: &PromptFile,
    input_text: &str,
    providers: &ProvidersFile,
    work_dir: &Path,
) -> Result<String, PostprocessError> {
    let prompt_body = std::fs::read_to_string(&step.path)
        .map_err(|e| PostprocessError::Other(format!("read {}: {e}", step.path.display())))?;
    let rendered = format!(
        "{}\n\n--- TRANSCRIPT START ---\n{}\n--- TRANSCRIPT END ---\n",
        prompt_body.trim_end(),
        input_text
    );

    let mut spec = RunnerSpec::with_type(step.provider_type.clone());
    if let Some(cfg) = providers.providers.get(&step.provider_type) {
        spec.model.clone_from(&cfg.model);
        spec.url.clone_from(&cfg.url);
    }
    let api_key = resolve_api_key(providers, &step.provider_type, &step.credential_label);
    let runner = resolve_runner_with_credential(&spec, api_key.as_deref())?;

    let scratch = scratch_path(work_dir, step);
    let outputs = vec![RecipeOutput {
        artifact: "prompt-step".into(),
        path: None,
        r#type: None,
        mime: None,
        schema: None,
    }];
    let output_paths = vec![scratch.clone()];
    let variables = BTreeMap::new();
    let req = RunnerInvoke {
        rendered_body: &rendered,
        outputs: &outputs,
        output_paths: &output_paths,
        variables: &variables,
    };
    runner.execute(&req)?;
    std::fs::read_to_string(&scratch)
        .map_err(|e| PostprocessError::Other(format!("read {}: {e}", scratch.display())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write(path: &Path, body: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, body).unwrap();
    }

    #[test]
    fn empty_prompts_dir_is_a_no_op() {
        let dir = TempDir::new().unwrap();
        let transcript = dir.path().join("meeting.md");
        write(&transcript, "raw transcript");
        let prompts = dir.path().join("prompts");
        let outcome = run_cloud_postprocess(&transcript, &prompts, None).unwrap();
        assert_eq!(
            outcome,
            CloudRunOutcome {
                chain_output: None,
                parallel_outputs: Vec::new()
            }
        );
    }

    #[test]
    fn missing_credential_surfaces_as_unavailable_not_a_panic() {
        // Empty provider file: do not read the developer global config or
        // VOXDECODER_*_API_KEY. A real key there used to make this Ok.
        let dir = TempDir::new().unwrap();
        let transcript = dir.path().join("meeting.md");
        write(&transcript, "raw transcript");
        let prompts = dir.path().join("prompts");
        write(&prompts.join("1.openai.md"), "Clean this up:");
        let err = run_with_providers(&transcript, &prompts, &ProvidersFile::default()).unwrap_err();
        assert!(matches!(err, PostprocessError::Unavailable(_)));
    }

    /// Mock OpenAI-shaped server that echoes back `"<prefix>: <last line of
    /// the sent transcript>"` so a real end-to-end chain run can be verified
    /// against evolving content (same mock pattern as the runner tests).
    fn mock_echo_server(prefix: &'static str, shape: &'static str) -> String {
        use std::io::{BufRead, BufReader, Read, Write};
        use std::net::TcpListener;
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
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
                let mut body = vec![0u8; content_length];
                let _ = reader.read_exact(&mut body);
                let req_json: serde_json::Value = serde_json::from_slice(&body).unwrap_or_default();
                let sent = req_json
                    .pointer("/messages/0/content")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                let transcript_line = sent
                    .lines()
                    .rev()
                    .find(|l| !l.trim().is_empty() && *l != "--- TRANSCRIPT END ---")
                    .unwrap_or("");
                let reply_text = format!("{prefix}: {transcript_line}");
                let payload = if shape == "anthropic" {
                    serde_json::json!({"content": [{"type": "text", "text": reply_text}]})
                } else {
                    serde_json::json!({"choices": [{"message": {"content": reply_text}}]})
                }
                .to_string();
                let mut writer = stream;
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                let _ = writer.write_all(response.as_bytes());
                let _ = writer.flush();
                let _ = writer.shutdown(std::net::Shutdown::Write);
            }
        });
        format!("http://{addr}/v1/chat/completions")
    }

    #[test]
    fn full_chain_feeds_each_step_the_previous_output_and_writes_out_md() {
        let dir = TempDir::new().unwrap();
        let transcript = dir.path().join("meeting.md");
        write(&transcript, "raw transcript line");

        let step1_url = mock_echo_server("step1", "openai");
        let step2_url = mock_echo_server("step2", "anthropic");

        // Local project config only (no global/env touched — avoids racing
        // any other test in this binary that also resolves XDG_CONFIG_HOME).
        write(
            &crate::config::providers::local_config_path(dir.path()),
            &serde_json::json!({
                "providers": {
                    "openai": {"url": step1_url, "credentials": {"default": "k1"}},
                    "anthropic": {"url": step2_url, "credentials": {"default": "k2"}},
                }
            })
            .to_string(),
        );

        let prompts = dir.path().join("prompts");
        write(&prompts.join("1.openai.md"), "Step one prompt");
        write(&prompts.join("2.anthropic.md"), "Step two prompt");

        let outcome = run_cloud_postprocess(&transcript, &prompts, Some(dir.path())).unwrap();
        let out_path = outcome.chain_output.expect("chain ran");
        assert_eq!(out_path, dir.path().join("out/meeting.ai.md"));
        let final_text = std::fs::read_to_string(&out_path).unwrap();
        // step2 saw step1's output ("step1: raw transcript line"), not the raw transcript.
        assert_eq!(final_text, "step2: step1: raw transcript line");
    }

    #[test]
    fn scratch_path_distinguishes_chain_and_parallel_steps() {
        let dir = TempDir::new().unwrap();
        let chain_step = PromptFile {
            path: dir.path().join("1.openai.md"),
            order: Some(1),
            name: "1".into(),
            provider_type: "openai".into(),
            credential_label: "default".into(),
        };
        let parallel_step = PromptFile {
            path: dir.path().join("summary.gigachat.md"),
            order: None,
            name: "summary".into(),
            provider_type: "gigachat".into(),
            credential_label: "default".into(),
        };
        assert_ne!(
            scratch_path(dir.path(), &chain_step),
            scratch_path(dir.path(), &parallel_step)
        );
    }
}
