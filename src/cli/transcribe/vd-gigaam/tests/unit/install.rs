//! Install from a published bundle without Python.

use std::fs;

use tempfile::TempDir;
use vd_gigaam::gigaam::weights::{self, InstallOutcome};

#[path = "install_support.rs"]
mod install_support;
use install_support::{serve_dir, write_bundle};

fn isolate_no_python() {
    std::env::set_var("VD_GIGAAM_PYTHON", "/no/such/vd-gigaam-python");
    std::env::remove_var("VD_GIGAAM_CONVERT_SCRIPT");
}

#[test]
fn install_from_local_bundle_writes_converted_files_without_python() {
    let _guard = crate::env_lock();
    isolate_no_python();
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let (_archive, hash) = write_bundle(&host, "v3_e2e_ctc");
    let server = serve_dir(host);
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", &server.base);
    std::env::set_var("VD_GIGAAM_WEIGHTS_SHA256", &hash);

    let root = dir.path().join("models");
    let outcome = weights::install(&root, "v3_e2e_ctc", false, None).unwrap();
    match outcome {
        InstallOutcome::Installed(p) => {
            assert!(p.ends_with("model.safetensors"));
        }
        InstallOutcome::AlreadyPresent(p) => {
            panic!("expected Installed, got AlreadyPresent {}", p.display())
        }
    }
    assert!(root.join("v3_e2e_ctc/model.safetensors").is_file());
    assert!(root.join("v3_e2e_ctc/model.json").is_file());
    assert!(root.join("v3_e2e_ctc/tokenizer.model").is_file());
}

#[test]
fn install_zstd_bundle_without_host_zstd() {
    let _guard = crate::env_lock();
    isolate_no_python();
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let (_archive, hash) = write_bundle(&host, "v3_e2e_ctc");
    let server = serve_dir(host);
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", &server.base);
    std::env::set_var("VD_GIGAAM_WEIGHTS_SHA256", &hash);

    let empty_bin = dir.path().join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    std::env::set_var("PATH", &empty_bin);

    let root = dir.path().join("models");
    let outcome = weights::install(&root, "v3_e2e_ctc", false, None);
    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    outcome.unwrap();
    assert!(root.join("v3_e2e_ctc/model.safetensors").is_file());
}

#[test]
fn install_zstd_checksum_mismatch_does_not_install() {
    let _guard = crate::env_lock();
    isolate_no_python();
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let (_archive, _hash) = write_bundle(&host, "v3_e2e_ctc");
    let server = serve_dir(host);
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", &server.base);
    std::env::set_var(
        "VD_GIGAAM_WEIGHTS_SHA256",
        "0000000000000000000000000000000000000000000000000000000000000000",
    );

    let root = dir.path().join("models");
    let err = weights::install(&root, "v3_e2e_ctc", false, None).unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("checksum mismatch"),
        "error should name checksum mismatch: {text}"
    );
    assert!(!root.join("v3_e2e_ctc/model.safetensors").is_file());
}

#[test]
fn install_missing_bundle_without_convert_names_safetensors_not_torch() {
    let _guard = crate::env_lock();
    isolate_no_python();
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", "http://127.0.0.1:1");
    std::env::remove_var("VD_GIGAAM_WEIGHTS_SHA256");
    let dir = TempDir::new().unwrap();
    let err = weights::install(dir.path(), "v3_e2e_ctc", false, None).unwrap_err();
    let text = err.to_string();
    assert!(
        text.contains("converted SafeTensors"),
        "error should name converted SafeTensors: {text}"
    );
    assert!(
        !text.to_ascii_lowercase().contains("torch"),
        "error must not mention torch: {text}"
    );
}

#[test]
fn install_already_present_is_noop_and_force_refetches() {
    let _guard = crate::env_lock();
    isolate_no_python();
    let dir = TempDir::new().unwrap();
    let host = dir.path().join("host");
    fs::create_dir_all(&host).unwrap();
    let (_archive, hash) = write_bundle(&host, "v3_e2e_ctc");
    let server = serve_dir(host);
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", &server.base);
    std::env::set_var("VD_GIGAAM_WEIGHTS_SHA256", &hash);

    let root = dir.path().join("models");
    weights::install(&root, "v3_e2e_ctc", false, None).unwrap();
    let hits_after_first = *server.hits.lock().unwrap();
    let second = weights::install(&root, "v3_e2e_ctc", false, None).unwrap();
    assert!(matches!(second, InstallOutcome::AlreadyPresent(_)));
    assert_eq!(*server.hits.lock().unwrap(), hits_after_first);

    weights::install(&root, "v3_e2e_ctc", true, None).unwrap();
    assert!(*server.hits.lock().unwrap() > hits_after_first);
    assert!(root.join("v3_e2e_ctc/model.safetensors").is_file());
}

#[test]
fn install_falls_back_to_convert_when_bundle_fails() {
    let _guard = crate::env_lock();
    let dir = TempDir::new().unwrap();
    let fake_py = dir.path().join("fake-python");
    fs::write(
        &fake_py,
        r#"#!/bin/sh
if [ "$1" = "-c" ]; then
  exit 0
fi
out=""
while [ $# -gt 0 ]; do
  if [ "$1" = "-o" ]; then
    out="$2"
    shift
  fi
  shift
done
mkdir -p "$out"
printf 'converted' > "$out/model.safetensors"
printf '{"decoder":"ctc"}' > "$out/model.json"
"#,
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(&fake_py).unwrap().permissions();
        perms.set_mode(0o755);
        fs::set_permissions(&fake_py, perms).unwrap();
    }

    let root = dir.path().join("models");
    fs::create_dir_all(&root).unwrap();
    fs::write(root.join("v3_e2e_ctc.ckpt"), b"ckpt").unwrap();
    fs::write(root.join("v3_e2e_ctc_tokenizer.model"), b"tok").unwrap();

    std::env::set_var("VD_GIGAAM_PYTHON", &fake_py);
    std::env::set_var("VD_GIGAAM_WEIGHTS_BASE", "http://127.0.0.1:1");
    std::env::remove_var("VD_GIGAAM_WEIGHTS_SHA256");

    let outcome = weights::install(&root, "v3_e2e_ctc", false, None).unwrap();
    assert!(matches!(outcome, InstallOutcome::Installed(_)));
    assert_eq!(
        fs::read(root.join("v3_e2e_ctc/model.safetensors")).unwrap(),
        b"converted"
    );
}
