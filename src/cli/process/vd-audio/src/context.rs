//! `--context <name>` (repeatable) resolution — ADR 0021.
//!
//! Thin wrapper over `vd_context::resolve_docs`, keyed on the CLI process's
//! own cwd/working_dir (the server-side `plan.audio`/`plan.meeting` handlers
//! in `vd-srv` call the same shared function keyed on the request's
//! `working_dir` instead — see that crate for the MCP-facing path).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Interactive "which Context?" step (ADR 0021), called only when the user
/// didn't already pass `--context` explicitly.
///
/// Two cases skip the prompt entirely — not just default to a quiet answer,
/// the step **never appears**:
/// - No Contexts exist yet (`vdctl context add` never run) — nothing to choose.
/// - Non-interactive (`--quiet`, no TTY, piped input) — same as every other
///   wizard step in this binary (see `resolve_docs_path`).
///
/// Otherwise: Skip / Use default (both resolve to no named Context —
/// autodiscovery still runs, see `vd_context::resolve` module docs) / Choose
/// one from a numbered list.
pub fn prompt_context_choice<R: BufRead, W: Write>(
    working_dir: Option<&Path>,
    quiet: bool,
    input: &mut R,
    output: &mut W,
) -> Result<Vec<String>, String> {
    let root = working_dir
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let voxdecoder_dir = root.join(vd_artifact::paths::DEFAULT_PROJECT_DIR_NAME);

    let contexts = vd_context::list(&voxdecoder_dir).map_err(|e| e.to_string())?;
    if contexts.is_empty() {
        return Ok(Vec::new());
    }
    if quiet || !vd_cli::is_interactive_tty() {
        return Ok(Vec::new());
    }

    let top_options = ["Skip", "Use default", "Choose..."];
    let top_choice = match vd_cli::choose("Use a context?", &top_options, Some(0), input, output) {
        Ok(n) => n,
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => return Ok(Vec::new()),
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };
    if top_choice != 2 {
        // Skip (0) or Use default (1) — both mean "no named Context."
        return Ok(Vec::new());
    }

    let names: Vec<&str> = contexts.iter().map(|c| c.slug.as_str()).collect();
    let picked = match vd_cli::choose("Which context?", &names, None, input, output) {
        Ok(n) => n,
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => return Ok(Vec::new()),
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };
    Ok(vec![contexts[picked].slug.clone()])
}

/// Resolve `--context` names into the Runtime `docs` path.
///
/// Optional `--docs` is layered on top. Returns `Ok(None)` only when
/// `names` is empty and `cli_docs` is `None`. Callers should then fall back
/// to autodiscovery via `resolve_docs_path`, not call this function.
pub fn resolve_context_docs(
    names: &[String],
    cli_docs: Option<&PathBuf>,
    working_dir: Option<&Path>,
) -> Result<Option<PathBuf>, String> {
    let root = working_dir
        .map(Path::to_path_buf)
        .or_else(|| std::env::current_dir().ok())
        .unwrap_or_else(|| PathBuf::from("."));
    let voxdecoder_dir = root.join(vd_artifact::paths::DEFAULT_PROJECT_DIR_NAME);

    vd_context::resolve_docs(&voxdecoder_dir, names, cli_docs.map(PathBuf::as_path))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Cursor;
    use tempfile::TempDir;

    #[test]
    fn no_contexts_skips_prompt_entirely() {
        let dir = TempDir::new().unwrap();
        let mut input = Cursor::new("");
        let mut output = Vec::new();
        let got = prompt_context_choice(Some(dir.path()), false, &mut input, &mut output).unwrap();
        assert!(got.is_empty());
        assert!(
            output.is_empty(),
            "step must not print anything when there's nothing to choose"
        );
    }

    #[test]
    fn quiet_mode_skips_prompt() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        make_context(&vd, "it", "GitHub", "гитхаб");
        let mut input = Cursor::new("");
        let mut output = Vec::new();
        let got = prompt_context_choice(Some(dir.path()), true, &mut input, &mut output).unwrap();
        assert!(got.is_empty());
    }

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
        vd_context::Manifest::new(name).write(&dir).unwrap();
    }

    #[test]
    fn no_context_no_docs_defers_to_caller() {
        let dir = TempDir::new().unwrap();
        let got = resolve_context_docs(&[], None, Some(dir.path())).unwrap();
        assert_eq!(got, None);
    }

    #[test]
    fn single_context_no_docs_passes_context_dir_directly() {
        let dir = TempDir::new().unwrap();
        let vd = dir.path().join(".voxdecoder");
        make_context(&vd, "it", "GitHub", "гитхаб");

        let got = resolve_context_docs(&["it".to_string()], None, Some(dir.path())).unwrap();
        assert_eq!(got, Some(vd.join("contexts").join("it")));
    }

    #[test]
    fn unknown_context_errors_clearly() {
        let dir = TempDir::new().unwrap();
        let err = resolve_context_docs(&["nope".to_string()], None, Some(dir.path())).unwrap_err();
        assert!(
            err.contains("nope"),
            "error should name the missing context: {err}"
        );
    }
}
