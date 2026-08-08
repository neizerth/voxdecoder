//! Run logic: read → prompt → Ollama → write (in place by default, like every
//! other `fix-*` stage in the chain).

use std::path::{Path, PathBuf};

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

    let transcript = std::fs::read_to_string(&req.input)
        .map_err(|e| RunError::Io(req.input.clone(), e))?;

    let prompt_text = prompt::build(&req.strategies, &transcript);
    let client = OllamaClient::new(req.host.clone());
    let cleaned = client.generate(&req.model, &prompt_text)?;

    std::fs::write(&output_path, &cleaned).map_err(|e| RunError::Io(output_path.clone(), e))?;

    Ok(RunOutcome { output_path, char_count: cleaned.chars().count() })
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
        };
        assert!(matches!(run(&req).unwrap_err(), RunError::OutputExists(_)));
    }
}
