//! Resolve named Contexts into the single downstream `docs` path.
//!
//! Optional ad hoc `docs` are included (ADR 0021). Shared by `vd-audio`'s CLI
//! (client-side, keyed on the process cwd) and `vd-srv`'s `plan.audio` /
//! `plan.meeting` handlers (server-side, keyed on the request's
//! `working_dir` — the daemon has no meaningful cwd of its own for the
//! caller's project).
//!
//! Known limitation (disclosed, not silently dropped): a Context's
//! `dictionaries/` subdir (Hunspell `.aff`/`.dic` pairs) isn't propagated
//! here — [`vd_assets::load_dictionary`] only reads `terms.yml` + `md/` from
//! an assets-shaped directory by design (so the bundle format can grow
//! without every reader having to understand every subfolder). Per-Context
//! Hunspell dictionaries have no consumer yet; only the global
//! `.voxdecoder/dictionaries/*.{aff,dic}` autodiscovery (`vd-fix-asr`'s
//! `ru_dictionary` module) does today.

use std::path::{Path, PathBuf};

use crate::slug::slugify;
use crate::store::contexts_root;

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("context '{0}' not found (looked for {1}) — run `vdctl context list`")]
    NotFound(String, PathBuf),
    #[error("{0}")]
    Merge(String),
}

/// Resolve `names` into the single downstream `docs` path.
///
/// Optional `extra_docs` are included. `voxdecoder_dir` is the `.voxdecoder`
/// directory itself — callers resolve project root first (cwd for a local
/// CLI, `working_dir` for a server-side request).
///
/// Returns `Ok(None)` only when `names` is empty and `extra_docs` is `None`
/// — callers should fall back to their own ad hoc `docs` autodiscovery in
/// that case, not call this function at all.
pub fn resolve_docs(
    voxdecoder_dir: &Path,
    names: &[String],
    extra_docs: Option<&Path>,
) -> Result<Option<PathBuf>, ResolveError> {
    if names.is_empty() {
        return Ok(extra_docs.map(Path::to_path_buf));
    }

    let mut sources = Vec::new();
    for name in names {
        let slug = slugify(name);
        let dir = contexts_root(voxdecoder_dir).join(&slug);
        if !dir.is_dir() {
            return Err(ResolveError::NotFound(name.clone(), dir));
        }
        sources.push(dir);
    }
    if let Some(docs) = extra_docs {
        sources.push(docs.to_path_buf());
    }

    if sources.len() == 1 {
        return Ok(Some(sources.remove(0)));
    }

    let staging = std::env::temp_dir().join(format!(
        "vd-context-merge-{:x}-{:x}",
        std::process::id(),
        unique_nanos()
    ));
    merge_into(&sources, &staging).map_err(ResolveError::Merge)?;
    Ok(Some(staging))
}

fn unique_nanos() -> u128 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0)
}

/// Merge every source's `terms.yml` (+ any plain text/glossary files) into
/// one staging directory's `terms.yml`, last-source-wins — same semantics
/// `vd-fix-terms` already applies to repeated `--terms`.
fn merge_into(sources: &[PathBuf], staging_dir: &Path) -> Result<(), String> {
    std::fs::create_dir_all(staging_dir).map_err(|e| e.to_string())?;
    let dict = vd_assets::load_dictionary(sources, &vd_assets::DictionaryOptions::default())
        .map_err(|e| e.to_string())?;
    vd_assets::write_terms(staging_dir, &dict).map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    fn make_context(voxdecoder: &Path, name: &str, canonical: &str, variant: &str) {
        let dir = voxdecoder.join("contexts").join(name);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("terms.yml"),
            format!(
                "version: 1\nentries:\n  - canonical: {canonical}\n    variants: [{variant}]\n"
            ),
        )
        .unwrap();
    }

    #[test]
    fn no_names_no_docs_defers_to_caller() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        assert_eq!(resolve_docs(&vd, &[], None).unwrap(), None);
    }

    #[test]
    fn no_names_with_docs_passes_through_unchanged() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        let docs = dir.path().join("docs");
        assert_eq!(resolve_docs(&vd, &[], Some(&docs)).unwrap(), Some(docs));
    }

    #[test]
    fn single_name_passes_context_dir_directly() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        make_context(&vd, "it", "GitHub", "гитхаб");
        let got = resolve_docs(&vd, &["it".to_string()], None).unwrap();
        assert_eq!(got, Some(vd.join("contexts").join("it")));
    }

    #[test]
    fn unknown_name_errors_clearly() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        let err = resolve_docs(&vd, &["nope".to_string()], None).unwrap_err();
        assert!(matches!(err, ResolveError::NotFound(name, _) if name == "nope"));
    }

    #[test]
    fn multiple_names_merge_terms() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        make_context(&vd, "it", "GitHub", "гитхаб");
        make_context(&vd, "devops", "Docker", "докер");
        let got = resolve_docs(&vd, &["it".to_string(), "devops".to_string()], None)
            .unwrap()
            .unwrap();
        let text = fs::read_to_string(got.join("terms.yml")).unwrap();
        assert!(
            text.contains("GitHub") && text.contains("Docker"),
            "got: {text}"
        );
    }
}
