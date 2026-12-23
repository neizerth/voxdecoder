//! `vd-postprocess cloud` — ADR 0022 prompt-file-driven cloud postprocess.

use super::{CliError, CloudArgs};
use crate::cloud::{run_cloud_postprocess, CloudRunOutcome};
use crate::postprocess::PostprocessError;

fn exit_code_for(err: &PostprocessError) -> u8 {
    match err {
        PostprocessError::Usage(_) => 2,
        PostprocessError::NotFound(_) => 3,
        PostprocessError::Unavailable(_) | PostprocessError::Other(_) => 1,
    }
}

pub fn execute(args: CloudArgs) -> Result<(), CliError> {
    let prompts_dir = args.prompts.clone().unwrap_or_else(|| {
        args.input
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."))
            .join("prompts")
    });

    let outcome = run_cloud_postprocess(&args.input, &prompts_dir, args.working_dir.as_deref())
        .map_err(|e| CliError::with_code(exit_code_for(&e), e.to_string()))?;

    if args.json {
        let v = serde_json::json!({
            "chain_output": outcome.chain_output,
            "parallel_outputs": outcome.parallel_outputs,
        });
        println!("{}", serde_json::to_string_pretty(&v).unwrap_or_default());
    } else if !args.quiet {
        print_summary(&outcome);
    }
    Ok(())
}

fn print_summary(outcome: &CloudRunOutcome) {
    if outcome.chain_output.is_none() && outcome.parallel_outputs.is_empty() {
        println!("no prompt files found — nothing to do");
        return;
    }
    if let Some(p) = &outcome.chain_output {
        println!("chain: {}", p.display());
    }
    for p in &outcome.parallel_outputs {
        println!("parallel: {}", p.display());
    }
}
