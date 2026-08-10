//! BuildOptions — executor + transcribe defaults (not Meeting Model).

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BuildOptions {
    #[serde(default)]
    pub executor: ExecutorOptions,
    #[serde(default)]
    pub transcribe: TranscribeDefaults,
    /// Generative style-polish pass (ADR 0020 Tier 2) — on by default. `false`
    /// drops the `fix-ai` step from the meeting pipeline entirely.
    #[serde(default = "default_true")]
    pub ai_clean_enabled: bool,
    /// Prompt-file-driven cloud postprocess (ADR 0022) — **off by default**,
    /// explicit opt-in (Decision 5: consent before sending a transcript to a
    /// third-party API). `true` adds the step; it no-ops on its own when
    /// `prompts/` next to the meeting output has nothing in it.
    #[serde(default)]
    pub cloud_postprocess: bool,
    /// On by default. `false` skips writing `out/{stem}.raw.md` (ADR 0023
    /// Decision 1) — the deterministic pipeline's own result, before any AI
    /// touches it.
    #[serde(default = "default_true")]
    pub raw_copy_enabled: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        Self {
            executor: ExecutorOptions::default(),
            transcribe: TranscribeDefaults::default(),
            ai_clean_enabled: true,
            cloud_postprocess: false,
            raw_copy_enabled: true,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExecutorOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_parallel: Option<u32>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub continue_on_error: bool,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub resources: BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct TranscribeDefaults {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Preprocess playback speed (e.g. 1.5 / 2.0 / 2.2). Remapped via TimeMap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub overwrite: bool,
}

#[allow(clippy::trivially_copy_pass_by_ref)] // serde skip_serializing_if signature
fn is_false(v: &bool) -> bool {
    !*v
}
