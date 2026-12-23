//! Prompt-file discovery and planning (ADR 0022): `prompts/` folder next to
//! the audio, filename grammar `<n|name>.<type>[.<label>].md`.
//!
//! - Leading segment is all-digits (leading zeros OK, `01` == `1`) → chained
//!   step, numeric order (Decision 1/8: duplicate numbers are a hard error).
//! - Otherwise → independent parallel step, output suffixed by provider name
//!   (Decision 9).
//! - Optional third segment names a credential label (Decision 7); default
//!   `"default"`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PromptError {
    #[error("{0}: prompt filename must be <name>.<provider>.md or <name>.<provider>.<label>.md")]
    BadFilename(String),
    #[error("duplicate step number {0}: {1} and {2} (rename one file)")]
    DuplicateStepNumber(u64, String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PromptFile {
    pub path: PathBuf,
    /// `Some(n)` → chained step at position `n`; `None` → independent parallel step.
    pub order: Option<u64>,
    pub name: String,
    pub provider_type: String,
    pub credential_label: String,
}

/// Parse a prompt filename (without directory, with `.md` extension) into its
/// grammar components. Returns `None` for non-`.md` files (caller skips
/// those, e.g. `.DS_Store`); returns `Err` for a `.md` file whose stem
/// doesn't match the grammar (too few/many dot-segments).
fn parse_prompt_filename(filename: &str) -> Option<Result<PromptFile, PromptError>> {
    let stem = filename.strip_suffix(".md")?;
    let segments: Vec<&str> = stem.split('.').collect();
    if segments.len() < 2 || segments.len() > 3 || segments.iter().any(|s| s.is_empty()) {
        return Some(Err(PromptError::BadFilename(filename.to_string())));
    }
    let name = segments[0].to_string();
    let provider_type = segments[1].to_string();
    let credential_label = segments
        .get(2)
        .map(std::string::ToString::to_string)
        .unwrap_or_else(|| "default".into());
    let order = if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
        name.parse::<u64>().ok()
    } else {
        None
    };
    Some(Ok(PromptFile {
        path: PathBuf::from(filename),
        order,
        name,
        provider_type,
        credential_label,
    }))
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PromptPlan {
    /// Numbered files, ascending numeric order — each step's input is the
    /// previous step's output (Decision 10). Empty if no numbered files.
    pub chain: Vec<PromptFile>,
    /// Unnumbered files — each runs independently against the raw transcript
    /// (Decision 9). Order among these is insertion/directory order, not
    /// meaningful (they don't depend on each other).
    pub parallel: Vec<PromptFile>,
}

/// Discover and plan prompt files in `dir`.
///
/// `dir` is the `prompts/` folder next to the audio. Non-`.md` entries are
/// ignored. Errors on a malformed prompt filename or a duplicate chain step
/// number — both are caller mistakes that should stop the run, not be
/// silently worked around.
pub fn discover_prompts(dir: &Path) -> Result<PromptPlan, PromptError> {
    if !dir.is_dir() {
        return Ok(PromptPlan::default());
    }
    let mut entries: Vec<PromptFile> = Vec::new();
    let mut names: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| PromptError::BadFilename(format!("{}: {e}", dir.display())))?
        .filter_map(std::result::Result::ok)
        .filter_map(|e| e.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    for filename in names {
        let Some(parsed) = parse_prompt_filename(&filename) else {
            continue;
        };
        let mut pf = parsed?;
        pf.path = dir.join(&pf.path);
        entries.push(pf);
    }
    plan_from_entries(entries)
}

fn plan_from_entries(entries: Vec<PromptFile>) -> Result<PromptPlan, PromptError> {
    let mut chain: Vec<PromptFile> = Vec::new();
    let mut parallel: Vec<PromptFile> = Vec::new();
    let mut seen: BTreeMap<u64, PathBuf> = BTreeMap::new();
    for entry in entries {
        match entry.order {
            Some(n) => {
                if let Some(prev) = seen.get(&n) {
                    return Err(PromptError::DuplicateStepNumber(
                        n,
                        prev.display().to_string(),
                        entry.path.display().to_string(),
                    ));
                }
                seen.insert(n, entry.path.clone());
                chain.push(entry);
            }
            None => parallel.push(entry),
        }
    }
    chain.sort_by_key(|p| p.order.unwrap_or(0));
    Ok(PromptPlan { chain, parallel })
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn touch(dir: &Path, name: &str) {
        std::fs::write(dir.join(name), "prompt body").unwrap();
    }

    #[test]
    fn parses_numbered_with_leading_zero() {
        let pf = parse_prompt_filename("01.claude.md").unwrap().unwrap();
        assert_eq!(pf.order, Some(1));
        assert_eq!(pf.provider_type, "claude");
        assert_eq!(pf.credential_label, "default");
    }

    #[test]
    fn parses_numbered_with_label() {
        let pf = parse_prompt_filename("1.openai.personal.md")
            .unwrap()
            .unwrap();
        assert_eq!(pf.order, Some(1));
        assert_eq!(pf.provider_type, "openai");
        assert_eq!(pf.credential_label, "personal");
    }

    #[test]
    fn parses_unnumbered_as_parallel() {
        let pf = parse_prompt_filename("summary.gigachat.md")
            .unwrap()
            .unwrap();
        assert_eq!(pf.order, None);
        assert_eq!(pf.name, "summary");
    }

    #[test]
    fn non_md_files_are_skipped() {
        assert!(parse_prompt_filename("readme.txt").is_none());
        assert!(parse_prompt_filename(".DS_Store").is_none());
    }

    #[test]
    fn malformed_stem_is_an_error() {
        assert!(matches!(
            parse_prompt_filename("justname.md").unwrap(),
            Err(PromptError::BadFilename(_))
        ));
        assert!(matches!(
            parse_prompt_filename("a.b.c.d.md").unwrap(),
            Err(PromptError::BadFilename(_))
        ));
    }

    #[test]
    fn chain_sorts_numerically_not_lexically() {
        let dir = TempDir::new().unwrap();
        touch(dir.path(), "2.claude.md");
        touch(dir.path(), "10.claude.md");
        touch(dir.path(), "1.openai.md");
        let plan = discover_prompts(dir.path()).unwrap();
        let orders: Vec<u64> = plan.chain.iter().map(|p| p.order.unwrap()).collect();
        assert_eq!(orders, vec![1, 2, 10]);
    }

    #[test]
    fn duplicate_step_number_is_an_error() {
        let dir = TempDir::new().unwrap();
        touch(dir.path(), "1.openai.md");
        touch(dir.path(), "01.claude.md");
        let err = discover_prompts(dir.path()).unwrap_err();
        assert!(matches!(err, PromptError::DuplicateStepNumber(1, ..)));
    }

    #[test]
    fn numbered_and_unnumbered_coexist_independently() {
        let dir = TempDir::new().unwrap();
        touch(dir.path(), "1.openai.md");
        touch(dir.path(), "2.claude.md");
        touch(dir.path(), "summary.gigachat.md");
        let plan = discover_prompts(dir.path()).unwrap();
        assert_eq!(plan.chain.len(), 2);
        assert_eq!(plan.parallel.len(), 1);
        assert_eq!(plan.parallel[0].name, "summary");
    }

    #[test]
    fn missing_prompts_dir_is_an_empty_plan() {
        let dir = TempDir::new().unwrap();
        let plan = discover_prompts(&dir.path().join("prompts")).unwrap();
        assert!(plan.chain.is_empty() && plan.parallel.is_empty());
    }

    #[test]
    fn non_prompt_files_in_dir_are_ignored() {
        let dir = TempDir::new().unwrap();
        touch(dir.path(), "1.openai.md");
        touch(dir.path(), "README.md.bak");
        touch(dir.path(), ".DS_Store");
        let plan = discover_prompts(dir.path()).unwrap();
        assert_eq!(plan.chain.len(), 1);
    }
}
