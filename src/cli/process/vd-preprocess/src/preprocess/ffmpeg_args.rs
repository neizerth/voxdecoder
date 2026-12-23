//! ffmpeg argv construction for preprocess operations.

use std::path::Path;

use super::filter::FilterSpec;
use super::PreprocessError;

pub(super) fn ffmpeg_args(
    filter: &FilterSpec,
    input: &Path,
    output: &Path,
) -> Result<Vec<String>, PreprocessError> {
    let mut args = vec!["-y".into(), "-i".into(), input.display().to_string()];
    apply_ffmpeg_operation(filter, &mut args)?;
    args.push(output.display().to_string());
    Ok(args)
}

fn apply_ffmpeg_operation(
    filter: &FilterSpec,
    args: &mut Vec<String>,
) -> Result<(), PreprocessError> {
    match filter.operation.as_str() {
        "extract-audio" => {
            args.extend([
                "-vn".into(),
                "-acodec".into(),
                "pcm_s16le".into(),
                "-f".into(),
                "wav".into(),
            ]);
        }
        "convert" => {}
        "resample" => {
            let rate = param_u32(filter, "rate").unwrap_or(16_000);
            args.extend(["-ar".into(), rate.to_string()]);
        }
        "mono" => args.extend(["-ac".into(), "1".into()]),
        "stereo" => args.extend(["-ac".into(), "2".into()]),
        "normalize" => args.extend(["-af".into(), "loudnorm".into()]),
        "denoise" | "enhance" => args.extend(["-af".into(), "afftdn".into()]),
        "highpass" => {
            let hz = param_u32(filter, "cutoff_hz").unwrap_or(80);
            args.extend(["-af".into(), format!("highpass=f={hz}")]);
        }
        "lowpass" => {
            let hz = param_u32(filter, "cutoff_hz").unwrap_or(8000);
            args.extend(["-af".into(), format!("lowpass=f={hz}")]);
        }
        "compressor" => args.extend(["-af".into(), "acompressor".into()]),
        "speed" => {
            let factor = param_f64(filter, "factor").unwrap_or(1.0);
            args.extend(["-af".into(), atempo_filtergraph(factor)?]);
        }
        "trim-silence" => {
            let min_d = param_str(filter, "min_duration").unwrap_or_else(|| "0.5".into());
            args.extend([
                "-af".into(),
                format!("silenceremove=start_periods=1:start_silence={min_d}:stop_periods=1:stop_silence={min_d}"),
            ]);
        }
        "trim" => apply_trim(filter, args),
        "pad-start" => apply_pad_start(filter, args)?,
        "pad-end" => apply_pad_end(filter, args)?,
        "chunk" => {
            return Err(PreprocessError::Usage(
                "chunk is reserved (multi-output); not implemented yet".into(),
            ));
        }
        "split-channels" | "merge-channels" => {
            return Err(PreprocessError::Usage(format!(
                "{} not implemented in ffmpeg backend yet",
                filter.operation
            )));
        }
        other => {
            return Err(PreprocessError::Usage(format!(
                "ffmpeg does not support operation: {other}"
            )));
        }
    }
    Ok(())
}

fn apply_trim(filter: &FilterSpec, args: &mut Vec<String>) {
    if let Some(ss) = param_str(filter, "from").or_else(|| param_str(filter, "start")) {
        args.extend(["-ss".into(), ss]);
    }
    if let Some(to) = param_str(filter, "to").or_else(|| param_str(filter, "end")) {
        args.extend(["-to".into(), to]);
    }
}

fn pad_duration(filter: &FilterSpec, op: &str) -> Result<f64, PreprocessError> {
    let sec = param_f64(filter, "duration_sec")
        .ok_or_else(|| PreprocessError::Usage(format!("{op} requires duration_sec")))?;
    if !sec.is_finite() || sec < 0.0 {
        return Err(PreprocessError::Usage(format!(
            "{op} duration_sec must be >= 0 (got {sec})"
        )));
    }
    Ok(sec)
}

fn apply_pad_start(filter: &FilterSpec, args: &mut Vec<String>) -> Result<(), PreprocessError> {
    let sec = pad_duration(filter, "pad-start")?;
    let ms = (sec * 1000.0).round().max(0.0) as u64;
    args.extend(["-af".into(), format!("adelay=delays={ms}:all=1")]);
    Ok(())
}

fn apply_pad_end(filter: &FilterSpec, args: &mut Vec<String>) -> Result<(), PreprocessError> {
    let sec = pad_duration(filter, "pad-end")?;
    args.extend(["-af".into(), format!("apad=pad_dur={sec}")]);
    Ok(())
}

/// ffmpeg `atempo` accepts ~0.5..=2.0 per stage; chain stages for 0.25..=4.0.
pub(super) fn atempo_filtergraph(factor: f64) -> Result<String, PreprocessError> {
    const MIN: f64 = 0.25;
    const MAX: f64 = 4.0;
    const STAGE_MIN: f64 = 0.5;
    const STAGE_MAX: f64 = 2.0;

    if !factor.is_finite() || !(MIN..=MAX).contains(&factor) {
        return Err(PreprocessError::Usage(format!(
            "speed factor must be between {MIN} and {MAX} (got {factor})"
        )));
    }
    if (factor - 1.0).abs() < 1e-9 {
        return Ok("atempo=1.0".into());
    }

    let mut remaining = factor;
    let mut stages = Vec::new();
    for _ in 0..32 {
        if remaining <= STAGE_MAX + 1e-9 {
            break;
        }
        stages.push(STAGE_MAX);
        remaining /= STAGE_MAX;
    }
    for _ in 0..32 {
        if remaining >= STAGE_MIN - 1e-9 {
            break;
        }
        stages.push(STAGE_MIN);
        remaining /= STAGE_MIN;
    }
    stages.push(remaining);

    Ok(stages
        .into_iter()
        .map(|s| format!("atempo={s}"))
        .collect::<Vec<_>>()
        .join(","))
}

fn param_str(filter: &FilterSpec, key: &str) -> Option<String> {
    filter.params.get(key).and_then(|v| match v {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        _ => None,
    })
}

fn param_u32(filter: &FilterSpec, key: &str) -> Option<u32> {
    filter.params.get(key).and_then(|v| match v {
        serde_json::Value::Number(n) => n.as_u64().map(|u| u as u32),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    })
}

fn param_f64(filter: &FilterSpec, key: &str) -> Option<f64> {
    filter.params.get(key).and_then(|v| match v {
        serde_json::Value::Number(n) => n.as_f64(),
        serde_json::Value::String(s) => s.parse().ok(),
        _ => None,
    })
}
