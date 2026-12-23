//! Full-pipeline clip runner for light e2e.

use std::fs;

use tempfile::TempDir;

use super::helpers::{env_path_prepend, gigaam_supports_metal, which_near_pipeline, word_coverage};
use super::{bin, fixture, with_isolation};

pub fn run_full_pipeline_clip(
    models_root: &std::path::Path,
    stem: &str,
    audio_rel: &str,
    expected_rel: &str,
) {
    let audio_src = fixture(audio_rel);
    let expected_src = fixture(expected_rel);
    assert!(
        audio_src.is_file(),
        "missing audio fixture {}",
        audio_src.display()
    );
    assert!(
        expected_src.is_file(),
        "missing expected transcript {}",
        expected_src.display()
    );

    let dir = TempDir::new().unwrap();
    let audio_name = format!("{stem}.mp3");
    let audio = dir.path().join(&audio_name);
    fs::copy(&audio_src, &audio).unwrap();
    let job = dir.path().join("job.yaml");
    let device_line = if gigaam_supports_metal() {
        eprintln!("=== {stem}: device=metal ===");
        "      device: metal\n"
    } else {
        eprintln!("=== {stem}: device=default (no metal in vd-gigaam) ===");
        ""
    };
    fs::write(
        &job,
        format!(
            "version: 1\nworking_dir: {}\ninput:\n  audio: {audio_name}\nsteps:\n  - use: transcribe\n    options:\n      engine: gigaam\n      model: v3_e2e_ctc\n{device_line}      overwrite: true\n  - use: fix-casing\n    options:\n      overwrite: true\n  - use: fix-asr\n    options:\n      overwrite: true\n  - use: fix-terms\n    options:\n      overwrite: true\n  - use: fix-layout\n    options:\n      overwrite: true\n",
            dir.path().display()
        ),
    )
    .unwrap();
    let cfg = dir.path().join("config.toml");

    let report_path = dir.path().join("report.json");
    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    cmd.env("VD_GIGAAM_MODELS_DIR", models_root);
    if let Ok(d) = which_near_pipeline("vd-gigaam") {
        if let Some(parent) = d.parent() {
            cmd.env("PATH", env_path_prepend(parent));
        }
    }
    cmd.arg(&job)
        .arg("-q")
        .arg("--report")
        .arg(&report_path)
        .timeout(std::time::Duration::from_mins(30))
        .assert()
        .success();

    let out = dir
        .path()
        .join(".voxdecoder/work")
        .join(format!("{stem}.fixed.txt"));
    assert!(
        out.is_file(),
        "expected cleaned transcript {}",
        out.display()
    );
    assert!(
        report_path.is_file(),
        "expected execution report {}",
        report_path.display()
    );

    print_report(stem, &report_path);

    let got = fs::read_to_string(&out).unwrap();
    let expected = fs::read_to_string(&expected_src).unwrap();
    let coverage = word_coverage(&expected, &got);
    assert!(
        coverage >= 0.75,
        "{stem}: transcript word coverage {coverage:.2} < 0.75\n--- expected ---\n{expected}\n--- got ---\n{got}"
    );
}

fn print_report(stem: &str, report_path: &std::path::Path) {
    let report_raw = fs::read_to_string(report_path).unwrap();
    let report: serde_json::Value = serde_json::from_str(&report_raw).unwrap();
    eprintln!(
        "=== report {stem} total_ms={} status={} ===",
        report["duration_ms"], report["status"]
    );
    if let Some(steps) = report["steps"].as_array() {
        for s in steps {
            eprintln!(
                "  {:>16}  {:>8} ms  {}",
                s["capability"].as_str().unwrap_or("?"),
                s["duration_ms"],
                s["status"].as_str().unwrap_or("?")
            );
        }
    }
}
