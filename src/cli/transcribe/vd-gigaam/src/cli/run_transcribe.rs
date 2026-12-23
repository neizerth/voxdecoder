//! Model load and transcription for `vd-gigaam run`.

use super::CliError;
use crate::config::resolve::{self, Device};
use crate::gigaam::config::{GigaLoadOptions, TranscribeOptions};
use crate::gigaam::model::{GigaModel, ModelError, Transcript};
use crate::output::writer;
use crate::progress::{Progress, ProgressEvent};

pub(super) fn transcribe_resolved(
    resolved: &resolve::ResolvedRun,
    progress: &Progress,
) -> Result<(), CliError> {
    progress.emit(&ProgressEvent::Start {
        input: Some(resolved.input.to_str().unwrap_or("")),
        output: Some(resolved.plan.output.to_str().unwrap_or("")),
        artifact_type: None,
        language: None,
        model: Some(&resolved.plan.model),
        device: Some(resolved.plan.device.as_str()),
        path: None,
    });

    let samples = crate::audio::load_pcm16k_mono(&resolved.input)
        .map_err(|e| CliError::with_code(1, e.to_string()))?;
    let transcript = load_and_transcribe(resolved, progress, &samples)?;
    writer::write_outputs(
        &resolved.plan.output,
        resolved.plan.segments.as_deref(),
        resolved.format,
        &transcript,
    )
    .map_err(|e| CliError::with_code(1, e.to_string()))?;

    progress.emit(&ProgressEvent::Done {
        output: Some(resolved.plan.output.to_str().unwrap_or("")),
        model: None,
        path: None,
        duration_sec: None,
        char_count: Some(transcript.text.chars().count()),
    });
    Ok(())
}

fn load_and_transcribe(
    resolved: &resolve::ResolvedRun,
    progress: &Progress,
    samples: &[f32],
) -> Result<Transcript, CliError> {
    let load_opts = |device: Device| GigaLoadOptions {
        model: resolved.plan.model.clone(),
        device,
        fp16_encoder: resolved.plan.fp16_encoder,
        flash: resolved.plan.flash,
        download_root: resolved.plan.download_root.clone(),
    };
    let tx_opts = TranscribeOptions {
        word_timestamps: resolved.plan.word_timestamps,
    };
    let allow_cpu_fallback = resolved.plan.device != Device::Cpu;
    progress.emit(&ProgressEvent::phase("loading_model", 5));
    let mut model = match GigaModel::load(load_opts(resolved.plan.device)) {
        Ok(m) => m,
        Err(err)
            if allow_cpu_fallback
                && crate::metal_fallback::is_metal_resource_error(&err.to_string()) =>
        {
            eprintln!("warning: Metal GPU resource failed ({err}); retrying on CPU");
            progress.emit(&ProgressEvent::phase("loading_model", 5));
            GigaModel::load(load_opts(Device::Cpu)).map_err(map_model_err)?
        }
        Err(err) => return Err(map_model_err(err)),
    };

    let emit_chunk = |done: u32, total: u32| {
        let pct = done
            .saturating_mul(85)
            .checked_div(total)
            .map_or(55, |scaled| 10 + scaled.min(85) as u8);
        progress.emit(&ProgressEvent::phase_segment(
            "transcribing",
            pct,
            done,
            total,
        ));
    };

    progress.emit(&ProgressEvent::phase_segment("transcribing", 10, 0, 1));
    match model.transcribe_with_progress(samples, tx_opts.clone(), &emit_chunk) {
        Ok(t) => Ok(t),
        Err(err)
            if allow_cpu_fallback
                && crate::metal_fallback::is_metal_resource_error(&err.to_string()) =>
        {
            eprintln!("warning: Metal GPU resource failed ({err}); retrying on CPU");
            drop(model);
            progress.emit(&ProgressEvent::phase("loading_model", 5));
            model = GigaModel::load(load_opts(Device::Cpu)).map_err(map_model_err)?;
            progress.emit(&ProgressEvent::phase_segment("transcribing", 10, 0, 1));
            model
                .transcribe_with_progress(samples, tx_opts, emit_chunk)
                .map_err(map_model_err)
        }
        Err(err) => Err(map_model_err(err)),
    }
}

fn map_model_err(err: ModelError) -> CliError {
    match &err {
        ModelError::Weights(_) | ModelError::Load(_) => CliError::with_code(4, err.to_string()),
        ModelError::Transcribe(_) => CliError::with_code(1, err.to_string()),
    }
}
