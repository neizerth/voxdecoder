//! `vd-fix-ai` — optional generative style-polish pass (ADR 0020 Tier 2).

use clap::Parser;
use vd_fix_ai::cli::Cli;
use vd_fix_ai::run::{run, Backend, RunRequest};
use vd_fix_ai::{AnthropicClient, GigaChatClient, OllamaClient, OpenAiClient, Strategy};
use vd_progress::{Progress, ProgressEvent, ProgressMode};
use vd_providers::{
    canonicalize_fix_ai_backend, load_providers, resolve_fix_ai_backend_from,
    DEFAULT_FIX_AI_BACKEND,
};

const DEFAULT_OPENAI_MODEL: &str = "gpt-4o";
const DEFAULT_GIGACHAT_MODEL: &str = "GigaChat";
const DEFAULT_ANTHROPIC_MODEL: &str = "claude-3-5-sonnet-latest";
const DEFAULT_OLLAMA_MODEL: &str = "hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M";

fn hardcoded_model_for(backend: &str) -> &'static str {
    match backend {
        "ollama" => DEFAULT_OLLAMA_MODEL,
        "gigachat" => DEFAULT_GIGACHAT_MODEL,
        "anthropic" => DEFAULT_ANTHROPIC_MODEL,
        _ => DEFAULT_OPENAI_MODEL,
    }
}

fn resolve_backend(cli_backend: Option<&str>, working_dir: Option<&std::path::Path>) -> String {
    if let Some(raw) = cli_backend {
        return canonicalize_fix_ai_backend(raw).to_string();
    }
    load_providers(working_dir).map_or_else(
        |_| DEFAULT_FIX_AI_BACKEND.to_string(),
        |file| resolve_fix_ai_backend_from(&file),
    )
}

fn resolve_model(
    cli_model: Option<&str>,
    backend: &str,
    working_dir: Option<&std::path::Path>,
) -> String {
    if let Some(m) = cli_model {
        return m.to_string();
    }
    if let Ok(file) = load_providers(working_dir) {
        if let Some(m) = file
            .providers
            .get(backend)
            .and_then(|c| c.model.as_deref())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            return m.to_string();
        }
    }
    hardcoded_model_for(backend).to_string()
}

fn main() -> std::process::ExitCode {
    let cli = Cli::parse();

    let strategies: Vec<Strategy> = cli
        .strategy
        .iter()
        .filter_map(|s| Strategy::parse(s))
        .collect();

    let working_dir = cli
        .working_dir
        .clone()
        .or_else(|| cli.input.parent().map(std::path::Path::to_path_buf));
    let backend_name = resolve_backend(cli.backend.as_deref(), working_dir.as_deref());
    let model = resolve_model(cli.model.as_deref(), &backend_name, working_dir.as_deref());
    let host = cli.host.clone().unwrap_or_else(|| {
        OllamaClient::from_config(working_dir.as_deref())
            .host()
            .to_string()
    });

    if cli.dry_run {
        return print_dry_run(&cli, &backend_name, &model, &host);
    }

    if !cli.input.is_file() {
        let err = vd_fix_ai::run::RunError::MissingInput(cli.input);
        eprintln!("error: {err}");
        return std::process::ExitCode::from(err.exit_code());
    }

    let backend = match build_backend(&backend_name, &cli, &host, working_dir.as_deref()) {
        Ok(backend) => backend,
        Err(code) => return code,
    };

    let progress_mode = if cli.quiet {
        ProgressMode::None
    } else {
        ProgressMode::Text
    };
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

fn print_dry_run(cli: &Cli, backend_name: &str, model: &str, host: &str) -> std::process::ExitCode {
    let plan = serde_json::json!({
        "input": cli.input.display().to_string(),
        "output": cli.output.as_ref().map(|p| p.display().to_string())
            .unwrap_or_else(|| vd_fix_ai::run::default_output_path(&cli.input).display().to_string()),
        "strategies": cli.strategy,
        "backend": backend_name,
        "model": model,
        "host": if backend_name == "ollama" { Some(host.to_string()) } else { None },
        "overwrite": cli.overwrite,
    });
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&plan).unwrap_or_default()
        );
    } else {
        println!(
            "Input: {}\nOutput: {}\nStrategies: {}\nBackend: {}\nModel: {}\nOverwrite: {}",
            plan["input"],
            plan["output"],
            plan["strategies"],
            plan["backend"],
            plan["model"],
            plan["overwrite"]
        );
    }
    std::process::ExitCode::SUCCESS
}

fn build_backend(
    backend_name: &str,
    cli: &Cli,
    host: &str,
    working_dir: Option<&std::path::Path>,
) -> Result<Backend, std::process::ExitCode> {
    match backend_name {
        "ollama" => {
            if cli.host.is_some() {
                Ok(Backend::Ollama(OllamaClient::new(host.to_string())))
            } else {
                Ok(Backend::Ollama(OllamaClient::from_config(working_dir)))
            }
        }
        "gigachat" => GigaChatClient::from_config(working_dir)
            .map(Backend::GigaChat)
            .map_err(|err| {
                eprintln!("error: {err}");
                std::process::ExitCode::from(4)
            }),
        "anthropic" => AnthropicClient::from_config(working_dir)
            .map(Backend::Anthropic)
            .map_err(|err| {
                eprintln!("error: {err}");
                std::process::ExitCode::from(4)
            }),
        _ => OpenAiClient::from_config(working_dir)
            .map(Backend::OpenAi)
            .map_err(|err| {
                eprintln!("error: {err}");
                std::process::ExitCode::from(4)
            }),
    }
}
