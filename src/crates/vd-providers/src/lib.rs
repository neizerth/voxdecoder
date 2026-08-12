//! Cloud provider credential/config registry (ADR 0022): `providers` key in
//! `voxdecoder.config.json`, global + local, git-style layering — local
//! overrides global field-by-field, not whole-entry replacement.
//!
//! Extracted from `vd-postprocess` so lighter-weight callers (`vdctl`,
//! `vd-fix-ai`) can read/write this same file without pulling in
//! `vd-postprocess`'s HTTP runner dependencies (ureq, etc).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

/// One provider entry — `RunnerSpec`-shaped (ADR 0022 Decision 7), plus a
/// `credentials` map (label → token) living in the same entry rather than a
/// separate top-level secrets key.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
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
}

/// `{ "providers": { "<type>": ProviderConfig, ... } }`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct ProvidersFile {
    #[serde(default)]
    pub providers: BTreeMap<String, ProviderConfig>,
}

impl ProvidersFile {
    fn merge_local_over(global: &Self, local: &Self) -> Self {
        let mut providers = global.providers.clone();
        for (ty, local_cfg) in &local.providers {
            let merged = match providers.get(ty) {
                Some(global_cfg) => ProviderConfig::merge_local_over(global_cfg, local_cfg),
                None => local_cfg.clone(),
            };
            providers.insert(ty.clone(), merged);
        }
        Self { providers }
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

/// Global config path: `$XDG_CONFIG_HOME/voxdecoder/config.json` or
/// `~/.config/voxdecoder/config.json`.
pub fn global_config_path() -> Result<PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        Ok(PathBuf::from(xdg).join("voxdecoder/config.json"))
    } else if let Ok(home) = std::env::var("HOME") {
        Ok(PathBuf::from(home).join(".config/voxdecoder/config.json"))
    } else {
        Err("neither HOME nor XDG_CONFIG_HOME set".into())
    }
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

/// Load + merge global and local provider config (local overrides global,
/// field-by-field — ADR 0022 Decision 3/7). `project_root` is the working
/// directory whose `voxdecoder.config.json` sibling (if any) is the local
/// layer; pass `None` when there is no project scope (global only).
pub fn load_providers(project_root: Option<&Path>) -> Result<ProvidersFile, String> {
    let local_path = project_root.map(local_config_path);
    load_providers_from(&global_config_path()?, local_path.as_deref())
}

/// Same as [`load_providers`] but with explicit file paths instead of
/// deriving them from `$HOME`/`$XDG_CONFIG_HOME` — lets tests inject tempdir
/// paths directly instead of mutating the process-global env var (which
/// would race against any other test doing the same in the same binary).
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

/// Resolve a provider's stored credential for `label`. Callers check the
/// `VOXDECODER_<TYPE>_API_KEY` environment variable first (default label
/// only, ADR 0022 Decision 7) — this only covers the config-file half.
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

/// Full resolution order (ADR 0022 Decision 7): env var (default label
/// only), then config-file credential for `label`.
pub fn resolve_api_key(providers: &ProvidersFile, provider_type: &str, label: &str) -> Option<String> {
    if label == "default" {
        if let Ok(v) = std::env::var(env_var_name(provider_type)) {
            if !v.is_empty() {
                return Some(v);
            }
        }
    }
    resolve_credential(providers, provider_type, label).map(str::to_string)
}

/// Read-modify-write a single provider field (`model`/`url`) or the
/// `default`-label credential at `path` (either the global or a local
/// `voxdecoder.config.json` — caller picks which). Creates parent
/// directories and the file itself if missing. Does not touch any other
/// provider entry or field.
pub fn set_field(path: &Path, provider_type: &str, field: &str, value: &str) -> Result<(), String> {
    let mut file = load_providers_file(path)?;
    let entry = file.providers.entry(provider_type.to_string()).or_default();
    match field {
        "api_key" => {
            entry.credentials.insert("default".to_string(), value.to_string());
        }
        "model" => entry.model = Some(value.to_string()),
        "url" => entry.url = Some(value.to_string()),
        other => return Err(format!("unknown provider field: {other}")),
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("mkdir {}: {e}", parent.display()))?;
    }
    let json = serde_json::to_string_pretty(&file).map_err(|e| e.to_string())?;
    std::fs::write(path, json).map_err(|e| format!("write {}: {e}", path.display()))
}

/// Read a single provider field (`model`/`url`) or the `default`-label
/// credential at `path`. Returns `None` when the provider entry or the
/// specific field is absent — same "nothing configured" meaning either way.
pub fn get_field(path: &Path, provider_type: &str, field: &str) -> Result<Option<String>, String> {
    let file = load_providers_file(path)?;
    let Some(entry) = file.providers.get(provider_type) else {
        return Ok(None);
    };
    Ok(match field {
        "api_key" => entry.credentials.get("default").cloned(),
        "model" => entry.model.clone(),
        "url" => entry.url.clone(),
        other => return Err(format!("unknown provider field: {other}")),
    })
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
        };
        let local = ProvidersFile {
            providers: BTreeMap::from([(
                "openai".into(),
                ProviderConfig {
                    credentials: BTreeMap::from([("personal".into(), "p".into())]),
                    ..Default::default()
                },
            )]),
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
            loaded.providers["gigachat"].credentials.get("default").unwrap(),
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
        assert_eq!(loaded.providers["gigachat"].credentials["default"], "g-secret");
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
}
