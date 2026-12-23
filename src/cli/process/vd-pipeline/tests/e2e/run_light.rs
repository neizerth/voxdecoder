//! Light e2e runs (real child CLIs when available).

use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::helpers::{
    child_available, ctc_model_ready, env_path_prepend, gigaam_models_root, which_near_pipeline,
};
use super::run_light_clip::run_full_pipeline_clip;
use super::{bin, fixture, with_isolation};

fn find_output_file(work_dir: &Path, filename: &str) -> Option<std::path::PathBuf> {
    // ADR 0023 Decision 2: default location is now out/, sibling to the input.
    let out = work_dir.join("out").join(filename);
    if out.exists() {
        return Some(out);
    }
    // Try cache first (using VD_HOME, usually work_dir/cache) — pre-ADR-0023 default.
    let cache_root = work_dir.join("cache");
    if cache_root.exists() {
        if let Ok(cache_entries) = std::fs::read_dir(&cache_root) {
            for e in cache_entries.flatten() {
                let candidate = e.path().join(filename);
                if candidate.exists() {
                    return Some(candidate);
                }
            }
        }
    }
    // Fallback: even older location.
    let fallback = work_dir.join(".voxdecoder/work").join(filename);
    if fallback.exists() {
        return Some(fallback);
    }
    None
}

#[test]
fn run_fix_only() {
    if !(child_available("vd-fix-casing")
        && child_available("vd-fix-asr")
        && child_available("vd-fix-terms")
        && child_available("vd-fix-layout"))
    {
        eprintln!("skip run_fix_only: fix CLIs not built");
        return;
    }

    let dir = TempDir::new().unwrap();
    let sample = dir.path().join("sample.txt");
    fs::copy(fixture("sample.txt"), &sample).unwrap();
    let job = dir.path().join("job.yaml");
    fs::write(
        &job,
        format!(
            "version: 1\nworking_dir: {}\nsteps:\n  - use: fix-casing\n    input: sample.txt\n    options:\n      overwrite: true\n  - use: fix-asr\n    options:\n      overwrite: true\n  - use: fix-terms\n    options:\n      overwrite: true\n  - use: fix-layout\n    options:\n      overwrite: true\n",
            dir.path().display()
        ),
    )
    .unwrap();
    let cfg = dir.path().join("config.toml");

    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    cmd.env("VD_HOME", dir.path());
    cmd.arg(job).arg("-q").assert().success();

    let fixed = find_output_file(dir.path(), "sample.fixed.txt")
        .unwrap_or_else(|| dir.path().join("out/sample.fixed.txt"));
    assert!(
        fixed.exists(),
        "expected {} after fix chain",
        fixed.display()
    );
}

#[test]
fn run_prepare_context() {
    if !child_available("vd-assets") {
        eprintln!("skip run_prepare_context: vd-assets not built");
    }

    let dir = TempDir::new().unwrap();
    let docs = dir.path().join("docs");
    fs::create_dir(&docs).unwrap();
    fs::copy(fixture("docs/notes.md"), docs.join("notes.md")).unwrap();
    let assets = dir.path().join("assets");
    let job = dir.path().join("job.yaml");
    fs::write(
        &job,
        format!(
            "version: 1\nworking_dir: {}\ncontext:\n  docs: docs\n  assets: assets\nsteps:\n  - use: prepare-context\n",
            dir.path().display()
        ),
    )
    .unwrap();
    let cfg = dir.path().join("config.toml");

    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    cmd.arg(job).arg("-q").assert().success();

    assert!(assets.join("terms.yml").exists() || assets.join("md").exists());
}

#[test]
fn run_diarize_stub() {
    if !child_available("vd-diarize") {
        eprintln!("skip run_diarize_stub: vd-diarize not built");
        return;
    }

    let dir = TempDir::new().unwrap();
    let audio = dir.path().join("meeting.wav");
    fs::write(&audio, vec![0u8; 16_000]).unwrap();
    let job = dir.path().join("job.yaml");
    fs::write(
        &job,
        format!(
            "version: 1\nworking_dir: {}\ninput:\n  audio: meeting.wav\nsteps:\n  - use: diarize\n    options:\n      backend:\n        provider: stub\n      overwrite: true\n",
            dir.path().display()
        ),
    )
    .unwrap();
    let cfg = dir.path().join("config.toml");

    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    cmd.env("VD_HOME", dir.path());
    if let Ok(d) = which_near_pipeline("vd-diarize") {
        if let Some(parent) = d.parent() {
            let path = env_path_prepend(parent);
            cmd.env("PATH", path);
        }
    }
    cmd.arg(&job).arg("-q").assert().success();

    let out = find_output_file(dir.path(), "meeting.diarization.json")
        .unwrap_or_else(|| dir.path().join("out/meeting.diarization.json"));
    assert!(out.exists(), "expected {}", out.display());
}

#[test]
#[ignore = "requires VD_PIPELINE_E2E_FULL=1, audio, converted CTC weights, and vd-gigaam"]
fn run_full_pipeline() {
    if std::env::var_os("VD_PIPELINE_E2E_FULL").as_deref() != Some(std::ffi::OsStr::new("1")) {
        eprintln!("skip run_full_pipeline: set VD_PIPELINE_E2E_FULL=1");
        return;
    }
    if !child_available("vd-gigaam") {
        eprintln!("skip run_full_pipeline: vd-gigaam not built");
        return;
    }

    let models_root = gigaam_models_root();
    if !ctc_model_ready(&models_root) {
        eprintln!(
            "skip run_full_pipeline: missing {}/v3_e2e_ctc/model.safetensors",
            models_root.display()
        );
        return;
    }

    for (stem, audio_rel, expected_rel) in [
        (
            "02-03-strannoye-hobby",
            "audio/02-03-strannoye-hobby.mp3",
            "audio/02-03-strannoye-hobby.expected.txt",
        ),
        (
            "text-beginner-russian-sauna",
            "audio/text-beginner-russian-sauna.mp3",
            "audio/text-beginner-russian-sauna.expected.txt",
        ),
    ] {
        run_full_pipeline_clip(&models_root, stem, audio_rel, expected_rel);
    }
}
