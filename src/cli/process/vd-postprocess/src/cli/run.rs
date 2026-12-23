//! `vd-postprocess run`.

use std::path::PathBuf;
use std::time::Instant;

use super::run_helpers::{build_request, print_outputs, print_plan};
use super::{CliError, ProgressMode};
use crate::config;
use crate::paths;
use crate::postprocess;
use crate::status;

#[derive(Debug, Clone)]
pub struct RunArgs {
    pub inputs: Vec<String>,
    pub input_file: Option<PathBuf>,
    pub recipes: Vec<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub runner: Option<String>,
    pub model: Option<String>,
    pub vars: Vec<String>,
    pub dry_run: bool,
    pub json: bool,
    pub progress: Option<ProgressMode>,
    pub quiet: bool,
    pub overwrite: bool,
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
    let (req, runner_type, model) = build_request(&args, &file_cfg)?;

    let progress = status::start(args.effective_progress(file_cfg.progress.as_deref()));
    let runner_label = if runner_type.is_empty() {
        model.as_deref().unwrap_or("recipe-graph")
    } else {
        runner_type.as_str()
    };
    status::emit_start(&progress, req.recipes.len(), Some(runner_label));
    status::emit_phase(&progress, "planning", 10);

    if args.dry_run {
        return print_plan(&req, args.json, &progress);
    }

    let started = Instant::now();
    let result = postprocess::execute_with_progress(
        &req,
        Some(&|index, total, _node| {
            let pct = (70usize)
                .checked_mul(index + 1)
                .and_then(|n| n.checked_div(total))
                .map(|n| 20 + n)
                .and_then(|n| u8::try_from(n).ok())
                .unwrap_or(50)
                .min(90);
            status::emit_node(
                &progress,
                "executing",
                pct,
                u32::try_from(index + 1).unwrap_or(1),
                u32::try_from(total).unwrap_or(1),
            );
        }),
    )
    .map_err(|e| CliError::with_code(e.exit_code(), e.to_string()))?;

    let primary = result
        .results
        .first()
        .and_then(|r| r.outputs.first())
        .map(|o| o.path.as_path());
    status::emit_done(&progress, primary, started.elapsed().as_secs_f64());

    print_outputs(&result);
    Ok(())
}
