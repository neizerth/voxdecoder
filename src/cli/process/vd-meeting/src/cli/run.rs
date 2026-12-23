//! `vd-meeting run` / `plan`.

use std::path::PathBuf;

use super::run_assemble::assemble_request;
use super::{CliError, ProgressMode};
use crate::config;
use crate::model::{BuildOptions, DiarizationEnabled, InputSource, MeetingRequest};
use crate::paths;
use crate::planner::{require_paths, MeetingPlanner};
use crate::status;

#[derive(Debug, Clone)]
pub struct RunArgs {
    pub meeting_file: Option<PathBuf>,
    pub inputs: Vec<String>,
    pub context: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub working_dir: Option<PathBuf>,
    pub asr: Option<String>,
    pub model: Option<String>,
    pub device: Option<String>,
    pub speed: Option<f64>,
    pub overwrite: bool,
    pub max_parallel: Option<u32>,
    pub continue_on_error: bool,
    pub dry_run: bool,
    pub json: bool,
    pub progress: Option<ProgressMode>,
    pub quiet: bool,
    /// True if interactive mode is requested (explicit --interactive or auto-detected TTY)
    pub interactive: bool,
}

impl RunArgs {
    fn effective_progress(&self, file: Option<&str>) -> ProgressMode {
        if self.quiet {
            return ProgressMode::None;
        }
        if let Some(p) = self.progress {
            return p;
        }
        file.and_then(ProgressMode::parse)
            .unwrap_or(ProgressMode::Text)
    }
}

pub fn execute(args: RunArgs) -> Result<(), CliError> {
    let file_cfg = config::load(&paths::config_path()).map_err(CliError::usage)?;
    let (mut request, file_build) = assemble_request(&args)?;

    // Interactive wizard: classify files, confirm with user
    if args.interactive && !args.dry_run {
        let wd = request.working_dir.as_deref();
        let (wizard_inputs, wizard_context) =
            crate::interactive::show_wizard(wd).map_err(CliError::usage)?;
        if !wizard_inputs.is_empty() {
            request.inputs.extend(wizard_inputs);
        }
        if let Some(ctx) = wizard_context {
            if request
                .inputs
                .iter()
                .all(|i| i.role != crate::model::InputRole::Context)
            {
                request.inputs.push(InputSource {
                    role: crate::model::InputRole::Context,
                    path: ctx,
                    url: None,
                    participant: None,
                    purposes: Vec::new(),
                    subtitles: None,
                    provider: None,
                });
            }
        }
    }
    apply_config_defaults(&mut request, &file_cfg);

    let mut options = file_build.unwrap_or_default();
    merge_build_options(&mut options, &args, &file_cfg);

    let progress = status::start(args.effective_progress(file_cfg.progress.as_deref()));
    status::emit_phase(&progress, "collecting", 10);
    status::emit_phase(&progress, "normalizing", 30);

    let planned = MeetingPlanner::plan(&request, &options)
        .map_err(|e| CliError::with_code(e.exit_code(), e.to_string()))?;

    if !args.dry_run {
        require_paths(&planned.resolved)
            .map_err(|e| CliError::with_code(e.exit_code(), e.to_string()))?;
    }

    status::emit_phase(&progress, "planning", 60);
    let job = planned.job;

    if args.dry_run {
        print_job(&job, args.json)?;
        return Ok(());
    }

    status::emit_phase(&progress, "submitting", 80);
    let out = crate::planner::submit_job(job, ProgressMode::None)
        .map_err(|e| CliError::with_code(e.exit_code(), e.to_string()))?;
    println!("output: {}", out.display());
    Ok(())
}

fn print_job(job: &vd_pipeline::Job, json: bool) -> Result<(), CliError> {
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(job).map_err(|e| CliError::with_code(1, e.to_string()))?
        );
    } else {
        println!(
            "{}",
            serde_yaml::to_string(job).map_err(|e| CliError::with_code(1, e.to_string()))?
        );
    }
    Ok(())
}

fn apply_config_defaults(request: &mut MeetingRequest, cfg: &config::FileConfig) {
    if request.meeting.diarization.enabled == DiarizationEnabled::Auto {
        if let Some(s) = &cfg.diarization_enabled {
            if let Some(v) = DiarizationEnabled::parse(s) {
                request.meeting.diarization.enabled = v;
            }
        }
    }
    if let Some(s) = &cfg.alignment_mode {
        if let Some(m) = crate::model::AlignmentMode::parse(s) {
            if request.meeting.alignment.mode == crate::model::AlignmentMode::Longest {
                request.meeting.alignment.mode = m;
            }
        }
    }
}

fn merge_build_options(options: &mut BuildOptions, args: &RunArgs, cfg: &config::FileConfig) {
    if let Some(asr) = args.asr.clone().or_else(|| cfg.asr.clone()) {
        options.transcribe.engine = Some(asr);
    }
    if let Some(m) = &args.model {
        options.transcribe.model = Some(m.clone());
    }
    if let Some(d) = &args.device {
        options.transcribe.device = Some(d.clone());
    }
    if let Some(s) = args.speed {
        options.transcribe.speed = Some(s);
    }
    if args.overwrite {
        options.transcribe.overwrite = true;
    }
    if let Some(n) = args.max_parallel.or(cfg.max_parallel) {
        options.executor.max_parallel = Some(n);
    }
    if args.continue_on_error {
        options.executor.continue_on_error = true;
    }
}
