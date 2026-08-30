//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).
//!
//! On by default, own capability/binary (not `vd-postprocess`'s generic
//! runner). Default backend is OpenAI (`gpt-4o`), overridable via
//! `vdctl config set fix-ai.backend …` / `--backend`. GigaChat, Anthropic,
//! and Ollama stay available. Writes in place, same file, matching every
//! other `fix-*` stage's chaining convention.

pub mod anthropic;
pub mod chunk;
pub mod cli;
pub mod gigachat;
pub mod hygiene;
pub mod materials;
pub mod ollama;
pub mod openai;
pub mod prompt;
pub mod run;

pub use anthropic::{AnthropicClient, AnthropicError};
pub use gigachat::{GigaChatClient, GigaChatError};
pub use ollama::{OllamaClient, OllamaError};
pub use openai::{OpenAiClient, OpenAiError};
pub use prompt::Strategy;
pub use run::{run, RunError, RunOutcome, RunRequest};
