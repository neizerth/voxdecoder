//! Audio load unit tests against fixtures.

use std::path::PathBuf;

use vd_gigaam::audio::load_pcm16k_mono;

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/audio/silence_0.2s.wav")
}

#[test]
fn loads_silence_fixture_as_16k_mono() {
    let pcm = load_pcm16k_mono(&fixture()).unwrap();
    assert_eq!(pcm.len(), 3200);
    assert!(pcm.iter().all(|s| s.abs() < 1e-3));
}

#[test]
fn missing_ffmpeg_error_names_ffmpeg() {
    let dir = tempfile::TempDir::new().unwrap();
    let ogg = dir.path().join("clip.ogg");
    std::fs::write(&ogg, b"not-a-real-ogg").unwrap();
    let prev_ffmpeg = std::env::var_os("VD_FFMPEG");
    let prev_path = std::env::var_os("PATH");
    std::env::set_var("VD_FFMPEG", dir.path().join("missing-ffmpeg"));
    std::env::set_var("PATH", dir.path());
    let err = load_pcm16k_mono(&ogg).unwrap_err();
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
        "missing decoder should name ffmpeg: {text}"
    );
}
