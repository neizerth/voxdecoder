//! Shared local linguistic primitives (ADR 0013).
//!
//! Rust-native: terminology matching ([`term_matcher`]), text similarity
//! ([`similarity`]), declarative rule loading ([`rule_engine`]), language
//! packs, shared disfluency helpers. Optional Natasha/razdel access via
//! [`linguistics`] → `vd-text-py` subprocess (never a hard dependency).
//!
//! No CLI, no transcript-cleanup policy — capabilities own pipelines;
//! this crate owns reusable primitives.

pub mod disfluency;
pub mod language_packs;
pub mod linguistics;
pub mod rule_engine;
pub mod similarity;
pub mod term_matcher;
