//! Context store: add/remove/list/show over a real (tempdir) `.voxdecoder`.

#![cfg(test)]
use std::fs;

use tempfile::TempDir;
use vd_context::{add, list, remove, show, ContextError};

#[cfg(test)]
fn voxdecoder(dir: &TempDir) -> std::path::PathBuf {
    let p = dir.path().join(".voxdecoder");
    fs::create_dir_all(&p).unwrap_or_else(|e| panic!("mkdir {}: {e}", p.display()));
    p
}

#[cfg(test)]
fn write_file(dir: &TempDir, name: &str, contents: &str) -> std::path::PathBuf {
    let p = dir.path().join(name);
    fs::write(&p, contents).unwrap_or_else(|e| panic!("write {}: {e}", p.display()));
    p
}

#[test]
fn add_creates_context_dir_with_manifest() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let note = write_file(&dir, "note.txt", "hello world");

    let summary = add(&vd, "My Context", &[note]).unwrap();
    assert_eq!(summary.slug, "my-context");
    assert_eq!(summary.manifest.name, "My Context");
    assert!(vd.join("contexts/my-context/manifest.yml").is_file());
}

#[test]
fn add_routes_dict_yaml_by_extension_to_terms() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let terms = write_file(
        &dir,
        "it.dict.yaml",
        "version: 1\nentries:\n  - canonical: GitHub\n    variants: [гитхаб]\n",
    );

    add(&vd, "it", &[terms]).unwrap();
    let terms_path = vd.join("contexts/it/terms.yml");
    assert!(terms_path.is_file());
    let text = fs::read_to_string(terms_path).unwrap();
    assert!(text.contains("GitHub"));
}

#[test]
fn add_routes_aff_dic_pair_to_dictionaries_dir() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let aff = write_file(&dir, "ru_RU.aff", "SET UTF-8\n");
    let dic = write_file(&dir, "ru_RU.dic", "1\nпривет\n");

    add(&vd, "dicts", &[aff, dic]).unwrap();
    assert!(vd.join("contexts/dicts/dictionaries/ru_RU.aff").is_file());
    assert!(vd.join("contexts/dicts/dictionaries/ru_RU.dic").is_file());
}

#[test]
fn add_always_preserves_original_in_raw() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let note = write_file(&dir, "note.txt", "hello world");

    add(&vd, "notes", &[note]).unwrap();
    let raw = vd.join("contexts/notes/raw/note.txt");
    assert!(raw.is_file());
    assert_eq!(fs::read_to_string(raw).unwrap(), "hello world");
}

#[test]
fn add_twice_merges_terms_last_wins() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let first = write_file(
        &dir,
        "a.dict.yaml",
        "version: 1\nentries:\n  - canonical: Alpha\n    variants: [альфа]\n",
    );
    let second = write_file(
        &dir,
        "b.dict.yaml",
        "version: 1\nentries:\n  - canonical: Beta\n    variants: [бета]\n",
    );

    add(&vd, "combo", &[first]).unwrap();
    add(&vd, "combo", &[second]).unwrap();

    let text = fs::read_to_string(vd.join("contexts/combo/terms.yml")).unwrap();
    assert!(
        text.contains("Alpha"),
        "first entry must survive a second add: {text}"
    );
    assert!(
        text.contains("Beta"),
        "second entry must be merged in: {text}"
    );
}

#[test]
fn add_same_name_different_casing_hits_same_context() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let note = write_file(&dir, "note.txt", "x");

    add(&vd, "Frontend", std::slice::from_ref(&note)).unwrap();
    add(&vd, "frontend", &[note]).unwrap();

    let contexts = list(&vd).unwrap();
    assert_eq!(
        contexts.len(),
        1,
        "case-insensitive name must not create a second context"
    );
}

#[test]
fn add_missing_source_file_errors() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let missing = dir.path().join("does-not-exist.txt");

    let err = add(&vd, "x", &[missing]).unwrap_err();
    assert!(matches!(err, ContextError::MissingFile(_)));
}

#[test]
fn list_is_empty_when_no_contexts_dir_exists() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    assert!(list(&vd).unwrap().is_empty());
}

#[test]
fn remove_deletes_the_context_directory() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let note = write_file(&dir, "note.txt", "x");
    add(&vd, "temp", &[note]).unwrap();
    assert_eq!(list(&vd).unwrap().len(), 1);

    remove(&vd, "temp").unwrap();
    assert!(list(&vd).unwrap().is_empty());
}

#[test]
fn remove_unknown_context_is_not_found() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let err = remove(&vd, "nope").unwrap_err();
    assert!(matches!(err, ContextError::NotFound(_)));
}

#[test]
fn show_reports_raw_and_dictionary_files() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    let note = write_file(&dir, "note.txt", "hello");
    add(&vd, "detail", &[note]).unwrap();

    let detail = show(&vd, "detail").unwrap();
    assert_eq!(detail.raw_files.len(), 1);
    assert!(
        !detail.material_files.is_empty(),
        "plain text routes through vd-assets convert into materials/"
    );
}

#[test]
fn show_unknown_context_is_not_found() {
    let dir = TempDir::new().unwrap();
    let vd = voxdecoder(&dir);
    assert!(matches!(
        show(&vd, "nope").unwrap_err(),
        ContextError::NotFound(_)
    ));
}
