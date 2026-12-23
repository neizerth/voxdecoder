//! E2E install / Termux device / missing ffmpeg against the `vd-gigaam` binary.

use std::fs;
use std::path::Path;
use std::time::Duration;

use assert_cmd::cargo::cargo_bin;
use predicates::prelude::*;
use tempfile::TempDir;

#[path = "install_support.rs"]
mod install_support;
use install_support::{serve_dir, write_bundle};

fn bin() -> assert_cmd::Command {
    assert_cmd::Command::new(cargo_bin!("vd-gigaam"))
}

#[test]
fn e2e_install_from_published_bundle_without_python() {
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let hash = write_bundle(&host);
    let base = serve_dir(host);
    let models = dir.path().join("models");
    let config = dir.path().join("config.toml");

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_GIGAAM_WEIGHTS_BASE", &base)
        .env("VD_GIGAAM_WEIGHTS_SHA256", &hash)
        .env("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python")
        .args(["install", "v3_e2e_ctc", "-q"])
        .timeout(Duration::from_secs(15))
        .assert()
        .success();

    assert!(models.join("v3_e2e_ctc/model.safetensors").is_file());
    assert!(models.join("v3_e2e_ctc/model.json").is_file());
}

#[test]
fn e2e_install_missing_bundle_without_python_names_safetensors() {
    let dir = TempDir::new().unwrap();
    let models = dir.path().join("models");
    fs::create_dir_all(&models).unwrap();
    let config = dir.path().join("config.toml");

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_GIGAAM_WEIGHTS_BASE", "http://127.0.0.1:1")
        .env("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python")
        .args(["install", "v3_e2e_ctc", "-q"])
        .timeout(Duration::from_secs(10))
        .assert()
        .failure()
        .stderr(predicate::str::contains("converted SafeTensors"))
        .stderr(predicate::str::contains("torch").not());
}

#[test]
fn e2e_install_second_run_is_already_installed_and_force_refetches() {
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let hash = write_bundle(&host);
    let base = serve_dir(host);
    let models = dir.path().join("models");
    let config = dir.path().join("config.toml");

    let mut first = bin();
    first
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_GIGAAM_WEIGHTS_BASE", &base)
        .env("VD_GIGAAM_WEIGHTS_SHA256", &hash)
        .env("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python")
        .args(["install", "v3_e2e_ctc"])
        .timeout(Duration::from_secs(15))
        .assert()
        .success();

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_GIGAAM_WEIGHTS_BASE", "http://127.0.0.1:1")
        .env("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python")
        .args(["install", "v3_e2e_ctc"])
        .timeout(Duration::from_secs(10))
        .assert()
        .success()
        .stderr(predicate::str::contains("already installed"));

    fs::write(models.join("v3_e2e_ctc/model.safetensors"), b"stale").unwrap();
    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_GIGAAM_WEIGHTS_BASE", &base)
        .env("VD_GIGAAM_WEIGHTS_SHA256", &hash)
        .env("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python")
        .args(["install", "v3_e2e_ctc", "--force", "-q"])
        .timeout(Duration::from_secs(15))
        .assert()
        .success();
    assert_eq!(
        fs::read(models.join("v3_e2e_ctc/model.safetensors")).unwrap(),
        b"e2e-safetensors"
    );
}

#[test]
fn e2e_cpu_binary_rejects_cuda() {
    if cfg!(feature = "cuda") {
        return;
    }
    let dir = TempDir::new().unwrap();
    let config = dir.path().join("config.toml");
    let models = dir.path().join("models");
    fs::create_dir_all(&models).unwrap();
    let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/audio/silence_0.2s.wav");

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .args([
            "run",
            "-i",
            wav.to_str().unwrap(),
            "--device",
            "cuda",
            "--dry-run",
        ])
        .assert()
        .failure()
        .code(2);
}

#[test]
fn e2e_termux_rejects_cuda_and_auto_is_cpu() {
    let dir = TempDir::new().unwrap();
    let config = dir.path().join("config.toml");
    let models = dir.path().join("models");
    fs::create_dir_all(&models).unwrap();
    let wav = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/audio/silence_0.2s.wav");

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("TERMUX_VERSION", "0.118")
        .args([
            "run",
            "-i",
            wav.to_str().unwrap(),
            "--device",
            "cuda",
            "--dry-run",
        ])
        .assert()
        .failure()
        .code(2);

    let stdout = bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("TERMUX_VERSION", "0.118")
        .args([
            "run",
            "-i",
            wav.to_str().unwrap(),
            "--device",
            "auto",
            "--dry-run",
            "--json",
        ])
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let plan: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert_eq!(plan["device"], "cpu");
}

#[test]
fn e2e_non_wav_missing_ffmpeg_names_ffmpeg() {
    let dir = TempDir::new().unwrap();
    let config = dir.path().join("config.toml");
    let models = dir.path().join("models");
    fs::create_dir_all(models.join("v3_e2e_ctc")).unwrap();
    fs::write(models.join("v3_e2e_ctc/model.safetensors"), b"x").unwrap();
    fs::write(
        models.join("v3_e2e_ctc/model.json"),
        br#"{"model_name":"v3_e2e_ctc","decoder":"ctc"}"#,
    )
    .unwrap();
    let ogg = dir.path().join("clip.ogg");
    fs::write(&ogg, b"ogg").unwrap();

    bin()
        .env("VD_GIGAAM_CONFIG", &config)
        .env("VD_GIGAAM_MODELS_DIR", &models)
        .env("VD_FFMPEG", dir.path().join("no-ffmpeg"))
        .env("PATH", dir.path())
        .args([
            "run",
            "-i",
            ogg.to_str().unwrap(),
            "-m",
            "v3_e2e_ctc",
            "--device",
            "cpu",
            "-q",
        ])
        .timeout(Duration::from_secs(10))
        .assert()
        .failure()
        .stderr(predicate::str::contains("ffmpeg"));
}
