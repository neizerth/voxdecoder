//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).
//!
//! On by default, own capability/binary (not `vd-postprocess`'s generic
//! runner). Default backend is GigaChat (cloud — switched from local Ollama
//! because Ollama was too slow on Apple M1); Ollama stays fully supported as
//! a `--backend ollama` local-only alternative. Writes in place, same file,
//! matching every other `fix-*` stage's chaining convention.

pub mod chunk;
pub mod cli;
pub mod gigachat;
pub mod hygiene;
pub mod materials;
pub mod ollama;
pub mod prompt;
pub mod run;

pub use gigachat::{GigaChatClient, GigaChatError};
pub use ollama::{OllamaClient, OllamaError};
pub use prompt::Strategy;
pub use run::{run, RunError, RunOutcome, RunRequest};
