//! Config management: list/get/set/path (I7).

use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;

/// Get config directory path (~/.config/vd-audio or $XDG_CONFIG_HOME/vd-audio).
pub fn config_dir() -> Result<PathBuf, String> {
    if let Ok(xdg) = std::env::var("XDG_CONFIG_HOME") {
        Ok(PathBuf::from(xdg).join("vd-audio"))
    } else if let Ok(home) = std::env::var("HOME") {
        Ok(PathBuf::from(home).join(".config/vd-audio"))
    } else {
        Err("neither HOME nor XDG_CONFIG_HOME set".into())
    }
}

/// Get config file path.
fn config_file() -> Result<PathBuf, String> {
    Ok(config_dir()?.join("config.json"))
}

/// Load config from file or return empty JSON.
fn load_config() -> Result<Value, String> {
    let path = config_file()?;
    if path.exists() {
        let content = fs::read_to_string(&path)
            .map_err(|e| format!("read config: {}", e))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("parse config JSON: {}", e))
    } else {
        Ok(json!({}))
    }
}

/// Save config to file.
fn save_config(cfg: &Value) -> Result<(), String> {
    let path = config_file()?;
    let dir = path.parent().ok_or("no parent directory")?;
    fs::create_dir_all(dir)
        .map_err(|e| format!("mkdir: {}", e))?;
    let content = serde_json::to_string_pretty(cfg)
        .map_err(|e| format!("serialize config: {}", e))?;
    fs::write(&path, content)
        .map_err(|e| format!("write config: {}", e))
}

/// Render config keys/values as display lines. Errors if the config file's
/// top-level JSON isn't an object (e.g. hand-edited to an array or scalar).
fn format_config_list(cfg: &Value) -> Result<Vec<String>, String> {
    let obj = cfg
        .as_object()
        .ok_or_else(|| "config.json is malformed: expected a JSON object at top level".to_string())?;
    if obj.is_empty() {
        Ok(vec!["No config keys set".to_string()])
    } else {
        Ok(obj.iter().map(|(k, v)| format!("{}: {}", k, v)).collect())
    }
}

/// List all config keys and values.
pub fn list() -> Result<(), String> {
    let cfg = load_config()?;
    for line in format_config_list(&cfg)? {
        println!("{}", line);
    }
    Ok(())
}

/// Get single config key value.
pub fn get(key: &str) -> Result<(), String> {
    let cfg = load_config()?;
    match cfg.get(key) {
        Some(value) => println!("{}", value),
        None => println!("(not set)"),
    }
    Ok(())
}

/// Read a single string-valued config key without printing — for callers
/// that need the value itself (e.g. resolving a CLI flag's default from a
/// persisted `vdctl config set` value). `None` when unset or non-string.
pub fn get_value(key: &str) -> Option<String> {
    let cfg = load_config().ok()?;
    cfg.get(key)?.as_str().map(str::to_string)
}

/// Set config key to value.
pub fn set(key: &str, value: &str) -> Result<(), String> {
    let mut cfg = load_config()?;
    let obj = cfg
        .as_object_mut()
        .ok_or_else(|| "config.json is malformed: expected a JSON object at top level".to_string())?;
    obj.insert(key.to_string(), json!(value));
    save_config(&cfg)?;
    println!("Set {}: {}", key, value);
    Ok(())
}

/// Show config file path.
pub fn show_path() -> Result<(), String> {
    let path = config_file()?;
    println!("{}", path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_dir_uses_xdg() {
        std::env::set_var("XDG_CONFIG_HOME", "/tmp/xdg");
        let dir = config_dir().unwrap();
        assert!(dir.to_string_lossy().contains("xdg"));
    }

    #[test]
    fn config_file_returns_path() {
        let path = config_file().unwrap();
        assert!(path.to_string_lossy().contains("config.json"));
    }

    #[test]
    fn load_empty_config() {
        let cfg = load_config().unwrap();
        assert!(cfg.is_object());
    }

    #[test]
    fn format_config_list_empty_object() {
        let cfg = json!({});
        let lines = format_config_list(&cfg).unwrap();
        assert_eq!(lines, vec!["No config keys set"]);
    }

    #[test]
    fn format_config_list_with_keys() {
        let cfg = json!({"asr": "gigaam"});
        let lines = format_config_list(&cfg).unwrap();
        assert_eq!(lines, vec!["asr: \"gigaam\""]);
    }

    #[test]
    fn format_config_list_rejects_non_object() {
        let cfg = json!([1, 2, 3]);
        let result = format_config_list(&cfg);
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("malformed"));
    }
}
