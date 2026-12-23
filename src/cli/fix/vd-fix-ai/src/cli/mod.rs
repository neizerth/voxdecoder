//! CLI argument parsing for vd-fix-ai (ADR 0020 Tier 2 wire contract: same
//! shape as every other `fix-*` stage).

use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "vd-fix-ai")]
#[command(about = "Optional generative style-polish pass (ADR 0020 Tier 2) — on by default")]
#[command(after_help = "Examples:\n  \
vd-fix-ai -i meeting.md --strategy remove-fillers\n  \
vd-fix-ai -i meeting.md --strategy make-natural --strategy remove-fillers\n  \
vd-fix-ai -i meeting.md --strategy remove-fillers --backend gigachat\n  \
vd-fix-ai -i meeting.md --strategy remove-fillers --backend anthropic\n  \
vd-fix-ai -i meeting.md --strategy remove-fillers --backend ollama --model hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M\n\n\
Default backend: `vdctl config set fix-ai.backend openai|gigachat|anthropic|ollama`\n\
(or `--backend` / job `options.backend`). Hardcoded fallback: openai.")]
pub struct Cli {
    #[arg(short = 'i', long = "input", required = true)]
    pub input: PathBuf,
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,
    #[arg(long = "overwrite")]
    pub overwrite: bool,
    #[arg(short = 'l', long = "language", default_value = "ru")]
    pub language: String,
    /// At least one required (ADR 0011: "select at least one ... or Skip for
    /// none" — Skip means don't invoke this tool at all).
    #[arg(long = "strategy", required = true, value_parser = ["make-natural", "remove-fillers"])]
    pub strategy: Vec<String>,
    /// `openai` / `gigachat` / `anthropic` (alias `claude`) / `ollama`.
    /// When omitted, uses `fix_ai.backend` from `voxdecoder.config.json`
    /// (local over global), then hardcoded `openai`.
    #[arg(long = "backend", value_parser = ["openai", "gigachat", "anthropic", "claude", "ollama"])]
    pub backend: Option<String>,
    /// Model name/tag. Resolution: CLI `--model` >
    /// `providers.<backend>.model` (via `vdctl config set <backend>.model`) >
    /// hardcoded default (`gpt-4o` / `GigaChat` /
    /// `claude-3-5-sonnet-latest` /
    /// `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`).
    /// Other tunables (`temperature`, `timeout_secs`, `max_tokens`,
    /// `host`/`url`, `oauth_url`/`scope`, `num_ctx`/`num_predict`) live on
    /// the same provider entry — see `vdctl config set <provider>.<field>`.
    #[arg(long = "model")]
    pub model: Option<String>,
    /// Ollama host, e.g. `http://localhost:11434` (ignored for cloud backends).
    /// When omitted, uses `providers.ollama.url` or `ollama.host` from config.
    #[arg(long = "host")]
    pub host: Option<String>,
    /// Working directory for local `voxdecoder.config.json`.
    ///
    /// Cloud credential + fix-ai.backend resolution — ADR 0022's config
    /// layering. Defaults to the input's parent.
    #[arg(short = 'w', long = "working-dir")]
    pub working_dir: Option<PathBuf>,
    /// Project materials dir (`vd-assets` bundle: `terms.yml` + `md/` — ADR
    /// 0021 Named Contexts) — attached to the prompt as a reference glossary
    /// only when given and non-empty. Omit entirely when there is no context.
    #[arg(long = "materials", alias = "context")]
    pub materials: Option<PathBuf>,
    #[arg(long = "dry-run")]
    pub dry_run: bool,
    #[arg(long = "json")]
    pub json: bool,
    #[arg(short = 'q', long = "quiet")]
    pub quiet: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_at_least_one_strategy() {
        let err = Cli::try_parse_from(["vd-fix-ai", "-i", "x.md"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::MissingRequiredArgument);
    }

    #[test]
    fn rejects_unknown_strategy() {
        let err =
            Cli::try_parse_from(["vd-fix-ai", "-i", "x.md", "--strategy", "bogus"]).unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }

    #[test]
    fn accepts_repeated_strategy_flags() {
        let cli = Cli::try_parse_from([
            "vd-fix-ai",
            "-i",
            "x.md",
            "--strategy",
            "make-natural",
            "--strategy",
            "remove-fillers",
        ])
        .unwrap();
        assert_eq!(cli.strategy, vec!["make-natural", "remove-fillers"]);
    }

    #[test]
    fn backend_optional_when_omitted() {
        let cli =
            Cli::try_parse_from(["vd-fix-ai", "-i", "x.md", "--strategy", "make-natural"]).unwrap();
        assert_eq!(cli.backend, None);
        assert_eq!(cli.model, None);
        assert_eq!(cli.language, "ru");
        assert!(cli.host.is_none());
    }

    #[test]
    fn accepts_anthropic_and_claude_alias() {
        for name in ["anthropic", "claude"] {
            let cli = Cli::try_parse_from([
                "vd-fix-ai",
                "-i",
                "x.md",
                "--strategy",
                "make-natural",
                "--backend",
                name,
            ])
            .unwrap();
            assert_eq!(cli.backend.as_deref(), Some(name));
        }
    }

    #[test]
    fn accepts_gigachat_backend() {
        let cli = Cli::try_parse_from([
            "vd-fix-ai",
            "-i",
            "x.md",
            "--strategy",
            "make-natural",
            "--backend",
            "gigachat",
        ])
        .unwrap();
        assert_eq!(cli.backend.as_deref(), Some("gigachat"));
    }

    #[test]
    fn accepts_ollama_backend_with_model() {
        let cli = Cli::try_parse_from([
            "vd-fix-ai",
            "-i",
            "x.md",
            "--strategy",
            "make-natural",
            "--backend",
            "ollama",
            "--model",
            "hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M",
        ])
        .unwrap();
        assert_eq!(cli.backend.as_deref(), Some("ollama"));
        assert_eq!(
            cli.model.as_deref(),
            Some("hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M")
        );
    }

    #[test]
    fn rejects_unknown_backend() {
        let err = Cli::try_parse_from([
            "vd-fix-ai",
            "-i",
            "x.md",
            "--strategy",
            "make-natural",
            "--backend",
            "bogus",
        ])
        .unwrap_err();
        assert_eq!(err.kind(), clap::error::ErrorKind::InvalidValue);
    }
}
