//! Experimental: ASR wall-time vs preprocess `speed` factor.
//!
//! Gate: `VD_PIPELINE_E2E_SPEED=1` + `#[ignore]`.
//! Needs: `vd-gigaam` (CTC), `vd-preprocess`, system `ffmpeg`, fixture audio.
//! Prefer: `cargo test --release`.
//!
//! Bands via `VD_PIPELINE_E2E_SPEED_BAND`:
//! - `low`  — `1.0 / 1.25 / 1.5 / 1.75 / 2.0`
//! - `high` — `1.0` baseline + `2.0 / 2.25 / 2.5 / 2.75 / 3.0 / 3.5 / 4.0`
//! - `all`  — union (default)
//!
//! Asserts sped-up runs finish faster than 1× with coverage not collapsing vs baseline.
//! High factors (>2×) use a progressive coverage-drop budget (atempo chain + ASR stress);
//! around 4× some clips show a real accuracy cliff — still floored, not held to the 1–2× bar.

use super::helpers::{child_available, ctc_model_ready, ffmpeg_available, gigaam_models_root};
use super::speed_matrix::run_speed_matrix;

const FACTORS_LOW: &[f64] = &[1.0, 1.25, 1.5, 1.75, 2.0];
const FACTORS_HIGH_TAIL: &[f64] = &[2.0, 2.25, 2.5, 2.75, 3.0, 3.5, 4.0];

#[test]
#[ignore = "experimental: VD_PIPELINE_E2E_SPEED=1, ffmpeg, vd-preprocess, vd-gigaam CTC, fixture audio"]
fn preprocess_speed_faster_than_1x() {
    if std::env::var_os("VD_PIPELINE_E2E_SPEED").as_deref() != Some(std::ffi::OsStr::new("1")) {
        eprintln!("skip preprocess_speed_faster_than_1x: set VD_PIPELINE_E2E_SPEED=1");
        return;
    }
    if !child_available("vd-gigaam") {
        eprintln!("skip: vd-gigaam not built");
        return;
    }
    if !child_available("vd-preprocess") {
        eprintln!("skip: vd-preprocess not built");
        return;
    }
    if !ffmpeg_available() {
        eprintln!("skip: ffmpeg not on PATH (or VD_FFMPEG)");
        return;
    }

    let models_root = gigaam_models_root();
    if !ctc_model_ready(&models_root) {
        eprintln!(
            "skip: missing {}/v3_e2e_ctc/model.safetensors",
            models_root.display()
        );
        return;
    }

    let factors = selected_factors();
    eprintln!("speed factors: {factors:?}");
    let clips = selected_clips();
    for (stem, audio_rel, expected_rel) in clips {
        run_speed_matrix(&models_root, stem, audio_rel, expected_rel, &factors);
    }
}

fn selected_factors() -> Vec<f64> {
    match std::env::var("VD_PIPELINE_E2E_SPEED_BAND").as_deref() {
        Ok("low") => FACTORS_LOW.to_vec(),
        Ok("high") => {
            let mut v = vec![1.0];
            v.extend_from_slice(FACTORS_HIGH_TAIL);
            v
        }
        Ok("all") | Err(_) => {
            let mut v = FACTORS_LOW.to_vec();
            for &f in FACTORS_HIGH_TAIL {
                if v.iter().all(|x| (x - f).abs() > 1e-9) {
                    v.push(f);
                }
            }
            v
        }
        Ok(other) => {
            eprintln!("unknown VD_PIPELINE_E2E_SPEED_BAND={other}; using all");
            let mut v = FACTORS_LOW.to_vec();
            for &f in FACTORS_HIGH_TAIL {
                if v.iter().all(|x| (x - f).abs() > 1e-9) {
                    v.push(f);
                }
            }
            v
        }
    }
}

fn selected_clips() -> Vec<(&'static str, &'static str, &'static str)> {
    let all = [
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
    ];
    match std::env::var("VD_PIPELINE_E2E_SPEED_CLIP").as_deref() {
        Ok("hobby") => vec![all[0]],
        Ok("sauna") => vec![all[1]],
        Ok("all") | Err(_) => all.to_vec(),
        Ok(other) => {
            eprintln!("unknown VD_PIPELINE_E2E_SPEED_CLIP={other}; using all");
            all.to_vec()
        }
    }
}
