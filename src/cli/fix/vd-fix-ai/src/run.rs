//! Run logic: read → chunk → prompt → Ollama → validate → write.
//!
//! Chunking + length/speaker checks stop the model from collapsing a long
//! meeting into a one-paragraph meta-summary (ADR 0011: transcript stays a
//! transcript).

use std::path::{Path, PathBuf};

use crate::anthropic::{AnthropicClient, AnthropicError};
use crate::gigachat::{GigaChatClient, GigaChatError};
use crate::ollama::{OllamaClient, OllamaError};
use crate::openai::{OpenAiClient, OpenAiError};
use crate::prompt::Strategy;
#[path = "run_polish.rs"]
mod polish;
use polish::{polish_transcript, PolishArgs};
use vd_progress::Progress;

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
            Self::MissingInput(_) | Self::OutputExists(_) => 3,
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
    pub(crate) fn generate(
        &self,
        model: &str,
        prompt: &str,
        input_chars: usize,
    ) -> Result<String, RunError> {
        match self {
            Self::Ollama(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::GigaChat(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::OpenAi(c) => Ok(c.generate(model, prompt, input_chars)?),
            Self::Anthropic(c) => Ok(c.generate(model, prompt, input_chars)?),
        }
    }
}

/// In place by default — same file the caller passed as `--input`.
///
/// Matches every other `fix-*` stage's chaining convention. Requires
/// `--overwrite` (same rule as any other write to an already-existing path).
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

    let cleaned = polish_transcript(PolishArgs {
        transcript: &transcript,
        strategies: &req.strategies,
        model: &req.model,
        backend: &req.backend,
        glossary: req.glossary.as_deref(),
        quiet: req.quiet,
        flush_to: Some(&output_path),
        progress,
    })?;

    // Final write (also flushed incrementally during polish).
    std::fs::write(&output_path, &cleaned).map_err(|e| RunError::Io(output_path.clone(), e))?;

    Ok(RunOutcome {
        output_path,
        char_count: cleaned.chars().count(),
    })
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
        assert!(matches!(
            run(&req, &Progress::new(vd_progress::ProgressMode::None)).unwrap_err(),
            RunError::NoStrategy
        ));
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
        assert!(matches!(
            run(&req, &Progress::new(vd_progress::ProgressMode::None)).unwrap_err(),
            RunError::OutputExists(_)
        ));
    }
}
