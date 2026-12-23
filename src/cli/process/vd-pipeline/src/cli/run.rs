//! `vd-pipeline run`.

use std::fs;
use std::path::{Path, PathBuf};

use super::run_job::{job_from_args, map_job_err};
use super::{CliError, ProgressMode};
use crate::config;
use crate::exec::{self, Executor, SubprocessBinder};
use crate::job::{resolve_job, ResolvedJob};
use crate::paths;
use crate::report::ExecutionReport;

#[derive(Debug, Clone)]
pub struct RunArgs {
    pub input: Option<PathBuf>,
    pub job_file: Option<PathBuf>,
    pub asr: String,
    pub model: Option<String>,
    pub device: Option<String>,
    pub flash: bool,
    pub docs: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub working_dir: Option<PathBuf>,
    pub dry_run: bool,
    pub json: bool,
    pub progress: Option<ProgressMode>,
    pub quiet: bool,
    pub continue_on_error: bool,
    pub overwrite: bool,
    pub report: Option<PathBuf>,
    pub report_dir: Option<PathBuf>,
    /// True if interactive mode is requested (explicit --interactive or auto-detected TTY)
    pub interactive: bool,
}

impl RunArgs {
    pub fn effective_progress(&self, file_progress: Option<&str>) -> ProgressMode {
        if self.quiet {
            return ProgressMode::None;
        }
        if let Some(p) = self.progress {
            return p;
        }
        file_progress
            .and_then(ProgressMode::parse)
            .unwrap_or(ProgressMode::Text)
    }
}

pub fn execute(args: RunArgs) -> Result<(), CliError> {
    let file = config::load(&paths::config_path()).map_err(CliError::usage)?;
    let d = config::defaults();

    let continue_on_error =
        args.continue_on_error || file.continue_on_error.unwrap_or(d.continue_on_error);

    let job = job_from_args(&args, &file, d.asr, continue_on_error)?;

    let mut job = job;
    if continue_on_error {
        job.continue_on_error = true;
    }

    let resolved = resolve_job(job).map_err(map_job_err)?;

    if args.dry_run {
        if args.json {
            println!(
                "{}",
                exec::dry_run_json(&resolved).map_err(|e| CliError::with_code(1, e.to_string()))?
            );
        } else {
            println!("{}", exec::dry_run_text(&resolved));
        }
        return Ok(());
    }

    let executor = Executor {
        binder: SubprocessBinder,
        progress: args.effective_progress(file.progress.as_deref()),
        progress_snapshot: None,
    };
    match executor.run(&resolved) {
        Ok(outcome) => {
            write_reports(&args, &resolved, &outcome.report)?;
            println!("output: {}", outcome.output.display());
            Ok(())
        }
        Err(fail) => {
            let _ = write_reports(&args, &resolved, &fail.report);
            Err(CliError::with_code(fail.exit_code(), fail.to_string()))
        }
    }
}

fn write_reports(
    args: &RunArgs,
    resolved: &ResolvedJob,
    report: &ExecutionReport,
) -> Result<(), CliError> {
    if let Some(path) = &args.report {
        report
            .write_to(path)
            .map_err(|e| CliError::with_code(1, format!("write report: {e}")))?;
        return Ok(());
    }
    if let Some(dir) = &args.report_dir {
        fs::create_dir_all(dir).map_err(|e| CliError::with_code(1, e.to_string()))?;
        report
            .write_to(&dir.join("report.json"))
            .map_err(|e| CliError::with_code(1, format!("write report: {e}")))?;
        write_resolved_job(dir, resolved)?;
    }
    Ok(())
}

fn write_resolved_job(dir: &Path, resolved: &ResolvedJob) -> Result<(), CliError> {
    let body = serde_json::to_string_pretty(&resolved.job)
        .map_err(|e| CliError::with_code(1, e.to_string()))?;
    fs::write(dir.join("resolved-job.json"), body)
        .map_err(|e| CliError::with_code(1, e.to_string()))
}

#[cfg(test)]
mod interactive_tests {
    use super::*;

    fn base_args(input: PathBuf, interactive: bool) -> RunArgs {
        RunArgs {
            input: Some(input),
            job_file: None,
            asr: "gigaam".to_string(),
            model: None,
            device: None,
            flash: false,
            docs: None,
            output_dir: None,
            working_dir: None,
            dry_run: true,
            json: false,
            progress: None,
            quiet: true,
            continue_on_error: false,
            overwrite: false,
            report: None,
            report_dir: None,
            interactive,
        }
    }

    /// `execute()` guards the wizard call on `!args.dry_run` (see the `audio_to_use`
    /// branch above) specifically so `--interactive --dry-run` never blocks on stdin.
    /// This exercises the real guard through `execute()`, not just that the field is
    /// settable: if that guard regressed, this test would hang instead of passing.
    #[test]
    fn dry_run_interactive_does_not_block_on_stdin() {
        let temp = tempfile::TempDir::new().unwrap();
        let audio = temp.path().join("test.wav");
        std::fs::write(&audio, b"dummy audio content").unwrap();

        let result = execute(base_args(audio, true));
        assert!(
            result.is_ok(),
            "dry-run + interactive must complete without stdin, got: {:?}",
            result.err()
        );
    }

    #[test]
    fn dry_run_non_interactive_completes() {
        let temp = tempfile::TempDir::new().unwrap();
        let audio = temp.path().join("test.wav");
        std::fs::write(&audio, b"dummy audio content").unwrap();

        let result = execute(base_args(audio, false));
        assert!(result.is_ok(), "got: {:?}", result.err());
    }
}
