//! `vdctl config` command.

use std::path::Path;
use std::process::Command;

use serde_json::json;

use super::{is_fix_ai_backend_key, parse_provider_key, provider_config_path, ConfigAction};
use crate::config::{self, PlatformConfig};
use crate::error::Error;

pub(super) fn config_cmd(
    path: &Path,
    cfg: &mut PlatformConfig,
    action: ConfigAction,
    json: bool,
) -> Result<(), Error> {
    match action {
        ConfigAction::Path => {
            println!("{}", path.display());
            Ok(())
        }
        ConfigAction::List => {
            let value = json!({
                "workspace": cfg.workspace.as_ref().map(|p| p.display().to_string()),
                "build": cfg.build.as_str(),
                "auto_build": cfg.auto_build.as_str(),
                "auto_start_mcp": cfg.auto_start_mcp,
                "transport": cfg.transport,
                "tcp": cfg.tcp,
                "http": cfg.http,
                "socket": cfg.socket.as_ref().map(|p| p.display().to_string()),
                "data_dir": cfg.data_dir.as_ref().map(|p| p.display().to_string()),
            });
            crate::output::emit_value(json, value, |v| {
                println!("{}", serde_json::to_string_pretty(v).unwrap_or_default());
            })
        }
        ConfigAction::Get { key, global } => config_get(cfg, key, global),
        ConfigAction::Set { key, value, global } => config_set(path, cfg, key, value, global),
        ConfigAction::Edit => config_edit(path, cfg),
    }
}

fn config_get(cfg: &PlatformConfig, key: String, global: bool) -> Result<(), Error> {
    if is_fix_ai_backend_key(&key) {
        let provider_path = provider_config_path(global)?;
        let Some(v) = vd_providers::get_fix_ai_backend(&provider_path).map_err(Error::Message)?
        else {
            return Err(Error::Usage(format!("unknown or unset key: {key}")));
        };
        println!("{v}");
        return Ok(());
    }
    if let Some((provider, field)) = parse_provider_key(&key) {
        let provider_path = provider_config_path(global)?;
        let v = vd_providers::get_field(&provider_path, provider, field).map_err(Error::Message)?;
        let Some(v) = v else {
            return Err(Error::Usage(format!("unknown or unset key: {key}")));
        };
        let shown = if field == "api_key" {
            vd_providers::mask_secret(&v)
        } else {
            v
        };
        println!("{shown}");
        return Ok(());
    }
    let Some(v) = config::get(cfg, &key) else {
        return Err(Error::Usage(format!("unknown or unset key: {key}")));
    };
    println!("{v}");
    Ok(())
}

fn config_set(
    path: &Path,
    cfg: &mut PlatformConfig,
    key: String,
    value: String,
    global: bool,
) -> Result<(), Error> {
    if is_fix_ai_backend_key(&key) {
        let provider_path = provider_config_path(global)?;
        vd_providers::set_fix_ai_backend(&provider_path, &value).map_err(Error::Message)?;
        return Ok(());
    }
    if let Some((provider, field)) = parse_provider_key(&key) {
        let provider_path = provider_config_path(global)?;
        vd_providers::set_field(&provider_path, provider, field, &value).map_err(Error::Message)?;
        return Ok(());
    }
    config::set(cfg, &key, &value).map_err(Error::Usage)?;
    config::save(path, cfg).map_err(Error::Message)?;
    Ok(())
}

fn config_edit(path: &Path, cfg: &PlatformConfig) -> Result<(), Error> {
    let editor = std::env::var("EDITOR").unwrap_or_else(|_| "vi".into());
    if !path.exists() {
        config::save(path, cfg).map_err(Error::Message)?;
    }
    let status = Command::new(editor)
        .arg(path)
        .status()
        .map_err(|e| Error::Message(e.to_string()))?;
    if status.success() {
        Ok(())
    } else {
        Err(Error::Message(format!("editor exited with {status}")))
    }
}
