//! Run logic: read → chunk → prompt → Ollama → validate → write.
//! Chunking + length/speaker checks stop the model from collapsing a long
//! meeting into a one-paragraph meta-summary (ADR 0011: transcript stays a
//! transcript).

use std::path::{Path, PathBuf};

use crate::chunk::{self, DEFAULT_MAX_CHARS};
use crate::hygiene;
use crate::ollama::{OllamaClient, OllamaError};
use crate::prompt::{self, Strategy};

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
    #[error("--strategy requires at least one value")]
    NoStrategy,
}

impl RunError {
    pub fn exit_code(&self) -> u8 {
        match self {
            Self::MissingInput(_) => 3,
            Self::OutputExists(_) => 3,
            Self::Io(..) => 1,
            Self::Ollama(_) => 4,
            Self::NoStrategy => 2,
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
    pub host: String,
    /// When false, print `chunk i/n …` progress lines to stderr.
    pub quiet: bool,
}

#[derive(Debug)]
pub struct RunOutcome {
    pub output_path: PathBuf,
    pub char_count: usize,
}

pub fn run(req: &RunRequest) -> Result<RunOutcome, RunError> {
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
        &req.host,
        req.quiet,
        Some(&output_path),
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
/// does not lose all work if killed mid-way.
fn polish_transcript(
    transcript: &str,
    strategies: &[Strategy],
    model: &str,
    host: &str,
    quiet: bool,
    flush_to: Option<&Path>,
) -> Result<String, RunError> {
    let chunks = chunk::chunk_transcript(transcript, DEFAULT_MAX_CHARS);
    let total = chunks.len();
    let client = OllamaClient::new(host.to_string());
    let mut out = String::with_capacity(transcript.len());

    for (i, piece) in chunks.into_iter().enumerate() {
        if !quiet {
            eprintln!(
                "chunk {}/{} ({} chars)…",
                i + 1,
                total,
                piece.chars().count()
            );
        }
        let prompt_text = prompt::build(strategies, &piece);
        let kept = match client.generate(model, &prompt_text, piece.chars().count()) {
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
            host: "http://127.0.0.1:1".into(),
            quiet: true,
        };
        let err = run(&req).unwrap_err();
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
            host: "http://127.0.0.1:1".into(),
            quiet: true,
        };
        assert!(matches!(run(&req).unwrap_err(), RunError::NoStrategy));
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
            host: "http://127.0.0.1:1".into(),
            quiet: true,
        };
        assert!(matches!(run(&req).unwrap_err(), RunError::OutputExists(_)));
    }
}
