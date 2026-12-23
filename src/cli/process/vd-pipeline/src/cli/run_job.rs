//! Job construction and interactive audio confirm for `vd-pipeline run`.

use std::path::{Path, PathBuf};

use super::RunArgs;
use crate::cli::CliError;
use crate::config;
use crate::job::{default_job, load_job_file, DefaultJobArgs, JobError, TranscribeEngine};

pub(super) fn job_from_args(
    args: &RunArgs,
    file: &config::FileConfig,
    default_asr: &str,
    continue_on_error: bool,
) -> Result<crate::job::Job, CliError> {
    if let Some(path) = &args.job_file {
        if !path.exists() {
            return Err(CliError::with_code(
                3,
                format!("job file missing: {}", path.display()),
            ));
        }
        return load_job_file(path).map_err(map_job_err);
    }

    let audio = args
        .input
        .clone()
        .ok_or_else(|| CliError::with_code(3, "missing -i / --input".to_string()))?;
    if !audio.exists() {
        return Err(CliError::with_code(
            3,
            format!("input missing: {}", audio.display()),
        ));
    }

    let audio_to_use = if args.interactive && !args.dry_run {
        classify_and_confirm_audio(&audio)?
    } else {
        audio
    };
    let asr = if args.asr == default_asr {
        file.asr.clone().unwrap_or_else(|| default_asr.to_string())
    } else {
        args.asr.clone()
    };
    let engine = TranscribeEngine::parse(&asr)
        .ok_or_else(|| CliError::usage(format!("invalid --asr: {}", args.asr)))?;
    Ok(default_job(&DefaultJobArgs {
        audio: audio_to_use,
        engine,
        model: args.model.clone(),
        device: args.device.clone(),
        flash: args.flash,
        speed: None,
        docs: args.docs.clone(),
        output_dir: args.output_dir.clone(),
        working_dir: args.working_dir.clone(),
        continue_on_error,
        overwrite: args.overwrite,
        ai_clean: None,
        ai_clean_enabled: true,
        cloud_postprocess: false,
        raw_copy_enabled: true,
    }))
}

pub(super) fn map_job_err(e: JobError) -> CliError {
    CliError::with_code(e.exit_code(), e.to_string())
}

/// Classify single audio file and show confirm menu to user.
pub fn classify_and_confirm_audio(audio: &Path) -> Result<PathBuf, CliError> {
    use std::io::{BufRead, Write};

    let classified = vd_classify::classify_inputs(&[audio.to_path_buf()]);
    if classified.is_empty() {
        return Ok(audio.to_path_buf());
    }

    let c = &classified[0];
    let gender_str = c
        .gender
        .map_or_else(|| "?".to_string(), |g| format!("{g:?}"));

    eprintln!("Detected: {:?} {} [{}]", c.role, c.name, gender_str);

    eprint!("Proceed? (y/N): ");
    std::io::stderr().flush().ok();

    let stdin = std::io::stdin();
    let mut buf = String::new();
    stdin
        .lock()
        .read_line(&mut buf)
        .map_err(|e| CliError::usage(format!("read stdin: {e}")))?;

    if !buf.trim().eq_ignore_ascii_case("y") {
        return Err(CliError::usage("audio confirmation aborted"));
    }

    Ok(audio.to_path_buf())
}
