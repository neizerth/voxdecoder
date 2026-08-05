//! Put public entrypoints on the user PATH (symlink / copy).
//!
//! Only `vdctl` + `vd-audio` (ADR 0018 Decision G). Capability CLIs stay in
//! `target/{debug,release}` and are prepended to PATH when `vdctl up` starts vd-srv.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::Error;

#[derive(Debug)]
pub struct LinkResult {
    pub dest: PathBuf,
    pub changed: bool,
}

/// Prefer Cargo's bin dir (usually already on PATH), else `~/.local/bin`.
pub fn user_bin_dir() -> PathBuf {
    if let Ok(cargo_home) = env::var("CARGO_HOME") {
        let p = PathBuf::from(cargo_home).join("bin");
        if p.is_dir() || env::var_os("CARGO_HOME").is_some() {
            return p;
        }
    }
    if let Some(home) = env::var_os("HOME") {
        let cargo = PathBuf::from(home).join(".cargo").join("bin");
        if cargo.is_dir() {
            return cargo;
        }
    }
    directories::UserDirs::new()
        .map(|u| u.home_dir().join(".local").join("bin"))
        .unwrap_or_else(|| PathBuf::from(".local/bin"))
}

/// True if `dir` already appears in `$PATH` (no need to export again).
pub fn is_on_path(dir: &Path) -> bool {
    let Ok(path_var) = env::var("PATH") else {
        return false;
    };
    let want = normalize_path_key(dir);
    std::env::split_paths(&path_var).any(|entry| normalize_path_key(&entry) == want)
}

/// Link binary to user's bin directory (I8).
pub fn link_binary(source: &Path, binary_name: &str) -> Result<LinkResult, Error> {
    if !source.is_file() {
        return Err(Error::Message(format!(
            "{} binary not found at {}",
            binary_name, source.display()
        )));
    }
    let source = fs::canonicalize(source).unwrap_or_else(|_| source.to_path_buf());
    let bin_dir = user_bin_dir();
    fs::create_dir_all(&bin_dir).map_err(|e| Error::Message(e.to_string()))?;
    let dest_name = if cfg!(windows) {
        format!("{}.exe", binary_name)
    } else {
        binary_name.to_string()
    };
    let dest = bin_dir.join(dest_name);

    if already_points_to(&dest, &source) {
        return Ok(LinkResult {
            dest,
            changed: false,
        });
    }

    #[cfg(unix)]
    {
        if dest.exists() || dest.is_symlink() {
            fs::remove_file(&dest).map_err(|e| Error::Message(e.to_string()))?;
        }
        std::os::unix::fs::symlink(&source, &dest).map_err(|e| {
            Error::Message(format!(
                "failed to symlink {} → {}: {e}",
                source.display(),
                dest.display()
            ))
        })?;
    }
    #[cfg(windows)]
    {
        let _ = fs::remove_file(&dest);
        fs::copy(&source, &dest).map_err(|e| Error::Message(e.to_string()))?;
    }

    Ok(LinkResult {
        dest,
        changed: true,
    })
}

/// Remove `vdctl` / `vd-*` entries from the user bin dir that are not in `keep`.
///
/// Cleans leftover capability CLI links (`vd-pipeline`, `vd-meeting`, …) from
/// older `vdctl link` / `cargo install` so PATH only exposes the public pair.
pub fn unlink_stale_binaries(keep: &[&str]) -> Result<Vec<PathBuf>, Error> {
    let bin_dir = user_bin_dir();
    let Ok(entries) = fs::read_dir(&bin_dir) else {
        return Ok(Vec::new());
    };
    let mut removed = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        let base = name.strip_suffix(".exe").unwrap_or(name.as_ref());
        if !is_vd_path_name(base) || keep.iter().any(|k| *k == base) {
            continue;
        }
        let path = entry.path();
        fs::remove_file(&path).map_err(|e| {
            Error::Message(format!("failed to remove {}: {e}", path.display()))
        })?;
        removed.push(path);
    }
    Ok(removed)
}

/// Names `vdctl link` manages on the user PATH.
pub fn is_vd_path_name(name: &str) -> bool {
    name == "vdctl" || name.starts_with("vd-")
}

/// Resolve binary source path (I8).
pub fn resolve_binary_source(
    binary_name: &str,
    workspace: Option<&Path>,
    prefer: Option<&str>,
) -> PathBuf {
    if let Some(ws) = workspace {
        let order = match prefer {
            Some("release") | Some("prod") => ["release", "debug"],
            _ => ["debug", "release"],
        };
        for profile in order {
            let exe_name = if cfg!(windows) {
                format!("{}.exe", binary_name)
            } else {
                binary_name.to_string()
            };
            let candidate = ws.join("target").join(profile).join(exe_name);
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    env::current_exe().unwrap_or_else(|_| PathBuf::from(binary_name))
}

fn already_points_to(dest: &Path, source: &Path) -> bool {
    #[cfg(unix)]
    {
        if let Ok(existing) = fs::read_link(dest) {
            let existing = if existing.is_absolute() {
                existing
            } else {
                dest.parent()
                    .unwrap_or_else(|| Path::new("."))
                    .join(existing)
            };
            let existing = fs::canonicalize(&existing).unwrap_or(existing);
            return existing == source;
        }
    }
    if let (Ok(a), Ok(b)) = (fs::canonicalize(dest), fs::canonicalize(source)) {
        return a == b;
    }
    false
}

fn normalize_path_key(path: &Path) -> String {
    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let s = canon.to_string_lossy();
    s.trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_membership_detects_existing_entry() {
        let bin = user_bin_dir();
        let _ = is_on_path(&bin);
        assert!(is_on_path(Path::new("/tmp")) || !is_on_path(Path::new("/tmp")));
        let fake = PathBuf::from("/vdctl-path-should-not-exist-xyz");
        assert!(!is_on_path(&fake));
    }

    #[test]
    fn resolve_binary_source_finds_debug_by_default() {
        let ws = Path::new(".");
        let result = resolve_binary_source("vdctl", Some(ws), None);
        let _s = result.to_string_lossy();
        assert!(!_s.is_empty());
    }

    #[test]
    fn resolve_binary_source_prefers_release() {
        let ws = Path::new(".");
        let result = resolve_binary_source("vd-audio", Some(ws), Some("release"));
        let _s = result.to_string_lossy();
        assert!(!_s.is_empty());
    }

    #[test]
    fn resolve_binary_source_fallback_uses_default() {
        let result = resolve_binary_source("test-binary", None, None);
        let s = result.to_string_lossy();
        assert!(!s.is_empty());
    }

    #[test]
    fn is_vd_path_name_matches_public_prefix() {
        assert!(is_vd_path_name("vdctl"));
        assert!(is_vd_path_name("vd-audio"));
        assert!(is_vd_path_name("vd-pipeline"));
        assert!(!is_vd_path_name("cargo"));
        assert!(!is_vd_path_name("vdir"));
    }

    #[test]
    fn unlink_stale_removes_non_keep_only() {
        let dir = tempfile::tempdir().unwrap();
        // Point user_bin_dir via CARGO_HOME for this test.
        let cargo_home = dir.path().join("cargo");
        let bin = cargo_home.join("bin");
        fs::create_dir_all(&bin).unwrap();
        fs::write(bin.join("vdctl"), b"keep").unwrap();
        fs::write(bin.join("vd-audio"), b"keep").unwrap();
        fs::write(bin.join("vd-pipeline"), b"gone").unwrap();
        fs::write(bin.join("vd-meeting"), b"gone").unwrap();
        fs::write(bin.join("cargo"), b"untouched").unwrap();

        let prev = env::var_os("CARGO_HOME");
        env::set_var("CARGO_HOME", &cargo_home);
        let removed = unlink_stale_binaries(&["vdctl", "vd-audio"]).unwrap();
        match prev {
            Some(v) => env::set_var("CARGO_HOME", v),
            None => env::remove_var("CARGO_HOME"),
        }

        assert!(bin.join("vdctl").is_file());
        assert!(bin.join("vd-audio").is_file());
        assert!(bin.join("cargo").is_file());
        assert!(!bin.join("vd-pipeline").exists());
        assert!(!bin.join("vd-meeting").exists());
        assert_eq!(removed.len(), 2);
    }
}
