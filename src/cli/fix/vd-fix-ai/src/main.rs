//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).

use clap::Parser;
use vd_fix_ai::cli::Cli;
use vd_fix_ai::run::{run, RunRequest};
use vd_fix_ai::{OllamaClient, Strategy};
use vd_progress::{Progress, ProgressEvent, ProgressMode};

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();

    let strategies: Vec<Strategy> = cli
        .strategy
        .iter()
        .filter_map(|s| Strategy::parse(s))
        .collect();

    let host = cli
        .host
        .clone()
        .unwrap_or_else(|| OllamaClient::default_host().to_string());

    if cli.dry_run {
        let plan = serde_json::json!({
            "input": cli.input.display().to_string(),
            "output": cli.output.as_ref().map(|p| p.display().to_string())
                .unwrap_or_else(|| vd_fix_ai::run::default_output_path(&cli.input).display().to_string()),
            "strategies": cli.strategy,
            "model": cli.model,
            "host": host,
            "overwrite": cli.overwrite,
        });
        if cli.json {
            println!("{}", serde_json::to_string_pretty(&plan).unwrap());
        } else {
            println!(
                "Input: {}\nOutput: {}\nStrategies: {}\nModel: {}\nHost: {}\nOverwrite: {}",
                plan["input"], plan["output"], plan["strategies"], plan["model"], plan["host"],
                plan["overwrite"]
            );
        }
        return std::process::ExitCode::SUCCESS;
    }

    let progress_mode = if cli.quiet { ProgressMode::None } else { ProgressMode::Text };
    let progress = Progress::new(progress_mode);
    let input_s = cli.input.display().to_string();
    progress.emit(&ProgressEvent::Start {
        input: Some(&input_s),
        output: None,
        artifact_type: None,
        language: Some(&cli.language),
        model: Some(&cli.model),
        device: None,
        path: None,
    });

    let req = RunRequest {
        input: cli.input.clone(),
        output: cli.output.clone(),
        overwrite: cli.overwrite,
        strategies,
        model: cli.model.clone(),
        host,
        quiet: cli.quiet,
    };

    match run(&req) {
        Ok(outcome) => {
            let output_s = outcome.output_path.display().to_string();
            progress.emit(&ProgressEvent::Done {
                output: Some(&output_s),
                model: Some(&cli.model),
                path: None,
                duration_sec: None,
                char_count: Some(outcome.char_count),
            });
            std::process::ExitCode::SUCCESS
        }
        Err(err) => {
            progress.emit(&ProgressEvent::Error {
                code: "vd_fix_ai_failed",
                message: &err.to_string(),
            });
            eprintln!("error: {err}");
            std::process::ExitCode::from(err.exit_code())
        }
    }
}
