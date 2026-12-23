//! ffmpeg provider lookup.

use vd_preprocess::provider_available_for_plan;

#[test]
fn missing_ffmpeg_error_names_ffmpeg() {
    let dir = tempfile::TempDir::new().unwrap();
    let prev_ffmpeg = std::env::var_os("VD_FFMPEG");
    let prev_path = std::env::var_os("PATH");
    std::env::set_var("VD_FFMPEG", dir.path().join("missing-ffmpeg"));
    std::env::set_var("PATH", dir.path());
    let err = provider_available_for_plan("ffmpeg").unwrap_err();
    let text = err.to_string();
    match prev_ffmpeg {
        Some(v) => std::env::set_var("VD_FFMPEG", v),
        None => std::env::remove_var("VD_FFMPEG"),
    }
    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    assert!(
        text.contains("ffmpeg"),
        "missing provider should name ffmpeg: {text}"
    );
}

#[test]
fn vd_ffmpeg_override_is_accepted_when_file_exists() {
    let dir = tempfile::TempDir::new().unwrap();
    let fake = dir.path().join("ffmpeg");
    std::fs::write(&fake, b"#!/bin/sh\n").unwrap();
    let prev = std::env::var_os("VD_FFMPEG");
    std::env::set_var("VD_FFMPEG", &fake);
    let ok = provider_available_for_plan("ffmpeg");
    match prev {
        Some(v) => std::env::set_var("VD_FFMPEG", v),
        None => std::env::remove_var("VD_FFMPEG"),
    }
    ok.unwrap();
}
