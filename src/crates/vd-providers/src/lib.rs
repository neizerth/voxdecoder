//! Cloud provider credential/config registry (ADR 0022): `providers` key in
//! `voxdecoder.config.json`, global + local, git-style layering — local
//! overrides global field-by-field, not whole-entry replacement.
//!
//! Also owns `fix_ai.backend` — the preferred default LLM backend for
//! `vd-fix-ai` (same file, same layering).
//!
//! Extracted from `vd-postprocess` so lighter-weight callers (`vdctl`,
//! `vd-fix-ai`) can read/write this same file without pulling in
//! `vd-postprocess`'s HTTP runner dependencies (ureq, etc).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// Built-in `vd-fix-ai` backends. `claude` is accepted as an alias for
/// `anthropic` via [`canonicalize_fix_ai_backend`].
pub const FIX_AI_BACKENDS: &[&str] = &["openai", "gigachat", "anthropic", "ollama"];

/// Hardcoded fallback when neither CLI nor config names a backend.
pub const DEFAULT_FIX_AI_BACKEND: &str = "openai";

/// Default generation temperature for all fix-ai backends (conservative polish).
pub const DEFAULT_TEMPERATURE: f64 = 0.1;

/// Default per-request HTTP timeout (seconds) for fix-ai backends.
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;

/// Top-level provider fields (`api_key`/`model`/`url`) plus known `options.*`
/// knobs writable via `vdctl config set <provider>.<field>`.
pub const PROVIDER_TOP_FIELDS: &[&str] = &["api_key", "model", "url"];

/// Option keys stored under `providers.<type>.options` and settable as
/// flat `<type>.<key>` from vdctl.
pub const PROVIDER_OPTION_FIELDS: &[&str] = &[
    "temperature",
    "timeout_secs",
    "max_tokens",
    "host",
    "oauth_url",
    "scope",
    "num_ctx",
    "num_predict",
];

/// `true` when `field` is a known top-level or option provider field.
pub fn is_known_provider_field(field: &str) -> bool {
    PROVIDER_TOP_FIELDS.contains(&field) || PROVIDER_OPTION_FIELDS.contains(&field)
}

/// One provider entry — `RunnerSpec`-shaped (ADR 0022 Decision 7), plus a
/// `credentials` map (label → token) living in the same entry rather than a
/// separate top-level secrets key.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderConfig {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub options: BTreeMap<String, serde_json::Value>,
    /// Label → token (e.g. `"default"`, `"personal"`). Never referenced by
    /// this struct alone — a prompt file's third dot-segment (ADR 0022
    /// Decision 7) picks which label to resolve at call time.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub credentials: BTreeMap<String, String>,
}

impl ProviderConfig {
    /// Local field wins when set; global fills in the rest. `credentials`
    /// maps merge key-by-key (local label wins on collision).
    fn merge_local_over(global: &Self, local: &Self) -> Self {
        let mut credentials = global.credentials.clone();
        credentials.extend(local.credentials.clone());
        let mut options = global.options.clone();
        options.extend(local.options.clone());
        Self {
            model: local.model.clone().or_else(|| global.model.clone()),
            url: local.url.clone().or_else(|| global.url.clone()),
            options,
            credentials,
        }
    }

    /// String option (`host`, `oauth_url`, `scope`, …). Accepts JSON string
    /// or any value's display form.
    pub fn option_str(&self, key: &str) -> Option<&str> {
        self.options.get(key).and_then(|v| v.as_str())
    }

    /// Float option (`temperature`). Accepts JSON number or numeric string.
    pub fn option_f64(&self, key: &str) -> Option<f64> {
        let v = self.options.get(key)?;
        if let Some(n) = v.as_f64() {
            return Some(n);
        }
        v.as_str()?.parse().ok()
    }

    /// Unsigned option (`timeout_secs`, `max_tokens`, …).
    pub fn option_u64(&self, key: &str) -> Option<u64> {
        let v = self.options.get(key)?;
        if let Some(n) = v.as_u64() {
            return Some(n);
        }
        if let Some(n) = v.as_i64() {
            return u64::try_from(n).ok();
        }
        v.as_str()?.parse().ok()
    }

    /// Signed option (`num_ctx`, `num_predict`).
    pub fn option_i64(&self, key: &str) -> Option<i64> {
        let v = self.options.get(key)?;
        if let Some(n) = v.as_i64() {
            return Some(n);
        }
        if let Some(n) = v.as_u64() {
            return i64::try_from(n).ok();
        }
        v.as_str()?.parse().ok()
    }

    pub fn temperature_or_default(&self) -> f64 {
        self.option_f64("temperature")
            .unwrap_or(DEFAULT_TEMPERATURE)
    }

    pub fn timeout_secs_or_default(&self) -> u64 {
        self.option_u64("timeout_secs")
            .filter(|&n| n > 0)
            .unwrap_or(DEFAULT_TIMEOUT_SECS)
    }
}

/// Defaults for the Tier 2 `vd-fix-ai` polish pass.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FixAiConfig {
    /// Preferred backend when the CLI/job omits `--backend` /
    /// `options.backend`. One of [`FIX_AI_BACKENDS`] (after
    /// [`canonicalize_fix_ai_backend`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub backend: Option<String>,
}

/// `{ "providers": { ... }, "fix_ai": { "backend": "..." } }`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvidersFile {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fix_ai: Option<FixAiConfig>,
}

impl ProvidersFile {
    fn merge_local_over(global: &Self, local: &Self) -> Self {
        let mut providers = global.providers.clone();
        for (ty, local_cfg) in &local.providers {
            let merged = providers.get(ty).map_or_else(
                || local_cfg.clone(),
                |global_cfg| ProviderConfig::merge_local_over(global_cfg, local_cfg),
            );
            providers.insert(ty.clone(), merged);
        }
        let fix_ai = match (&global.fix_ai, &local.fix_ai) {
            (_, Some(local_cfg)) => Some(FixAiConfig {
                backend: local_cfg
                    .backend
                    .clone()
                    .or_else(|| global.fix_ai.as_ref().and_then(|g| g.backend.clone())),
            }),
            (Some(g), None) => Some(g.clone()),
            (None, None) => None,
        };
        Self { providers, fix_ai }
    }
}

/// Canonical provider-type name for a CLI-facing alias. Only `claude` maps
/// to `anthropic` today — everything else passes through unchanged.
pub fn canonicalize_provider_type(provider_type: &str) -> &str {
    match provider_type {
        "claude" => "anthropic",
        other => other,
    }
}

/// Same aliasing as [`canonicalize_provider_type`], kept as a named helper
/// so fix-ai call sites read clearly.
pub fn canonicalize_fix_ai_backend(backend: &str) -> &str {
    canonicalize_provider_type(backend)
}

/// `true` when `backend` (after alias canonicalize) is a known fix-ai backend.
pub fn is_known_fix_ai_backend(backend: &str) -> bool {
    FIX_AI_BACKENDS.contains(&canonicalize_fix_ai_backend(backend))
}

/// Resolve the preferred fix-ai backend from merged global+local config.
/// Falls back to [`DEFAULT_FIX_AI_BACKEND`] when unset / unknown.
pub fn resolve_fix_ai_backend(project_root: Option<&Path>) -> String {
    let Ok(file) = load_providers(project_root) else {
        return DEFAULT_FIX_AI_BACKEND.to_string();
    };
    resolve_fix_ai_backend_from(&file)
}

/// Same as [`resolve_fix_ai_backend`] but against an already-loaded file
/// (tests / callers that already have the merge).
pub fn resolve_fix_ai_backend_from(file: &ProvidersFile) -> String {
    let Some(raw) = file
        .fix_ai
        .as_ref()
        .and_then(|c| c.backend.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return DEFAULT_FIX_AI_BACKEND.to_string();
    };
    let canon = canonicalize_fix_ai_backend(raw);
    if FIX_AI_BACKENDS.contains(&canon) {
        canon.to_string()
    } else {
        DEFAULT_FIX_AI_BACKEND.to_string()
    }
}

/// Read `fix_ai.backend` from a single config file (no merge). `None` when
/// unset — same "nothing configured" meaning as [`get_field`].
pub fn get_fix_ai_backend(path: &Path) -> Result<Option<String>, String> {
    let file = load_providers_file(path)?;
    Ok(file.fix_ai.and_then(|c| c.backend))
}

/// Write `fix_ai.backend` at `path`. Creates parent dirs / file if missing.
/// Rejects unknown backends (after alias canonicalize).
pub fn set_fix_ai_backend(path: &Path, backend: &str) -> Result<(), String> {
    let canon = canonicalize_fix_ai_backend(backend.trim());
    if !FIX_AI_BACKENDS.contains(&canon) {
        return Err(format!(
            "unknown fix-ai backend: {backend} (expected one of: {})",
            FIX_AI_BACKENDS.join(", ")
        ));
    }
    let mut file = load_providers_file(path)?;
    let entry = file.fix_ai.get_or_insert_with(FixAiConfig::default);
    entry.backend = Some(canon.to_string());
    write_providers_file(path, &file)
}

/// Global config path: `$XDG_CONFIG_HOME/voxdecoder/config.json` or
/// `~/.config/voxdecoder/config.json`.
pub fn global_config_path() -> Result<PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        return Ok(PathBuf::from(xdg).join("voxdecoder/config.json"));
    }
    if let Ok(home) = std::env::var("HOME") {
        return Ok(PathBuf::from(home).join(".config/voxdecoder/config.json"));
    }
    Err("neither HOME nor XDG_CONFIG_HOME set".into())
}

/// Local project config path: `<project_root>/voxdecoder.config.json`.
pub fn local_config_path(project_root: &Path) -> PathBuf {
    project_root.join("voxdecoder.config.json")
}

fn load_providers_file(path: &Path) -> Result<ProvidersFile, String> {
    if !path.is_file() {
        return Ok(ProvidersFile::default());
    }
    let raw = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str(&raw).map_err(|e| format!("parse {}: {e}", path.display()))
}

/// Load + merge global and local provider config.
///
/// Local overrides global, field-by-field (ADR 0022 Decision 3/7). `project_root`
/// is the working directory whose `voxdecoder.config.json` sibling (if any) is
/// the local layer; pass `None` when there is no project scope (global only).
pub fn load_providers(project_root: Option<&Path>) -> Result<ProvidersFile, String> {
    let local_path = project_root.map(local_config_path);
    load_providers_from(&global_config_path()?, local_path.as_deref())
}

/// Same as [`load_providers`] but with explicit file paths.
///
/// Derives nothing from `$HOME`/`$XDG_CONFIG_HOME` — lets tests inject tempdir
/// paths directly instead of mutating the process-global env var (which would
/// race against any other test doing the same in the same binary).
pub fn load_providers_from(
    global_path: &Path,
    local_path: Option<&Path>,
) -> Result<ProvidersFile, String> {
    let global = load_providers_file(global_path)?;
    let Some(local_path) = local_path else {
        return Ok(global);
    };
    let local = load_providers_file(local_path)?;
    Ok(ProvidersFile::merge_local_over(&global, &local))
}

/// Resolve a provider's stored credential for `label`.
///
/// Callers check the `VOXDECODER_<TYPE>_API_KEY` environment variable first
/// (default label only, ADR 0022 Decision 7) — this only covers the config-file
/// half.
pub fn resolve_credential<'a>(
    providers: &'a ProvidersFile,
    provider_type: &str,
    label: &str,
) -> Option<&'a str> {
    providers
        .providers
        .get(provider_type)?
        .credentials
        .get(label)
        .map(String::as_str)
}

/// Env var name for a provider type's default-label credential
/// (`VOXDECODER_<TYPE>_API_KEY`, e.g. `VOXDECODER_OPENAI_API_KEY`).
pub fn env_var_name(provider_type: &str) -> String {
    format!("VOXDECODER_{}_API_KEY", provider_type.to_ascii_uppercase())
}

/// Full resolution order (ADR 0022 Decision 7).
///
/// Env var (default label only), then config-file credential for `label`.
pub fn resolve_api_key(
    providers: &ProvidersFile,
    provider_type: &str,
    label: &str,
) -> Option<String> {
    if label == "default" {
        if let Ok(v) = std::env::var(env_var_name(provider_type)) {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    resolve_credential(providers, provider_type, label).map(str::to_string)
}

/// Read-modify-write a single provider field at `path`.
///
/// `path` is the global or local `voxdecoder.config.json`. Top-level:
/// `api_key`/`model`/`url`. Options (stored under `providers.<type>.options`):
/// `temperature`, `timeout_secs`, `max_tokens`, `host`, `oauth_url`, `scope`,
/// `num_ctx`, `num_predict`. Creates parent dirs and the file itself if missing.
pub fn set_field(path: &Path, provider_type: &str, field: &str, value: &str) -> Result<(), String> {
    let mut file = load_providers_file(path)?;
    let entry = file.providers.entry(provider_type.to_string()).or_default();
    match field {
        "api_key" => {
            entry
                .credentials
                .insert("default".to_string(), value.to_string());
        }
        "model" => entry.model = Some(value.to_string()),
        "url" => entry.url = Some(value.to_string()),
        opt if PROVIDER_OPTION_FIELDS.contains(&opt) => {
            entry
                .options
                .insert(opt.to_string(), parse_option_value(opt, value)?);
        }
        other => {
            return Err(format!(
                "unknown provider field: {other} (expected one of: {}, {})",
                PROVIDER_TOP_FIELDS.join(", "),
                PROVIDER_OPTION_FIELDS.join(", ")
            ));
        }
    }
    write_providers_file(path, &file)
}

/// Read a single provider field (see [`set_field`]). Returns `None` when the
/// provider entry or the specific field is absent.
pub fn get_field(path: &Path, provider_type: &str, field: &str) -> Result<Option<String>, String> {
    let file = load_providers_file(path)?;
    let Some(entry) = file.providers.get(provider_type) else {
        return Ok(None);
    };
    Ok(match field {
        "api_key" => entry.credentials.get("default").cloned(),
        "model" => entry.model.clone(),
        "url" => entry.url.clone(),
        opt if PROVIDER_OPTION_FIELDS.contains(&opt) => entry.options.get(opt).map(|v| match v {
            serde_json::Value::String(s) => s.clone(),
            other => other.to_string(),
        }),
        other => {
            return Err(format!(
                "unknown provider field: {other} (expected one of: {}, {})",
                PROVIDER_TOP_FIELDS.join(", "),
                PROVIDER_OPTION_FIELDS.join(", ")
            ));
        }
    })
}

fn parse_option_value(field: &str, value: &str) -> Result<serde_json::Value, String> {
    let trimmed = value.trim();
    match field {
        "temperature" => trimmed
            .parse::<f64>()
            .map(serde_json::Value::from)
            .map_err(|_| format!("invalid temperature (expected number): {value}")),
        "timeout_secs" | "max_tokens" | "num_ctx" | "num_predict" => trimmed
            .parse::<u64>()
            .map(serde_json::Value::from)
            .map_err(|_| format!("invalid {field} (expected integer): {value}")),
        _ => Ok(serde_json::Value::String(trimmed.to_string())),
    }
}

fn write_providers_file(path: &Path, file: &ProvidersFile) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(file).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Mask a secret for display: keep the last 4 characters, replace the rest
/// with `*`. Secrets of length <= 4 are fully masked (nothing safe to show).
pub fn mask_secret(value: &str) -> String {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() <= 4 {
        return "*".repeat(chars.len().max(4));
    }
    let tail: String = chars[chars.len() - 4..].iter().collect();
    format!("{}{}", "*".repeat(chars.len() - 4), tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn write(path: &Path, json: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, json).unwrap();
    }

    #[test]
    fn missing_files_yield_empty_providers() {
        let dir = TempDir::new().unwrap();
        let cfg = load_providers_file(&dir.path().join("nope.json")).unwrap();
        assert!(cfg.providers.is_empty());
    }

    #[test]
    fn local_field_overrides_global_leaving_others_intact() {
        let global = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    model: Some("gpt-4o".into()),
                    url: Some("https://api.openai.com".into()),
                    options: BTreeMap::new(),
                    credentials: BTreeMap::from([("default".into(), "global-key".into())]),
                },
            )]),
            ..Default::default()
        };
        let local = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    model: Some("gpt-4o-mini".into()),
                    url: None,
                    options: BTreeMap::new(),
                    credentials: BTreeMap::new(),
                },
            )]),
            ..Default::default()
        };
        let merged = ProvidersFile::merge_local_over(&global, &local);
        let openai = &merged.providers["openai"];
        assert_eq!(openai.model.as_deref(), Some("gpt-4o-mini"));
        assert_eq!(openai.url.as_deref(), Some("https://api.openai.com"));
        assert_eq!(openai.credentials.get("default").unwrap(), "global-key");
    }

    #[test]
    fn local_adds_a_credential_label_without_dropping_others() {
        let global = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("default".into(), "g".into())]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        let local = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("personal".into(), "p".into())]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        let merged = ProvidersFile::merge_local_over(&global, &local);
        let creds = &merged.providers["openai"].credentials;
        assert_eq!(creds.get("default").unwrap(), "g");
        assert_eq!(creds.get("personal").unwrap(), "p");
    }

    #[test]
    fn local_only_provider_type_passes_through() {
        let global = ProvidersFile::default();
        let local = ProvidersFile {
            providers: BTreeMap::from([("selfhosted".into(), ProviderConfig::default())]),
            ..Default::default()
        };
        let merged = ProvidersFile::merge_local_over(&global, &local);
        assert!(merged.providers.contains_key("selfhosted"));
    }

    #[test]
    fn load_providers_from_merges_global_and_local_files() {
        let home = TempDir::new().unwrap();
        let global_path = home.path().join("config.json");
        write(
            &global_path,
            r#"{"providers":{"openai":{"model":"gpt-4o","credentials":{"default":"g"}}}}"#,
        );
        let project = TempDir::new().unwrap();
        let local_path = local_config_path(project.path());
        write(
            &local_path,
            r#"{"providers":{"openai":{"credentials":{"personal":"p"}}}}"#,
        );
        let merged = load_providers_from(&global_path, Some(&local_path)).unwrap();
        let openai = &merged.providers["openai"];
        assert_eq!(openai.model.as_deref(), Some("gpt-4o"));
        assert_eq!(openai.credentials.get("default").unwrap(), "g");
        assert_eq!(openai.credentials.get("personal").unwrap(), "p");
    }

    #[test]
    fn env_var_name_uppercases_type() {
        assert_eq!(env_var_name("openai"), "VOXDECODER_OPENAI_API_KEY");
        assert_eq!(env_var_name("gigachat"), "VOXDECODER_GIGACHAT_API_KEY");
    }

    #[test]
    fn resolve_api_key_prefers_env_for_default_label() {
        std::env::set_var("VOXDECODER_OPENAI_API_KEY", "from-env");
        let providers = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("default".into(), "from-file".into())]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        assert_eq!(
            resolve_api_key(&providers, "openai", "default").as_deref(),
            Some("from-env")
        );
        std::env::remove_var("VOXDECODER_OPENAI_API_KEY");
    }

    #[test]
    fn resolve_api_key_falls_back_to_file_when_env_unset() {
        std::env::remove_var("VOXDECODER_ANTHROPIC_API_KEY");
        let providers = ProvidersFile {
            providers: BTreeMap::from([(
                "anthropic".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("default".into(), "from-file".into())]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        assert_eq!(
            resolve_api_key(&providers, "anthropic", "default").as_deref(),
            Some("from-file")
        );
    }

    #[test]
    fn resolve_api_key_non_default_label_never_checks_env() {
        std::env::set_var("VOXDECODER_OPENAI_API_KEY", "from-env");
        let providers = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("personal".into(), "from-file".into())]),
                    ..Default::default()
                },
            )]),
            ..Default::default()
        };
        assert_eq!(
            resolve_api_key(&providers, "openai", "personal").as_deref(),
            Some("from-file")
        );
        std::env::remove_var("VOXDECODER_OPENAI_API_KEY");
    }

    #[test]
    fn resolve_api_key_none_when_nothing_set() {
        std::env::remove_var("VOXDECODER_MYSTERY_API_KEY");
        let providers = ProvidersFile::default();
        assert_eq!(resolve_api_key(&providers, "mystery", "default"), None);
    }

    #[test]
    fn canonicalize_maps_claude_to_anthropic() {
        assert_eq!(canonicalize_provider_type("claude"), "anthropic");
        assert_eq!(canonicalize_provider_type("anthropic"), "anthropic");
        assert_eq!(canonicalize_provider_type("openai"), "openai");
    }

    #[test]
    fn set_field_creates_file_and_parent_dirs() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("nested/config.json");
        set_field(&path, "gigachat", "api_key", "secret123").unwrap();
        let loaded = load_providers_file(&path).unwrap();
        assert_eq!(
            loaded.providers["gigachat"]
                .credentials
                .get("default")
                .unwrap(),
            "secret123"
        );
    }

    #[test]
    fn set_field_preserves_other_providers_and_fields() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        write(
            &path,
            r#"{"providers":{"openai":{"model":"gpt-4o","credentials":{"default":"o"}}}}"#,
        );
        set_field(&path, "gigachat", "api_key", "g-secret").unwrap();
        let loaded = load_providers_file(&path).unwrap();
        assert_eq!(loaded.providers["openai"].model.as_deref(), Some("gpt-4o"));
        assert_eq!(loaded.providers["openai"].credentials["default"], "o");
        assert_eq!(
            loaded.providers["gigachat"].credentials["default"],
            "g-secret"
        );
    }

    #[test]
    fn set_field_model_and_url_do_not_touch_credentials() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        set_field(&path, "openai", "api_key", "k").unwrap();
        set_field(&path, "openai", "model", "gpt-4o-mini").unwrap();
        set_field(&path, "openai", "url", "https://example.com").unwrap();
        let loaded = load_providers_file(&path).unwrap();
        let entry = &loaded.providers["openai"];
        assert_eq!(entry.credentials["default"], "k");
        assert_eq!(entry.model.as_deref(), Some("gpt-4o-mini"));
        assert_eq!(entry.url.as_deref(), Some("https://example.com"));
    }

    #[test]
    fn set_field_rejects_unknown_field() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let err = set_field(&path, "openai", "bogus", "x").unwrap_err();
        assert!(err.contains("unknown provider field"));
    }

    #[test]
    fn set_get_option_fields_roundtrip_as_typed_json() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        set_field(&path, "openai", "temperature", "0.25").unwrap();
        set_field(&path, "openai", "timeout_secs", "90").unwrap();
        set_field(&path, "openai", "max_tokens", "2048").unwrap();
        set_field(&path, "gigachat", "oauth_url", "https://oauth.example").unwrap();
        set_field(&path, "ollama", "host", "http://127.0.0.1:11434").unwrap();
        assert_eq!(
            get_field(&path, "openai", "temperature")
                .unwrap()
                .as_deref(),
            Some("0.25")
        );
        assert_eq!(
            get_field(&path, "openai", "timeout_secs")
                .unwrap()
                .as_deref(),
            Some("90")
        );
        let loaded = load_providers_file(&path).unwrap();
        let openai = &loaded.providers["openai"];
        assert!((openai.temperature_or_default() - 0.25).abs() < f64::EPSILON);
        assert_eq!(openai.timeout_secs_or_default(), 90);
        assert_eq!(openai.option_u64("max_tokens"), Some(2048));
        assert_eq!(
            loaded.providers["gigachat"].option_str("oauth_url"),
            Some("https://oauth.example")
        );
        assert_eq!(
            loaded.providers["ollama"].option_str("host"),
            Some("http://127.0.0.1:11434")
        );
    }

    #[test]
    fn set_temperature_rejects_non_numeric() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let err = set_field(&path, "openai", "temperature", "hot").unwrap_err();
        assert!(err.contains("invalid temperature"));
    }

    #[test]
    fn get_field_returns_none_for_missing_provider() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        assert_eq!(get_field(&path, "openai", "api_key").unwrap(), None);
    }

    #[test]
    fn get_field_roundtrips_set_field() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        set_field(&path, "openai", "api_key", "roundtrip-key").unwrap();
        assert_eq!(
            get_field(&path, "openai", "api_key").unwrap().as_deref(),
            Some("roundtrip-key")
        );
    }

    #[test]
    fn mask_secret_keeps_last_four_chars() {
        assert_eq!(mask_secret("sk-abcdef1234"), "*********1234");
    }

    #[test]
    fn mask_secret_fully_masks_short_values() {
        assert_eq!(mask_secret("abc"), "****");
        assert_eq!(mask_secret(""), "****");
    }

    #[test]
    fn resolve_fix_ai_backend_defaults_to_openai() {
        assert_eq!(
            resolve_fix_ai_backend_from(&ProvidersFile::default()),
            DEFAULT_FIX_AI_BACKEND
        );
    }

    #[test]
    fn resolve_fix_ai_backend_reads_config_and_aliases_claude() {
        let file = ProvidersFile {
            fix_ai: Some(FixAiConfig {
                backend: Some("claude".into()),
            }),
            ..Default::default()
        };
        assert_eq!(resolve_fix_ai_backend_from(&file), "anthropic");
    }

    #[test]
    fn resolve_fix_ai_backend_unknown_falls_back() {
        let file = ProvidersFile {
            fix_ai: Some(FixAiConfig {
                backend: Some("bogus".into()),
            }),
            ..Default::default()
        };
        assert_eq!(resolve_fix_ai_backend_from(&file), DEFAULT_FIX_AI_BACKEND);
    }

    #[test]
    fn local_fix_ai_backend_overrides_global() {
        let global = ProvidersFile {
            fix_ai: Some(FixAiConfig {
                backend: Some("openai".into()),
            }),
            ..Default::default()
        };
        let local = ProvidersFile {
            fix_ai: Some(FixAiConfig {
                backend: Some("gigachat".into()),
            }),
            ..Default::default()
        };
        let merged = ProvidersFile::merge_local_over(&global, &local);
        assert_eq!(resolve_fix_ai_backend_from(&merged), "gigachat");
    }

    #[test]
    fn set_get_fix_ai_backend_roundtrip_preserves_providers() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        set_field(&path, "openai", "api_key", "k").unwrap();
        set_fix_ai_backend(&path, "gigachat").unwrap();
        assert_eq!(
            get_fix_ai_backend(&path).unwrap().as_deref(),
            Some("gigachat")
        );
        assert_eq!(
            get_field(&path, "openai", "api_key").unwrap().as_deref(),
            Some("k")
        );
    }

    #[test]
    fn set_fix_ai_backend_rejects_unknown() {
        let dir = TempDir::new().unwrap();
        let path = dir.path().join("config.json");
        let err = set_fix_ai_backend(&path, "bogus").unwrap_err();
        assert!(err.contains("unknown fix-ai backend"));
    }

    #[test]
    fn canonicalize_fix_ai_backend_aliases_claude() {
        assert_eq!(canonicalize_fix_ai_backend("claude"), "anthropic");
        assert_eq!(canonicalize_fix_ai_backend("openai"), "openai");
        assert!(is_known_fix_ai_backend("claude"));
        assert!(!is_known_fix_ai_backend("bogus"));
    }
}
