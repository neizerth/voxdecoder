//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).

use clap::Parser;
use vd_fix_ai::cli::Cli;
use vd_fix_ai::run::{run, Backend, RunRequest};
use vd_fix_ai::{GigaChatClient, OllamaClient, Strategy};
use vd_progress::{Progress, ProgressEvent, ProgressMode};

const DEFAULT_GIGACHAT_MODEL: &str = "GigaChat";
const DEFAULT_OLLAMA_MODEL: &str = "hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M";

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();

    let strategies: Vec<Strategy> = cli
        .strategy
        .iter()
        .filter_map(|s| Strategy::parse(s))
        .collect();

    let model = cli.model.clone().unwrap_or_else(|| {
        if cli.backend == "ollama" {
            DEFAULT_OLLAMA_MODEL.to_string()
        } else {
            DEFAULT_GIGACHAT_MODEL.to_string()
        }
    });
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
            "backend": cli.backend,
            "model": model,
            "host": if cli.backend == "ollama" { Some(host.clone()) } else { None },
            "overwrite": cli.overwrite,
        });
        if cli.json {
            println!("{}", serde_json::to_string_pretty(&plan).unwrap());
        } else {
            println!(
                "Input: {}\nOutput: {}\nStrategies: {}\nBackend: {}\nModel: {}\nOverwrite: {}",
                plan["input"], plan["output"], plan["strategies"], plan["backend"], plan["model"],
                plan["overwrite"]
            );
        }
        return std::process::ExitCode::SUCCESS;
    }

    if !cli.input.is_file() {
        let err = vd_fix_ai::run::RunError::MissingInput(cli.input.clone());
        eprintln!("error: {err}");
        return std::process::ExitCode::from(err.exit_code());
    }

    let working_dir = cli
        .working_dir
        .clone()
        .or_else(|| cli.input.parent().map(std::path::Path::to_path_buf));
    let backend = if cli.backend == "ollama" {
        Backend::Ollama(OllamaClient::new(host))
    } else {
        match GigaChatClient::from_config(working_dir.as_deref()) {
            Ok(client) => Backend::GigaChat(client),
            Err(err) => {
                eprintln!("error: {err}");
                return std::process::ExitCode::from(4);
            }
        }
    };

    let progress_mode = if cli.quiet { ProgressMode::None } else { ProgressMode::Text };
    let progress = Progress::from_env(progress_mode);
    let input_s = cli.input.display().to_string();
    progress.emit(&ProgressEvent::Start {
        input: Some(&input_s),
        output: None,
        artifact_type: None,
        language: Some(&cli.language),
        model: Some(&model),
        device: None,
        path: None,
    });

    let glossary = cli
        .materials
        .as_deref()
        .and_then(vd_fix_ai::materials::load_glossary);

    let req = RunRequest {
        input: cli.input.clone(),
        output: cli.output.clone(),
        overwrite: cli.overwrite,
        strategies,
        model: model.clone(),
        backend,
        glossary,
        quiet: cli.quiet,
    };

    match run(&req, &progress) {
        Ok(outcome) => {
            let output_s = outcome.output_path.display().to_string();
            progress.emit(&ProgressEvent::Done {
                output: Some(&output_s),
                model: Some(&model),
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
