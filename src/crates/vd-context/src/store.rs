//! Context storage: `add` / `remove` / `list` / `show` (ADR 0021).
//!
//! Pure library, no daemon, no CLI parsing — `vdctl context` is a thin shell
//! over this. Callers supply `voxdecoder_dir` explicitly (the `.voxdecoder`
//! directory itself) rather than this crate resolving it via cwd/env, so
//! tests don't need process-global state and callers stay in control of
//! which project root they mean.

use std::fs;
use std::path::{Path, PathBuf};

use vd_assets::{is_terms_file, DictionaryError};

use crate::manifest::{Manifest, ManifestError};
use crate::slug::slugify;

const CONTEXTS_SUBDIR: &str = "contexts";
const DICTIONARIES_SUBDIR: &str = "dictionaries";
const MATERIALS_SUBDIR: &str = "materials";
const RAW_SUBDIR: &str = "raw";
const TERMS_NAME: &str = "terms.yml";

#[derive(Debug, thiserror::Error)]
pub enum ContextError {
    #[error("context name is empty after normalization")]
    EmptyName,
    #[error("context not found: {0}")]
    NotFound(String),
    #[error("source file missing / unreadable: {0}")]
    MissingFile(PathBuf),
    #[error("{0}: {1}")]
    Io(String, std::io::Error),
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error(transparent)]
    Dictionary(#[from] DictionaryError),
    #[error(transparent)]
    Convert(#[from] vd_assets::convert::ConvertError),
}

#[derive(Debug, Clone)]
pub struct ContextSummary {
    pub slug: String,
    pub manifest: Manifest,
    pub file_count: usize,
    pub size_bytes: u64,
}

#[derive(Debug, Clone)]
pub struct ContextDetail {
    pub summary: ContextSummary,
    pub raw_files: Vec<PathBuf>,
    pub has_terms: bool,
    pub dictionary_files: Vec<PathBuf>,
    pub material_files: Vec<PathBuf>,
}

pub fn contexts_root(voxdecoder_dir: &Path) -> PathBuf {
    voxdecoder_dir.join(CONTEXTS_SUBDIR)
}

fn context_dir(voxdecoder_dir: &Path, slug: &str) -> PathBuf {
    contexts_root(voxdecoder_dir).join(slug)
}

fn io(path: &Path, e: std::io::Error) -> ContextError {
    ContextError::Io(path.display().to_string(), e)
}

/// Ingest `files` into the (created-if-missing) Context named `name`.
///
/// Existing files of the same on-disk name are overwritten; term glossaries
/// merge (last-wins, matching `vd-fix-terms`'s own `--terms` semantics)
/// rather than being replaced wholesale.
pub fn add(
    voxdecoder_dir: &Path,
    name: &str,
    files: &[PathBuf],
) -> Result<ContextSummary, ContextError> {
    let slug = slugify(name);
    if slug.is_empty() {
        return Err(ContextError::EmptyName);
    }
    let dir = context_dir(voxdecoder_dir, &slug);
    let dict_dir = dir.join(DICTIONARIES_SUBDIR);
    let materials_dir = dir.join(MATERIALS_SUBDIR);
    let raw_dir = dir.join(RAW_SUBDIR);
    for d in [&dir, &dict_dir, &materials_dir, &raw_dir] {
        fs::create_dir_all(d).map_err(|e| io(d, e))?;
    }

    let mut manifest = if dir.join(crate::manifest::MANIFEST_NAME).exists() {
        Manifest::read(&dir)?
    } else {
        Manifest::new(name)
    };
    manifest.touch();

    for file in files {
        if !file.is_file() {
            return Err(ContextError::MissingFile(file.clone()));
        }
        let file_name = file
            .file_name()
            .map(std::ffi::OsStr::to_os_string)
            .ok_or_else(|| ContextError::MissingFile(file.clone()))?;

        let raw_dest = raw_dir.join(&file_name);
        fs::copy(file, &raw_dest).map_err(|e| io(file, e))?;

        let ext = file
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase);

        match ext.as_deref() {
            Some("aff" | "dic") => {
                let dest = dict_dir.join(&file_name);
                fs::copy(file, &dest).map_err(|e| io(file, e))?;
            }
            _ if is_terms_file(file) => {
                merge_terms(&dir, file)?;
            }
            _ => {
                vd_assets::convert::run(&vd_assets::convert::ConvertRequest {
                    inputs: vec![file.clone()],
                    output_dir: materials_dir.clone(),
                    ocr: vd_assets::OcrMode::default(),
                    force: true,
                })?;
            }
        }
    }

    manifest.write(&dir)?;
    summary(voxdecoder_dir, &slug)
}

fn merge_terms(context_dir: &Path, new_file: &Path) -> Result<(), ContextError> {
    let existing = context_dir.join(TERMS_NAME);
    let mut sources = Vec::new();
    if existing.is_file() {
        sources.push(existing);
    }
    sources.push(new_file.to_path_buf());

    let dict = vd_assets::load_dictionary(&sources, &vd_assets::DictionaryOptions::default())?;
    vd_assets::write_terms(context_dir, &dict)?;
    Ok(())
}

pub fn remove(voxdecoder_dir: &Path, name: &str) -> Result<(), ContextError> {
    let slug = slugify(name);
    if slug.is_empty() {
        return Err(ContextError::EmptyName);
    }
    let dir = context_dir(voxdecoder_dir, &slug);
    if !dir.is_dir() {
        return Err(ContextError::NotFound(slug));
    }
    fs::remove_dir_all(&dir).map_err(|e| io(&dir, e))
}

pub fn list(voxdecoder_dir: &Path) -> Result<Vec<ContextSummary>, ContextError> {
    let root = contexts_root(voxdecoder_dir);
    if !root.is_dir() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(&root)
        .map_err(|e| io(&root, e))?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    entries.sort();
    for dir in entries {
        let Some(slug) = dir.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        out.push(summary(voxdecoder_dir, slug)?);
    }
    Ok(out)
}

pub fn show(voxdecoder_dir: &Path, name: &str) -> Result<ContextDetail, ContextError> {
    let slug = slugify(name);
    let dir = context_dir(voxdecoder_dir, &slug);
    if !dir.is_dir() {
        return Err(ContextError::NotFound(slug));
    }
    let raw_files = list_dir_files(&dir.join(RAW_SUBDIR));
    let dictionary_files = list_dir_files(&dir.join(DICTIONARIES_SUBDIR));
    let material_files = list_dir_files(&dir.join(MATERIALS_SUBDIR));
    let has_terms = dir.join(TERMS_NAME).is_file();
    Ok(ContextDetail {
        summary: summary(voxdecoder_dir, &slug)?,
        raw_files,
        has_terms,
        dictionary_files,
        material_files,
    })
}

fn summary(voxdecoder_dir: &Path, slug: &str) -> Result<ContextSummary, ContextError> {
    let dir = context_dir(voxdecoder_dir, slug);
    if !dir.is_dir() {
        return Err(ContextError::NotFound(slug.to_string()));
    }
    let manifest = Manifest::read(&dir)?;
    let (file_count, size_bytes) = dir_stats(&dir);
    Ok(ContextSummary {
        slug: slug.to_string(),
        manifest,
        file_count,
        size_bytes,
    })
}

fn list_dir_files(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .collect();
    out.sort();
    out
}

fn dir_stats(dir: &Path) -> (usize, u64) {
    let mut count = 0usize;
    let mut size = 0u64;
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = fs::read_dir(&d) else {
            continue;
        };
        for entry in entries.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if let Ok(meta) = entry.metadata() {
                count += 1;
                size += meta.len();
            }
        }
    }
    (count, size)
}
