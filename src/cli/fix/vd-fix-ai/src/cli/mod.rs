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
vd-fix-ai -i meeting.md --strategy remove-fillers --backend ollama --model hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M")]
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
    /// `gigachat` (cloud, default — switched from Ollama, too slow on Apple
    /// M1) or `ollama` (fully local, kept as an alternative — e.g.
    /// YandexGPT-5-Lite-8B, still supported, just not the default anymore).
    #[arg(long = "backend", default_value = "gigachat", value_parser = ["gigachat", "ollama"])]
    pub backend: String,
    /// Model name/tag. Backend-specific default when omitted: `GigaChat`
    /// for the `gigachat` backend, `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`
    /// for `ollama`.
    #[arg(long = "model")]
    pub model: Option<String>,
    /// Ollama host, e.g. `http://localhost:11434` (ignored for `--backend gigachat`).
    #[arg(long = "host")]
    pub host: Option<String>,
    /// Working directory for local `voxdecoder.config.json` (GigaChat credential
    /// resolution — ADR 0022's config layering). Defaults to the input's parent.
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
    fn defaults_backend_gigachat_no_fixed_model() {
        let cli =
            Cli::try_parse_from(["vd-fix-ai", "-i", "x.md", "--strategy", "make-natural"]).unwrap();
        assert_eq!(cli.backend, "gigachat");
        assert_eq!(cli.model, None);
        assert_eq!(cli.language, "ru");
        assert!(cli.host.is_none());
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
        assert_eq!(cli.backend, "ollama");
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
