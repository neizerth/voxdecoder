//! One speed-factor pipeline run for the experimental e2e matrix.

use std::fs;
use std::time::Instant;

use tempfile::TempDir;

use super::helpers::{
    gigaam_supports_metal, path_with_pipeline_siblings, report_step_ms, word_coverage,
};
use super::{bin, with_isolation};

#[derive(Debug, Clone)]
pub struct SpeedRun {
    pub factor: f64,
    pub total_ms: u64,
    pub transcribe_ms: Option<u64>,
    pub coverage: f64,
}

pub fn run_one_factor(
    models_root: &std::path::Path,
    stem: &str,
    audio_src: &std::path::Path,
    expected: &str,
    factor: f64,
) -> SpeedRun {
    let dir = TempDir::new().unwrap();
    let audio_name = format!("{stem}.mp3");
    fs::copy(audio_src, dir.path().join(&audio_name)).unwrap();

    let job = write_speed_job(dir.path(), &audio_name, factor);

    let cfg = dir.path().join("config.toml");
    let report_path = dir.path().join("report.json");
    let wall = Instant::now();

    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    cmd.env("VD_GIGAAM_MODELS_DIR", models_root);
    cmd.env("PATH", path_with_pipeline_siblings());
    cmd.arg(&job)
        .arg("-q")
        .arg("--report")
        .arg(&report_path)
        .timeout(std::time::Duration::from_mins(30))
        .assert()
        .success();

    let wall_ms = wall.elapsed().as_millis() as u64;

    let out = dir.path().join("transcript.fixed.txt");
    assert!(out.is_file(), "missing transcript {}", out.display());
    let got = fs::read_to_string(&out).unwrap();
    let coverage = word_coverage(expected, &got);

    let (total_ms, transcribe_ms) = if report_path.is_file() {
        let report: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(&report_path).unwrap()).unwrap();
        let total = report["duration_ms"].as_u64().unwrap_or(wall_ms);
        let asr = report_step_ms(&report, "transcribe");
        (total, asr)
    } else {
        (wall_ms, None)
    };

    SpeedRun {
        factor,
        total_ms,
        transcribe_ms,
        coverage,
    }
}

fn write_speed_job(dir: &std::path::Path, audio_name: &str, factor: f64) -> std::path::PathBuf {
    let device_line = if gigaam_supports_metal() {
        "      device: metal\n"
    } else {
        ""
    };
    let job = dir.join("job.yaml");
    fs::write(
        &job,
        format!(
            r"version: 1
working_dir: {wd}
input:
  audio: {audio_name}
steps:
  - use: preprocess
    id: prepared
    output: prepared.wav
    options:
      provider: ffmpeg
      overwrite: true
      filters:
        - type: mono
        - type: resample
          rate: 16000
        - type: speed
          factor: {factor}
  - use: transcribe
    id: transcript
    input: prepared
    output: transcript.txt
    options:
      engine: gigaam
      model: v3_e2e_ctc
{device_line}      overwrite: true
  - use: fix-casing
    input: transcript
    options:
      overwrite: true
  - use: fix-asr
    options:
      overwrite: true
  - use: fix-terms
    options:
      overwrite: true
",
            wd = dir.display(),
        ),
    )
    .unwrap();
    job
}
