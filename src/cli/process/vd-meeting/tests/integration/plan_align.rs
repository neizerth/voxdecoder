//! Longest-alignment pad planning.

use vd_meeting::{
    plan_job, BuildOptions, DiarizationEnabled, DiarizationPolicy, InputRole, MeetingModel,
    MeetingRequest,
};
use vd_pipeline::resolve_job;

use super::plan_dag::src;

/// Minimal mono PCM16 WAV so ffprobe can read duration.
fn write_wav(path: &std::path::Path, duration_sec: f64, sample_rate: u32) {
    let n = (duration_sec * f64::from(sample_rate)).round() as u32;
    let data_bytes = n * 2;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVE");
    buf.extend_from_slice(b"fmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes()); // PCM
    buf.extend_from_slice(&1u16.to_le_bytes()); // mono
    buf.extend_from_slice(&sample_rate.to_le_bytes());
    buf.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());
    buf.resize(buf.len() + data_bytes as usize, 0);
    std::fs::write(path, buf).unwrap();
}

fn pad_duration(filters: &[vd_pipeline::ArgValue]) -> Option<f64> {
    filters.iter().find_map(|f| {
        let m = f.as_map()?;
        let t = m
            .get("type")
            .or_else(|| m.get("operation"))
            .and_then(vd_pipeline::ArgValue::as_string)?;
        if t != "pad-start" {
            return None;
        }
        match m.get("duration_sec")? {
            vd_pipeline::ArgValue::Number(n) => Some(*n),
            other => other.as_string()?.parse().ok(),
        }
    })
}

fn filter_types(filters: &[vd_pipeline::ArgValue]) -> Vec<String> {
    filters
        .iter()
        .filter_map(|f| {
            f.as_map()
                .and_then(|m| m.get("type").or_else(|| m.get("operation")))
                .and_then(vd_pipeline::ArgValue::as_string)
        })
        .collect()
}

#[test]
fn longest_alignment_pads_shorter_track() {
    if std::process::Command::new("ffprobe")
        .arg("-version")
        .output()
        .map(|o| !o.status.success())
        .unwrap_or(true)
    {
        eprintln!("skip longest_alignment_pads_shorter_track: ffprobe missing");
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let long_p = dir.path().join("long.wav");
    let short_p = dir.path().join("short.wav");
    write_wav(&long_p, 4.0, 16_000);
    write_wav(&short_p, 1.0, 16_000);

    let req = MeetingRequest {
        working_dir: Some(dir.path().to_path_buf()),
        inputs: vec![
            src(
                InputRole::Participant,
                long_p.to_str().unwrap(),
                Some("long"),
            ),
            src(
                InputRole::Participant,
                short_p.to_str().unwrap(),
                Some("short"),
            ),
        ],
        meeting: MeetingModel {
            diarization: DiarizationPolicy {
                enabled: DiarizationEnabled::False,
            },
            alignment: Default::default(), // mode: longest
            ..Default::default()
        },
        output: Default::default(),
    };

    let job = plan_job(&req, &BuildOptions::default()).unwrap();
    let leaves = job.leaf_steps();

    let short_prep = leaves
        .iter()
        .find(|s| s.id.as_deref() == Some("short.prepared"))
        .expect("short track should preprocess with pad-start");
    assert_eq!(
        short_prep
            .options
            .get("provider")
            .and_then(vd_pipeline::ArgValue::as_string)
            .as_deref(),
        Some("ffmpeg")
    );
    let filters = short_prep
        .options
        .get("filters")
        .and_then(vd_pipeline::ArgValue::as_list)
        .expect("filters");
    let pad = pad_duration(filters).expect("pad-start filter");
    assert!((pad - 3.0).abs() < 0.15, "expected ~3s pad, got {pad}");

    // Longest track needs no pad (no preprocess unless other reasons).
    assert!(
        !leaves
            .iter()
            .any(|s| s.id.as_deref() == Some("long.prepared")),
        "longest track should not get a pad preprocess"
    );

    // Meeting preprocess must not use trim-silence (uniform TimeMap cannot
    // represent silenceremove). Pad sits before normalize.
    let types = filter_types(filters);
    assert!(
        !types.iter().any(|t| t == "trim-silence"),
        "meeting preprocess must omit trim-silence: {types:?}"
    );
    let pad_i = types.iter().position(|t| t == "pad-start");
    let norm_i = types.iter().position(|t| t == "normalize");
    assert!(
        matches!((pad_i, norm_i), (Some(p), Some(n)) if p < n),
        "pad-start should precede normalize: {types:?}"
    );

    resolve_job(job).expect("planned Job must resolve");
}
