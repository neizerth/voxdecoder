//! Linguistic infrastructure adapters for Natasha/razdel (vd-text-py sidecar).
//!
//! Bridges Rust to Python sidecar for tokenization, sentence segmentation, morphology.
//! Long-lived subprocess, graceful degradation if unavailable.

use serde::{Deserialize, Serialize};
use std::process::Command;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LinguisticsError {
    #[error("Sidecar not available: {0}")]
    SidecarUnavailable(String),
    #[error("Sidecar error: {0}")]
    SidecarError(String),
    #[error("IO error: {0}")]
    IoError(std::io::Error),
    #[error("JSON error: {0}")]
    JsonError(#[from] serde_json::error::Error),
}

/// Run the sidecar binary, mapping "binary not found" (`ErrorKind::NotFound`)
/// to `SidecarUnavailable` — the variant callers are meant to match on to fall
/// back to pure-Rust behavior — instead of a generic `IoError` that looks the
/// same as a transient I/O failure and can never be told apart from it.
fn run_sidecar(bin: &str, args: &[&std::ffi::OsStr]) -> Result<(), LinguisticsError> {
    let status = Command::new(bin).args(args).status().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            LinguisticsError::SidecarUnavailable(format!("{bin} not found on PATH"))
        } else {
            LinguisticsError::IoError(e)
        }
    })?;
    if !status.success() {
        return Err(LinguisticsError::SidecarError(format!(
            "{bin} exited with {status}"
        )));
    }
    Ok(())
}

/// Token with byte offsets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Token {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// Sentence with byte offsets.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Sentence {
    pub text: String,
    pub start: usize,
    pub end: usize,
}

/// Morphological analysis for a word.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Morph {
    pub text: String,
    pub grammemes: Vec<String>,
    pub normalized: String,
    pub pos: Option<String>,
}

/// Tokenizer backed by vd-text-py sidecar.
pub struct Tokenizer {
    sidecar_bin: String,
}

impl Tokenizer {
    /// Create tokenizer. Sidecar binary name defaults to "vd-text-py".
    pub fn new() -> Self {
        Self {
            sidecar_bin: "vd-text-py".to_string(),
        }
    }

    /// Like [`Self::new`], but naming a specific sidecar binary — for tests
    /// that need to force the "sidecar missing" path deterministically.
    pub fn with_binary(sidecar_bin: impl Into<String>) -> Self {
        Self {
            sidecar_bin: sidecar_bin.into(),
        }
    }

    /// Tokenize text by invoking sidecar.
    pub fn tokenize(&self, text: &str) -> Result<Vec<Token>, LinguisticsError> {
        let temp_dir = std::env::temp_dir();
        let uid = unique_id();
        let input_file = temp_dir.join(format!("vd-text-tokenize-{uid}.txt"));
        let output_file = temp_dir.join(format!("vd-text-tokenize-{uid}.json"));

        std::fs::write(&input_file, text).map_err(LinguisticsError::IoError)?;

        let result = run_sidecar(
            &self.sidecar_bin,
            &[
                "-i".as_ref(),
                input_file.as_os_str(),
                "-o".as_ref(),
                output_file.as_os_str(),
                "-op".as_ref(),
                "tokenize".as_ref(),
            ],
        );
        let cleanup = || {
            let _ = std::fs::remove_file(&input_file);
            let _ = std::fs::remove_file(&output_file);
        };
        if let Err(e) = result {
            cleanup();
            return Err(e);
        }

        let output_text =
            std::fs::read_to_string(&output_file).map_err(LinguisticsError::IoError)?;
        let response: TokenizeResponse = serde_json::from_str(&output_text)?;
        cleanup();

        if let Some(error) = response.error {
            return Err(LinguisticsError::SidecarError(error));
        }

        Ok(response.tokens)
    }
}

impl Default for Tokenizer {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct TokenizeResponse {
    tokens: Vec<Token>,
    error: Option<String>,
}

/// Sentence splitter backed by vd-text-py sidecar.
pub struct SentenceSplitter {
    sidecar_bin: String,
}

impl SentenceSplitter {
    /// Create sentence splitter.
    pub fn new() -> Self {
        Self {
            sidecar_bin: "vd-text-py".to_string(),
        }
    }

    /// See [`Tokenizer::with_binary`].
    pub fn with_binary(sidecar_bin: impl Into<String>) -> Self {
        Self {
            sidecar_bin: sidecar_bin.into(),
        }
    }

    /// Split text into sentences.
    pub fn split(&self, text: &str) -> Result<Vec<Sentence>, LinguisticsError> {
        let temp_dir = std::env::temp_dir();
        let uid = unique_id();
        let input_file = temp_dir.join(format!("vd-text-sentenize-{uid}.txt"));
        let output_file = temp_dir.join(format!("vd-text-sentenize-{uid}.json"));

        std::fs::write(&input_file, text).map_err(LinguisticsError::IoError)?;

        let result = run_sidecar(
            &self.sidecar_bin,
            &[
                "-i".as_ref(),
                input_file.as_os_str(),
                "-o".as_ref(),
                output_file.as_os_str(),
                "-op".as_ref(),
                "sentence_split".as_ref(),
            ],
        );
        let cleanup = || {
            let _ = std::fs::remove_file(&input_file);
            let _ = std::fs::remove_file(&output_file);
        };
        if let Err(e) = result {
            cleanup();
            return Err(e);
        }

        let output_text =
            std::fs::read_to_string(&output_file).map_err(LinguisticsError::IoError)?;
        let response: SentenceResponse = serde_json::from_str(&output_text)?;
        cleanup();

        if let Some(error) = response.error {
            return Err(LinguisticsError::SidecarError(error));
        }

        Ok(response.sentences)
    }
}

impl Default for SentenceSplitter {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct SentenceResponse {
    sentences: Vec<Sentence>,
    error: Option<String>,
}

/// Morphological analyzer backed by vd-text-py sidecar.
pub struct Morphology {
    sidecar_bin: String,
}

impl Morphology {
    /// Create morphology analyzer.
    pub fn new() -> Self {
        Self {
            sidecar_bin: "vd-text-py".to_string(),
        }
    }

    /// See [`Tokenizer::with_binary`].
    pub fn with_binary(sidecar_bin: impl Into<String>) -> Self {
        Self {
            sidecar_bin: sidecar_bin.into(),
        }
    }

    /// Analyze text morphologically (word-by-word).
    pub fn analyze(&self, text: &str) -> Result<Vec<Morph>, LinguisticsError> {
        let temp_dir = std::env::temp_dir();
        let uid = unique_id();
        let input_file = temp_dir.join(format!("vd-text-morph-{uid}.txt"));
        let output_file = temp_dir.join(format!("vd-text-morph-{uid}.json"));

        std::fs::write(&input_file, text).map_err(LinguisticsError::IoError)?;

        let result = run_sidecar(
            &self.sidecar_bin,
            &[
                "-i".as_ref(),
                input_file.as_os_str(),
                "-o".as_ref(),
                output_file.as_os_str(),
                "-op".as_ref(),
                "morph".as_ref(),
            ],
        );
        let cleanup = || {
            let _ = std::fs::remove_file(&input_file);
            let _ = std::fs::remove_file(&output_file);
        };
        if let Err(e) = result {
            cleanup();
            return Err(e);
        }

        let output_text =
            std::fs::read_to_string(&output_file).map_err(LinguisticsError::IoError)?;
        let response: MorphResponse = serde_json::from_str(&output_text)?;
        cleanup();

        if let Some(error) = response.error {
            return Err(LinguisticsError::SidecarError(error));
        }

        Ok(response.analyses)
    }
}

impl Default for Morphology {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Deserialize)]
struct MorphResponse {
    analyses: Vec<Morph>,
    error: Option<String>,
}

/// Unique-enough temp file suffix: PID + nanosecond timestamp + a per-process
/// monotonic counter. PID separates concurrent `vd-fix-*` processes (`vd-pipeline`
/// runs steps with `max_parallel > 1`); the counter separates same-process calls
/// that land in the same OS clock tick — a bare timestamp alone collided on
/// both axes.
fn unique_id() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::{SystemTime, UNIX_EPOCH};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let pid = std::process::id();
    let seq = COUNTER.fetch_add(1, Ordering::Relaxed);

    format!("{pid:x}-{now:x}-{seq:x}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    // Tests below share the `vd-text-tokenize-*` temp-file prefix with each other
    // (any test that constructs a `Tokenizer` and calls `.tokenize()`), so a
    // directory-snapshot assertion racing another test in the same process is a
    // real flake, not a signal — serialize them.
    static TEMP_FILE_LOCK: Mutex<()> = Mutex::new(());

    #[test]
    fn missing_sidecar_binary_resolves_to_sidecar_unavailable() {
        let _g = TEMP_FILE_LOCK.lock().unwrap();
        let tok = Tokenizer::with_binary("vd-text-py-definitely-does-not-exist");
        let err = tok.tokenize("hello").unwrap_err();
        assert!(
            matches!(err, LinguisticsError::SidecarUnavailable(_)),
            "expected SidecarUnavailable, got {err:?}"
        );
    }

    #[test]
    fn missing_sidecar_binary_resolves_to_sidecar_unavailable_for_sentence_split() {
        let splitter = SentenceSplitter::with_binary("vd-text-py-definitely-does-not-exist");
        let err = splitter.split("hello. world.").unwrap_err();
        assert!(matches!(err, LinguisticsError::SidecarUnavailable(_)));
    }

    #[test]
    fn missing_sidecar_binary_resolves_to_sidecar_unavailable_for_morph() {
        let morph = Morphology::with_binary("vd-text-py-definitely-does-not-exist");
        let err = morph.analyze("hello").unwrap_err();
        assert!(matches!(err, LinguisticsError::SidecarUnavailable(_)));
    }

    #[test]
    fn missing_binary_does_not_leave_temp_files_behind() {
        let _g = TEMP_FILE_LOCK.lock().unwrap();
        let before: std::collections::HashSet<_> = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name()))
            .filter(|n| n.to_string_lossy().starts_with("vd-text-tokenize-"))
            .collect();

        let tok = Tokenizer::with_binary("vd-text-py-definitely-does-not-exist");
        let _ = tok.tokenize("hello");

        let after: std::collections::HashSet<_> = std::fs::read_dir(std::env::temp_dir())
            .unwrap()
            .filter_map(|e| e.ok().map(|e| e.file_name()))
            .filter(|n| n.to_string_lossy().starts_with("vd-text-tokenize-"))
            .collect();
        assert_eq!(
            before, after,
            "input temp file must be cleaned up on sidecar failure"
        );
    }

    #[test]
    fn unique_id_does_not_collide_across_rapid_calls() {
        let ids: std::collections::HashSet<_> = (0..1000).map(|_| unique_id()).collect();
        assert_eq!(
            ids.len(),
            1000,
            "monotonic counter must break same-tick collisions"
        );
    }

    #[test]
    fn a_real_io_error_is_not_misreported_as_sidecar_unavailable() {
        // A directory can't be executed — this must surface as a distinct error
        // kind from "binary not found", not silently coalesce into the same
        // fallback-triggering variant.
        let err = run_sidecar(".", &[]).unwrap_err();
        assert!(
            !matches!(err, LinguisticsError::SidecarUnavailable(_)),
            "a real spawn failure other than NotFound must not read as SidecarUnavailable, got {err:?}"
        );
    }
}
