//! Run logic: read → chunk → prompt → Ollama → validate → write.
//! Chunking + length/speaker checks stop the model from collapsing a long
//! meeting into a one-paragraph meta-summary (ADR 0011: transcript stays a
//! transcript).

use std::path::{Path, PathBuf};

use crate::anthropic::{AnthropicClient, AnthropicError};
use crate::chunk::{self, DEFAULT_MAX_CHARS};
use crate::gigachat::{GigaChatClient, GigaChatError};
use crate::hygiene;
use crate::ollama::{OllamaClient, OllamaError};
use crate::openai::{OpenAiClient, OpenAiError};
use crate::prompt::{self, Strategy};
use vd_progress::{Progress, ProgressEvent};

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("input file missing / unreadable: {0}")]
    MissingInput(PathBuf),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
    #[error("output exists (pass --overwrite): {0}")]
    OutputExists(PathBuf),
    #[error(transparent)]
    Ollama(#[from] OllamaError),
    #[error(transparent)]
    GigaChat(#[from] GigaChatError),
    #[error(transparent)]
    OpenAi(#[from] OpenAiError),
    #[error(transparent)]
    Anthropic(#[from] AnthropicError),
    #[error("--strategy requires at least one value")]
    NoStrategy,
}

impl RunError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::MissingInput(_) => 3,
            Self::OutputExists(_) => 3,
            Self::Io(..) => 1,
            Self::Ollama(_) | Self::GigaChat(_) | Self::OpenAi(_) | Self::Anthropic(_) => 4,
            Self::NoStrategy => 2,
        }
    }
}

/// One backend, pre-built by the caller (credential/config resolution is
/// fallible and belongs before entering the polish loop, not inside it).
pub enum Backend {
    Ollama(OllamaClient),
    GigaChat(GigaChatClient),
    OpenAi(OpenAiClient),
    Anthropic(AnthropicClient),
}

impl Backend {
    fn generate(&self, model: &str, prompt: &str, input_chars: usize) -> Result<String, RunError> {
        match self {
            Self::Ollama(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::GigaChat(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::OpenAi(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::Anthropic(c) => Ok(c.generate(model, prompt, input_chars)?),
        }
    }
}

/// In place by default — same file the caller passed as `--input`, matching
/// every other `fix-*` stage's chaining convention. Requires `--overwrite`
/// (same rule as any other write to an already-existing path).
pub fn default_output_path(input: &Path) -> PathBuf {
    input.to_path_buf()
}

pub struct RunRequest {
    pub input: PathBuf,
    pub output: Option<PathBuf>,
    pub overwrite: bool,
    pub strategies: Vec<Strategy>,
    pub model: String,
    pub backend: Backend,
    /// Project glossary/terms from `--materials` (ADR 0021) — `None` when no
    /// materials were given or the bundle had nothing usable; attached to
    /// the prompt only when `Some`.
    pub glossary: Option<String>,
    /// When false, print `chunk i/n …` progress lines to stderr.
    pub quiet: bool,
}

#[derive(Debug)]
pub struct RunOutcome {
    pub output_path: PathBuf,
    pub char_count: usize,
}

pub fn run(req: &RunRequest, progress: &Progress) -> Result<RunOutcome, RunError> {
    if req.strategies.is_empty() {
        return Err(RunError::NoStrategy);
    }
    if !req.input.is_file() {
        return Err(RunError::MissingInput(req.input.clone()));
    }
    let output_path = req
        .output
        .clone()
        .unwrap_or_else(|| default_output_path(&req.input));
    if output_path.exists() && !req.overwrite {
        return Err(RunError::OutputExists(output_path));
    }

    let transcript =
        std::fs::read_to_string(&req.input).map_err(|e| RunError::Io(req.input.clone(), e))?;

    let cleaned = polish_transcript(
        &transcript,
        &req.strategies,
        &req.model,
        &req.backend,
        req.glossary.as_deref(),
        req.quiet,
        Some(&output_path),
        progress,
    )?;

    // Final write (also flushed incrementally during polish).
    std::fs::write(&output_path, &cleaned).map_err(|e| RunError::Io(output_path.clone(), e))?;

    Ok(RunOutcome {
        output_path,
        char_count: cleaned.chars().count(),
    })
}

/// Chunk → generate → accept-or-keep-original → join.
/// When `flush_to` is set, rewrite that path after every chunk so a long run
/// does not lose all work if killed mid-way. Emits `phase_segment` progress
/// per chunk (chunk index / total) — the only real progress signal this
/// stage has: each chunk is its own Ollama round-trip, and a long transcript
/// can mean dozens of them, so without this the Runtime has nothing to show
/// but a frozen percent for the whole step.
fn polish_transcript(
    transcript: &str,
    strategies: &[Strategy],
    model: &str,
    backend: &Backend,
    glossary: Option<&str>,
    quiet: bool,
    flush_to: Option<&Path>,
    progress: &Progress,
) -> Result<String, RunError> {
    let chunks = chunk::chunk_transcript(transcript, DEFAULT_MAX_CHARS);
    let total = chunks.len();
    let mut out = String::with_capacity(transcript.len());

    for (i, piece) in chunks.into_iter().enumerate() {
        let percent = if total == 0 {
            50
        } else {
            (((i + 1) * 99 / total).clamp(1, 99)) as u8
        };
        progress.emit(&ProgressEvent::phase_segment(
            "polishing",
            percent,
            (i + 1) as u32,
            total.max(1) as u32,
        ));
        if !quiet {
            eprintln!(
                "chunk {}/{} ({} chars)…",
                i + 1,
                total,
                piece.chars().count()
            );
        }
        let prompt_text = prompt::build(strategies, &piece, glossary);
        let kept = match backend.generate(model, &prompt_text, piece.chars().count()) {
            Ok(raw) => {
                let candidate = chunk::normalize_model_output(&raw);
                if chunk::accept_chunk(&piece, &candidate) {
                    if !quiet {
                        eprintln!(
                            "chunk {}/{} ok ({} → {} chars)",
                            i + 1,
                            total,
                            piece.chars().count(),
                            candidate.chars().count()
                        );
                    }
                    candidate
                } else {
                    if !quiet {
                        eprintln!(
                            "chunk {}/{} rejected — keeping original ({} chars)",
                            i + 1,
                            total,
                            piece.chars().count()
                        );
                    }
                    piece.clone()
                }
            }
            Err(e) => {
                // Timeout / backend blip: keep original chunk, continue.
                if !quiet {
                    eprintln!("chunk {}/{} error ({e}) — keeping original", i + 1, total);
                }
                piece.clone()
            }
        };
        // Mechanical hygiene always runs (model often leaves э-э / да-да / casing).
        let polished = hygiene::apply(&kept);
        out.push_str(&polished);
        if !polished.ends_with('\n') && piece.ends_with('\n') {
            out.push('\n');
        }
        if let Some(path) = flush_to {
            std::fs::write(path, &out).map_err(|e| RunError::Io(path.to_path_buf(), e))?;
        }
    }

    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn default_output_path_equals_input() {
        let p = PathBuf::from("/tmp/meeting.md");
        assert_eq!(default_output_path(&p), p);
    }

    #[test]
    fn missing_input_is_a_clear_error() {
        let req = RunRequest {
            input: PathBuf::from("/does/not/exist.md"),
            output: None,
            overwrite: false,
            strategies: vec![Strategy::MakeNatural],
            model: "m".into(),
            backend: Backend::Ollama(OllamaClient::new("http://127.0.0.1:1")),
            glossary: None,
            quiet: true,
        };
        let err = run(&req, &Progress::new(vd_progress::ProgressMode::None)).unwrap_err();
        assert!(matches!(err, RunError::MissingInput(_)));
    }

    #[test]
    fn empty_strategies_is_a_clear_error() {
        let dir = TempDir::new().unwrap();
        let input = dir.path().join("x.md");
        std::fs::write(&input, "hello").unwrap();
        let req = RunRequest {
            input,
            output: None,
            overwrite: false,
            strategies: vec![],
            model: "m".into(),
            backend: Backend::Ollama(OllamaClient::new("http://127.0.0.1:1")),
            glossary: None,
            quiet: true,
        };
        assert!(matches!(run(&req, &Progress::new(vd_progress::ProgressMode::None)).unwrap_err(), RunError::NoStrategy));
    }

    #[test]
    fn existing_output_without_overwrite_errors() {
        // Default output == input, which always already exists — so a run
        // without --overwrite must always be rejected, not silently clobber.
        let dir = TempDir::new().unwrap();
        let input = dir.path().join("x.md");
        std::fs::write(&input, "hello").unwrap();

        let req = RunRequest {
            input,
            output: None,
            overwrite: false,
            strategies: vec![Strategy::MakeNatural],
            model: "m".into(),
            backend: Backend::Ollama(OllamaClient::new("http://127.0.0.1:1")),
            glossary: None,
            quiet: true,
        };
        assert!(matches!(run(&req, &Progress::new(vd_progress::ProgressMode::None)).unwrap_err(), RunError::OutputExists(_)));
    }
}
