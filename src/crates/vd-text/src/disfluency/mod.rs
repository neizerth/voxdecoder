//! Disfluency cleanup — fillers, orphan letters, stuttering (ADR 012 + ADR 014).
//!
//! Deterministic removal of speech artifacts without language models.

pub mod detector;
pub mod dictionary;
pub mod fixer;
pub mod patterns;

pub use detector::{ArtifactType, DisfluencyDetector, DisfluencyHit};
pub use dictionary::DisfluencyDictionary;
pub use fixer::{DisfluencyFixer, Mode};
