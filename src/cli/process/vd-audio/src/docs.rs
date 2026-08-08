//! Confirm large docs folders before feeding them to prepare-context / vd-assets.

use std::fs;
use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Warn when a docs folder has more than this many asset files.
pub const DOCS_WARN_THRESHOLD: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DocsScan {
    pub total: usize,
    /// Files that are not Markdown (Office/PDF/txt/…) — need convert or non-md ingest.
    pub non_md: usize,
}

/// Count text / Office / PDF sources under `root` (file → 0 or 1; dir → recursive).
pub fn scan_docs_sources(root: &Path) -> DocsScan {
    let mut total = 0usize;
    let mut non_md = 0usize;
    scan_one(root, &mut total, &mut non_md);
    DocsScan { total, non_md }
}

fn scan_one(path: &Path, total: &mut usize, non_md: &mut usize) {
    if path.is_file() {
        if is_asset_source(path) {
            *total += 1;
            if !is_markdown(path) {
                *non_md += 1;
            }
        }
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') {
                continue;
            }
            scan_one(&p, total, non_md);
        } else if p.is_file() {
            scan_one(&p, total, non_md);
        }
    }
}

fn is_markdown(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some("md" | "markdown")
    )
}

fn is_asset_source(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(|e| e.to_ascii_lowercase())
            .as_deref(),
        Some(
            "md" | "markdown"
                | "txt"
                | "rst"
                | "pdf"
                | "docx"
                | "doc"
                | "xlsx"
                | "xls"
                | "xlsm"
                | "pptx"
                | "ppt"
                | "odt"
                | "ods"
                | "csv"
                | "tsv"
                | "html"
                | "htm"
                | "yaml"
                | "yml"
                | "json"
                | "toml"
        )
    )
}

/// Default subfolder scanned for materials when `--docs` isn't given — never the working
/// directory itself. Job outputs (`meeting.json`, `*.diarization.json`, `*.clean.md`, prior
/// `.fixed.txt` siblings, …) land directly in the working dir / next to the source media;
/// scanning that same directory for "glossary material" risked silently feeding a prior run's
/// own output back in as context. A dedicated subfolder sidesteps the problem structurally —
/// no filename-pattern exclusion list to invent or keep in sync with every future output shape.
pub const DEFAULT_MATERIALS_SUBDIR: &str = "materials";

/// Resolve which docs path (if any) to send with the Runtime request.
///
/// - Explicit `--docs` file or folder → always use, scanned as given (no subfolder).
/// - No `--docs`: only `<working_dir>/materials/` is considered — never the working
///   directory itself (see [`DEFAULT_MATERIALS_SUBDIR`]). Missing/absent → no docs.
/// - Folder with ≤ [`DOCS_WARN_THRESHOLD`] sources → use.
/// - Folder with more → ask (default **No**). Quiet / non-TTY: No unless `--docs` was explicit.
pub fn resolve_docs_path<R: BufRead, W: Write>(
    cli_docs: Option<&PathBuf>,
    working_dir: Option<&Path>,
    quiet: bool,
    input: &mut R,
    output: &mut W,
) -> Result<Option<PathBuf>, String> {
    let explicit = cli_docs.is_some();
    let candidate = match cli_docs {
        Some(p) => p.clone(),
        None => {
            let root = working_dir
                .map(Path::to_path_buf)
                .or_else(|| std::env::current_dir().ok())
                .unwrap_or_else(|| PathBuf::from("."));
            root.join(DEFAULT_MATERIALS_SUBDIR)
        }
    };

    if candidate.is_file() {
        return Ok(if is_asset_source(&candidate) {
            Some(candidate)
        } else {
            None
        });
    }

    if !candidate.is_dir() {
        return Ok(None);
    }

    let scan = scan_docs_sources(&candidate);
    if scan.total == 0 {
        return Ok(None);
    }
    if scan.total <= DOCS_WARN_THRESHOLD {
        return Ok(Some(candidate));
    }

    // Large folder.
    if quiet || !vd_cli::is_interactive_tty() {
        return Ok(if explicit { Some(candidate) } else { None });
    }

    writeln!(
        output,
        "Found {} context file(s) in {} ({} not Markdown — will need conversion).",
        scan.total,
        candidate.display(),
        scan.non_md
    )
    .ok();
    writeln!(
        output,
        "All of them will be used as context to improve transcript text (glossary / ASR terms)."
    )
    .ok();

    let options = ["No", "Yes"];
    let use_docs = match vd_cli::choose(
        "Use these files as context?",
        &options,
        Some(0), // default No
        input,
        output,
    ) {
        Ok(1) => true,
        Ok(_) => false,
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => false,
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };

    Ok(if use_docs { Some(candidate) } else { None })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::TempDir;

    #[test]
    fn scan_counts_md_and_pdf() {
        let dir = TempDir::new().unwrap();
        fs::write(dir.path().join("a.md"), "x").unwrap();
        fs::write(dir.path().join("b.pdf"), b"%PDF").unwrap();
        fs::write(dir.path().join("c.wav"), b"RIFF").unwrap();
        let s = scan_docs_sources(dir.path());
        assert_eq!(s.total, 2);
        assert_eq!(s.non_md, 1);
    }

    #[test]
    fn large_folder_default_no_on_blank() {
        let dir = TempDir::new().unwrap();
        let materials = dir.path().join(DEFAULT_MATERIALS_SUBDIR);
        fs::create_dir_all(&materials).unwrap();
        for i in 0..12 {
            fs::write(materials.join(format!("f{i}.md")), "x").unwrap();
        }
        let mut input = Cursor::new("\n");
        let mut output = Vec::new();
        // Non-TTY path: without explicit docs → None
        let got = resolve_docs_path(None, Some(dir.path()), false, &mut input, &mut output).unwrap();
        assert_eq!(got, None);
    }

    #[test]
    fn small_folder_used_silently() {
        let dir = TempDir::new().unwrap();
        let materials = dir.path().join(DEFAULT_MATERIALS_SUBDIR);
        fs::create_dir_all(&materials).unwrap();
        fs::write(materials.join("a.md"), "x").unwrap();
        let mut input = Cursor::new("");
        let mut output = Vec::new();
        let got = resolve_docs_path(None, Some(dir.path()), false, &mut input, &mut output).unwrap();
        assert_eq!(got.as_deref(), Some(materials.as_path()));
    }

    #[test]
    fn no_materials_subdir_means_no_docs() {
        let dir = TempDir::new().unwrap();
        // Files sitting directly in working_dir (e.g. prior job output: meeting.json,
        // meeting.md) must never be auto-picked-up as materials.
        fs::write(dir.path().join("meeting.json"), "{}").unwrap();
        fs::write(dir.path().join("meeting.md"), "# transcript").unwrap();
        let mut input = Cursor::new("");
        let mut output = Vec::new();
        let got = resolve_docs_path(None, Some(dir.path()), false, &mut input, &mut output).unwrap();
        assert_eq!(got, None);
    }

    #[test]
    fn explicit_docs_quiet_keeps_large_folder() {
        let dir = TempDir::new().unwrap();
        for i in 0..12 {
            fs::write(dir.path().join(format!("f{i}.pdf")), b"%PDF").unwrap();
        }
        let docs = dir.path().to_path_buf();
        let mut input = Cursor::new("");
        let mut output = Vec::new();
        let got =
            resolve_docs_path(Some(&docs), Some(dir.path()), true, &mut input, &mut output).unwrap();
        assert_eq!(got.as_deref(), Some(dir.path()));
    }
}
