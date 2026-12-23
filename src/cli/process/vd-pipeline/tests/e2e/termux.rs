//! Termux env still plans a local Job DAG.

use std::fs;

use predicates::prelude::*;
use tempfile::TempDir;

use super::{bin, with_isolation};

#[test]
fn termux_dry_run_plans_local_dag() {
    let dir = TempDir::new().unwrap();
    let audio = dir.path().join("meeting.wav");
    fs::write(&audio, b"fake").unwrap();
    let cfg = dir.path().join("config.toml");

    let mut cmd = bin();
    with_isolation(&mut cmd, &cfg);
    let stdout = cmd
        .env("TERMUX_VERSION", "0.118")
        .args(["-i"])
        .arg(&audio)
        .args(["--dry-run", "--json", "-q"])
        .assert()
        .success()
        .stdout(predicate::str::contains("transcribe"))
        .get_output()
        .stdout
        .clone();
    let v: serde_json::Value = serde_json::from_slice(&stdout).unwrap();
    assert!(v["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|s| s["use"] == "transcribe"));
}
