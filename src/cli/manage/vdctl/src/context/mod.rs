//! `vdctl context add|remove|list|show` — thin CLI shell over `vd-context`
//! (ADR 0021). All storage/manifest/ingestion logic lives in that crate;
//! this module only does argument-to-call plumbing and human/JSON rendering.

use std::path::{Path, PathBuf};

use serde_json::json;

use crate::error::Error;

fn voxdecoder_dir() -> Result<PathBuf, Error> {
    let cwd = std::env::current_dir()
        .map_err(|e| Error::Message(format!("cannot read current directory: {e}")))?;
    Ok(cwd.join(vd_artifact::paths::DEFAULT_PROJECT_DIR_NAME))
}

fn map_err(e: vd_context::ContextError) -> Error {
    match e {
        vd_context::ContextError::NotFound(_) => Error::Usage(e.to_string()),
        vd_context::ContextError::EmptyName => Error::Usage(e.to_string()),
        vd_context::ContextError::MissingFile(_) => Error::Usage(e.to_string()),
        other => Error::Message(other.to_string()),
    }
}

fn summary_json(s: &vd_context::ContextSummary) -> serde_json::Value {
    json!({
        "slug": s.slug,
        "name": s.manifest.name,
        "description": s.manifest.description,
        "tags": s.manifest.tags,
        "created": s.manifest.created,
        "updated": s.manifest.updated,
        "file_count": s.file_count,
        "size_bytes": s.size_bytes,
    })
}

pub fn add(name: &str, files: &[PathBuf], json_out: bool) -> Result<(), Error> {
    if files.is_empty() {
        return Err(Error::Usage("context add requires at least one file".into()));
    }
    for f in files {
        if !Path::new(f).is_file() {
            return Err(Error::Usage(format!("file not found: {}", f.display())));
        }
    }
    let dir = voxdecoder_dir()?;
    let summary = vd_context::add(&dir, name, files).map_err(map_err)?;
    crate::output::emit_value(json_out, summary_json(&summary), |_| {
        println!(
            "Added {} file(s) to context '{}' ({} total, {} bytes).",
            files.len(),
            summary.slug,
            summary.file_count,
            summary.size_bytes
        );
    })
}

pub fn remove(name: &str, yes: bool, json_out: bool) -> Result<(), Error> {
    let dir = voxdecoder_dir()?;
    // Confirm before deleting — this removes every file inside the Context
    // (dictionaries, materials, terms.yml, raw sources), not just a registry
    // entry. `--yes` (non-interactive / scripted use) and `--json` (no
    // interactive prompt makes sense in a machine-readable pipeline) both
    // skip the prompt, matching `vd-audio jobs prune`'s established pattern.
    if !yes && !json_out {
        let detail = vd_context::show(&dir, name).map_err(map_err)?;
        println!(
            "Context '{}': {} file(s), {} bytes.",
            detail.summary.slug, detail.summary.file_count, detail.summary.size_bytes
        );
        let stdin = std::io::stdin();
        let mut stdin_lock = stdin.lock();
        let mut stdout = std::io::stdout();
        let options = ["Cancel (keep it)", "Delete this context"];
        let prompt = format!(
            "Delete context '{name}' and everything in it — this cannot be undone."
        );
        match vd_cli::choose(&prompt, &options, Some(0), &mut stdin_lock, &mut stdout) {
            Ok(1) => {}
            Ok(_) => {
                println!("aborted");
                return Ok(());
            }
            Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => {
                println!("aborted");
                return Ok(());
            }
            Err(vd_cli::ChooseError::Invalid(s)) => {
                return Err(Error::Usage(format!("invalid choice: {s}")));
            }
        }
    }

    vd_context::remove(&dir, name).map_err(map_err)?;
    crate::output::emit_value(json_out, json!({"removed": name}), |_| {
        println!("Removed context '{name}'.");
    })
}

pub fn list(json_out: bool) -> Result<(), Error> {
    let dir = voxdecoder_dir()?;
    let contexts = vd_context::list(&dir).map_err(map_err)?;
    let value = json!({
        "contexts": contexts.iter().map(summary_json).collect::<Vec<_>>(),
    });
    crate::output::emit_value(json_out, value, |_| {
        if contexts.is_empty() {
            println!("No contexts yet. Add one with: vdctl context add <name> <file>...");
            return;
        }
        for c in &contexts {
            let tags = if c.manifest.tags.is_empty() {
                String::new()
            } else {
                format!(" [{}]", c.manifest.tags.join(", "))
            };
            println!(
                "{}{}  {} file(s), {} bytes",
                c.slug, tags, c.file_count, c.size_bytes
            );
        }
    })
}

pub fn show(name: &str, json_out: bool) -> Result<(), Error> {
    let dir = voxdecoder_dir()?;
    let detail = vd_context::show(&dir, name).map_err(map_err)?;
    let value = json!({
        "summary": summary_json(&detail.summary),
        "has_terms": detail.has_terms,
        "raw_files": detail.raw_files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "dictionary_files": detail.dictionary_files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
        "material_files": detail.material_files.iter().map(|p| p.display().to_string()).collect::<Vec<_>>(),
    });
    crate::output::emit_value(json_out, value, |_| {
        println!("{} ({})", detail.summary.manifest.name, detail.summary.slug);
        if !detail.summary.manifest.description.is_empty() {
            println!("  {}", detail.summary.manifest.description);
        }
        println!("  terms.yml: {}", if detail.has_terms { "yes" } else { "no" });
        println!("  dictionaries: {}", detail.dictionary_files.len());
        println!("  materials: {}", detail.material_files.len());
        println!("  raw sources: {}", detail.raw_files.len());
    })
}
