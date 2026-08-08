//! CLI argument parsing for vd-fix-ai (ADR 0020 Tier 2 wire contract: same
//! shape as every other `fix-*` stage).

use std::path::PathBuf;

use clap::Parser;

#[derive(Parser, Debug)]
#[command(name = "vd-fix-ai")]
#[command(about = "Optional generative style-polish pass (ADR 0020 Tier 2) — off by default")]
#[command(after_help = "Examples:\n  \
vd-fix-ai -i meeting.md --strategy remove-fillers\n  \
vd-fix-ai -i meeting.md --strategy make-natural --strategy remove-fillers --model hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M")]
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
    /// Ollama model tag. Default is YandexGPT-5-Lite-8B (live-tested for RU
    /// fluency, ADR 0020 Tier 2). Non-commercial free / commercial with a
    /// 10M-tokens/month threshold — see ADR 0020 for the license note and
    /// the Vikhr-1.5B fallback for constrained hardware.
    #[arg(
        long = "model",
        default_value = "hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M"
    )]
    pub model: String,
    /// Ollama host, e.g. `http://localhost:11434`.
    #[arg(long = "host")]
    pub host: Option<String>,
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
    fn defaults_model_and_language() {
        let cli =
            Cli::try_parse_from(["vd-fix-ai", "-i", "x.md", "--strategy", "make-natural"]).unwrap();
        assert_eq!(cli.model, "hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M");
        assert_eq!(cli.language, "ru");
        assert!(cli.host.is_none());
    }
}
