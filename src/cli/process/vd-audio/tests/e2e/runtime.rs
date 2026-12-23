//! vd-audio talks to vd-srv only; unreachable Runtime exits 4.

use std::fs;

use assert_cmd::cargo::cargo_bin;
use predicates::prelude::*;
use tempfile::TempDir;

#[test]
fn runtime_down_exits_4_and_does_not_start_daemon() {
    let dir = TempDir::new().unwrap();
    let wav = dir.path().join("clip.wav");
    fs::copy(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../transcribe/vd-gigaam/fixtures/audio/silence_0.2s.wav"),
        &wav,
    )
    .unwrap();
    let sock = dir.path().join("missing.sock");

    assert_cmd::Command::new(cargo_bin!("vd-audio"))
        .env("TERMUX_VERSION", "0.118")
        .env("VD_SOCKET", &sock)
        .args(["--transport", "uds", wav.to_str().unwrap()])
        .assert()
        .failure()
        .code(4)
        .stderr(predicate::str::is_empty().not());

    assert!(!sock.exists());
}
