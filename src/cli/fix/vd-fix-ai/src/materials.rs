//! Load `--materials` into a short glossary block the prompt can attach.
//!
//! `--materials` is a `vd-assets` bundle: `terms.yml` + `md/`. Same source
//! vd-fix-asr/vd-fix-terms already read via `req.context_assets`, just
//! turned into prose for an LLM prompt instead of a phonetic-correction
//! vocabulary set.

use std::path::Path;

/// `None` when there is nothing to attach (no `--materials`, or the bundle
/// is present but empty) — callers must not emit a glossary section at all
/// in that case, not an empty one.
pub fn load_glossary(materials_dir: &Path) -> Option<String> {
    let dict = vd_assets::load_dictionary(
        &[materials_dir.to_path_buf()],
        &vd_assets::DictionaryOptions::default(),
    )
    .ok()?;
    if dict.entries.is_empty() && dict.forms.is_empty() {
        return None;
    }
    let mut lines = Vec::new();
    for entry in &dict.entries {
        if entry.variants.is_empty() {
            lines.push(entry.canonical.clone());
        } else {
            lines.push(format!(
                "{} ({})",
                entry.canonical,
                entry.variants.join(", ")
            ));
        }
    }
    for form in &dict.forms {
        lines.push(form.clone());
    }
    if lines.is_empty() {
        return None;
    }
    Some(lines.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;

    #[test]
    fn missing_materials_dir_yields_none() {
        let dir = TempDir::new().unwrap();
        assert!(load_glossary(&dir.path().join("nope")).is_none());
    }

    #[test]
    fn empty_assets_dir_yields_none() {
        let dir = TempDir::new().unwrap();
        assert!(load_glossary(dir.path()).is_none());
    }

    #[test]
    fn terms_yml_produces_a_glossary_block() {
        let dir = TempDir::new().unwrap();
        let mut f = std::fs::File::create(dir.path().join("terms.yml")).unwrap();
        writeln!(
            f,
            "version: 1\nentries:\n  - canonical: Кубернетис\n    variants: [кубернейтис, кубер]\nforms: []"
        )
        .unwrap();
        let g = load_glossary(dir.path()).unwrap();
        assert!(g.contains("Кубернетис"));
        assert!(g.contains("кубернейтис"));
    }
}
