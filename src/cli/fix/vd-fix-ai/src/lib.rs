//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).
//!
//! Off by default, own capability/binary (not `vd-postprocess`'s generic
//! runner). Local Ollama backend only. Non-destructive: writes a
//! `{stem}.ai-clean.{ext}` sibling, never touches the deterministic
//! `.fixed`/`.md` artifacts every other `fix-*` stage produces.

pub mod chunk;
pub mod cli;
pub mod hygiene;
pub mod ollama;
pub mod prompt;
pub mod run;

pub use ollama::{OllamaClient, OllamaError};
pub use prompt::Strategy;
pub use run::{run, RunError, RunOutcome, RunRequest};
