//! Binary-level e2e tests — no real Ollama required (network paths are
//! exercised at the unit level with a `TcpListener` mock in `src/ollama.rs`).

use std::fs;

use assert_cmd::Command;
use predicates::prelude::*;
use tempfile::TempDir;

fn bin() -> Command {
    Command::cargo_bin("vd-fix-ai").unwrap()
}

#[test]
fn missing_strategy_flag_exits_usage() {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join("x.md");
    fs::write(&input, "hello").unwrap();

    bin()
        .args(["-i"])
        .arg(&input)
        .assert()
        .failure()
        .stderr(predicate::str::contains("strategy"));
}

#[test]
fn missing_input_exits_3() {
    bin()
        .args(["-i", "/does/not/exist.md", "--strategy", "make-natural"])
        .assert()
        .failure()
        .code(3);
}

#[test]
fn dry_run_prints_plan_without_network() {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join("meeting.md");
    fs::write(&input, "**A**\nПривет.").unwrap();

    bin()
        .args(["-i"])
        .arg(&input)
        .args(["--strategy", "remove-fillers", "--dry-run", "--json"])
        .assert()
        .success()
        .stdout(predicate::str::contains("meeting.md"))
        .stdout(predicate::str::contains("remove-fillers"));
}

#[test]
fn dry_run_never_modifies_input_file() {
    let dir = TempDir::new().unwrap();
    let input = dir.path().join("meeting.md");
    fs::write(&input, "hello").unwrap();

    bin()
        .args(["-i"])
        .arg(&input)
        .args(["--strategy", "make-natural", "--dry-run"])
        .assert()
        .success();

    assert_eq!(
        fs::read_to_string(&input).unwrap(),
        "hello",
        "dry-run must not touch the filesystem"
    );
}
