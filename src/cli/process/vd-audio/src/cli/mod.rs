//! CLI argument parsing for vd-audio.

use clap::Parser;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "vd-audio")]
#[command(about = "Unified local entrypoint: classify inputs, decide single/meeting/batch, submit to vd-srv")]
#[command(version)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Command>,

    /// Positional inputs (paths to media files or directories)
    #[arg(value_name = "PATH")]
    pub inputs: Vec<PathBuf>,

    /// Force meeting interpretation; skip the ambiguity prompt
    #[arg(short = 'M', long, global = true)]
    pub meeting: bool,

    /// Force batch (independent per-file) interpretation; skip the ambiguity prompt
    #[arg(short = 'b', long, global = true)]
    pub batch: bool,

    /// Transcribe engine (default: gigaam)
    #[arg(short = 'a', long, global = true)]
    pub asr: Option<String>,

    /// ASR model
    #[arg(short, long, global = true)]
    pub model: Option<String>,

    /// Device for ASR (cpu, metal, cuda, auto)
    #[arg(short = 'D', long, global = true)]
    pub device: Option<String>,

    /// Context materials (docs folder or file)
    #[arg(short = 'd', long, global = true)]
    pub docs: Option<PathBuf>,

    /// Named Context bundle(s) from `vdctl context add` (ADR 0021), repeatable —
    /// layers on top of `--docs`, not a replacement for it.
    #[arg(short = 'c', long = "context", global = true)]
    pub context: Vec<String>,

    /// Output directory
    #[arg(short, long, global = true)]
    pub output_dir: Option<PathBuf>,

    /// Working directory (default: cwd)
    #[arg(short = 'w', long, global = true)]
    pub working_dir: Option<PathBuf>,

    /// Plan the Job without executing (dry-run)
    #[arg(short = 'n', long, global = true)]
    pub dry_run: bool,

    /// Output as JSON (with --dry-run)
    #[arg(short = 'j', long, global = true)]
    pub json: bool,

    /// Progress rendering (text, json)
    #[arg(long, global = true, default_value = "text")]
    pub progress: String,

    /// Disable progress output
    #[arg(short, long, global = true)]
    pub quiet: bool,

    /// Overwrite existing intermediates/outputs (skip prompt)
    #[arg(short = 'O', long, global = true)]
    pub overwrite: bool,

    /// Reuse existing intermediates (skip prompt)
    #[arg(short = 'r', long, global = true)]
    pub reuse: bool,

    /// Skip the local generative AI style-polish pass (ADR 0020 Tier 2, on by
    /// default — runs in place on the final transcript)
    #[arg(long = "no-ai", global = true)]
    pub no_ai: bool,

    /// Skip writing out/{stem}.raw.md (ADR 0023 Decision 1, on by default —
    /// the deterministic pipeline's own result, before any AI touches it)
    #[arg(long = "ignore-raw", global = true)]
    pub ignore_raw: bool,

    /// Runtime transport (auto, tcp, socket)
    #[arg(long, global = true)]
    pub transport: Option<String>,

    /// Runtime socket path
    #[arg(long, global = true)]
    pub socket: Option<PathBuf>,

    /// Runtime TCP endpoint
    #[arg(long, global = true)]
    pub tcp: Option<String>,
}

#[derive(Parser, Debug, PartialEq)]
pub enum Command {
    /// Cancel a Runtime job (`job.cancel`)
    Cancel {
        /// Job id (default: latest running/queued job)
        id: Option<String>,
        /// Skip confirmation prompt
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },
    /// List Runtime jobs as a table (`job.list`), or manage the queue
    Jobs {
        #[command(subcommand)]
        action: Option<JobsAction>,
    },
    /// CLI defaults
    Config {
        #[command(subcommand)]
        action: ConfigAction,
    },
}

#[derive(Parser, Debug, PartialEq)]
pub enum JobsAction {
    /// Delete stale/completed jobs from the queue (`job.prune`)
    Prune {
        /// Comma-separated statuses to remove (default: completed,failed,cancelled)
        #[arg(long)]
        status: Option<String>,
        /// Only remove jobs finished at least this long ago (e.g. `7d`, `24h`, `30m`)
        #[arg(long = "older-than")]
        older_than: Option<String>,
        /// Skip the confirmation prompt
        #[arg(short = 'y', long = "yes")]
        yes: bool,
    },
}

#[derive(Parser, Debug, PartialEq)]
pub enum ConfigAction {
    List,
    Get { key: String },
    Set { key: String, value: String },
    Path,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_shorthand_single_file() {
        let args = Cli::try_parse_from(["vd-audio", "test.wav"]).unwrap();
        assert_eq!(args.inputs.len(), 1);
        assert_eq!(args.inputs[0], PathBuf::from("test.wav"));
        assert_eq!(args.command, None);
    }

    #[test]
    fn parse_meeting_and_batch_both_set() {
        // Clap parses both flags; main.rs validates they're mutually exclusive
        let args = Cli::try_parse_from(["vd-audio", "--meeting", "--batch", "test.wav"]).unwrap();
        assert!(args.meeting);
        assert!(args.batch);
    }

    #[test]
    fn parse_multiple_inputs_with_meeting() {
        let args =
            Cli::try_parse_from(["vd-audio", "--meeting", "a.wav", "b.wav", "c.wav"]).unwrap();
        assert_eq!(args.inputs.len(), 3);
        assert!(args.meeting);
        assert!(!args.batch);
    }

    #[test]
    fn parse_dry_run_json() {
        let args = Cli::try_parse_from(["vd-audio", "--dry-run", "--json", "test.wav"]).unwrap();
        assert!(args.dry_run);
        assert!(args.json);
    }

    #[test]
    fn parse_asr_and_model() {
        let args = Cli::try_parse_from([
            "vd-audio",
            "--asr",
            "gigaam",
            "--model",
            "v3_e2e_ctc",
            "test.wav",
        ])
        .unwrap();
        assert_eq!(args.asr, Some("gigaam".to_string()));
        assert_eq!(args.model, Some("v3_e2e_ctc".to_string()));
    }

    #[test]
    fn parse_config_subcommand() {
        let cli =
            Cli::try_parse_from(["vd-audio", "config", "list"]).unwrap();
        assert!(matches!(cli.command, Some(Command::Config { .. })));
    }

    #[test]
    fn parse_cancel_without_id() {
        let cli = Cli::try_parse_from(["vd-audio", "cancel"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Cancel {
                id: None,
                yes: false
            })
        );
    }

    #[test]
    fn parse_cancel_with_id() {
        let cli =
            Cli::try_parse_from(["vd-audio", "cancel", "job-abc"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Cancel {
                id: Some("job-abc".into()),
                yes: false
            })
        );
    }

    #[test]
    fn parse_cancel_yes() {
        let cli = Cli::try_parse_from(["vd-audio", "cancel", "-y"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Cancel {
                id: None,
                yes: true
            })
        );
    }

    #[test]
    fn parse_jobs_subcommand() {
        let cli = Cli::try_parse_from(["vd-audio", "jobs"]).unwrap();
        assert_eq!(cli.command, Some(Command::Jobs { action: None }));
    }

    #[test]
    fn parse_jobs_prune_defaults() {
        let cli = Cli::try_parse_from(["vd-audio", "jobs", "prune"]).unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Jobs {
                action: Some(JobsAction::Prune {
                    status: None,
                    older_than: None,
                    yes: false,
                })
            })
        );
    }

    #[test]
    fn parse_jobs_prune_with_flags() {
        let cli = Cli::try_parse_from([
            "vd-audio",
            "jobs",
            "prune",
            "--status",
            "completed,failed",
            "--older-than",
            "7d",
            "-y",
        ])
        .unwrap();
        assert_eq!(
            cli.command,
            Some(Command::Jobs {
                action: Some(JobsAction::Prune {
                    status: Some("completed,failed".into()),
                    older_than: Some("7d".into()),
                    yes: true,
                })
            })
        );
    }

    #[test]
    fn parse_overwrite_and_reuse() {
        let o = Cli::try_parse_from(["vd-audio", "--overwrite", "a.wav"]).unwrap();
        assert!(o.overwrite);
        assert!(!o.reuse);
        let r = Cli::try_parse_from(["vd-audio", "--reuse", "a.wav"]).unwrap();
        assert!(r.reuse);
        assert!(!r.overwrite);
    }

    #[test]
    fn parse_no_inputs_scans_cwd() {
        let args = Cli::try_parse_from(["vd-audio"]).unwrap();
        assert!(args.inputs.is_empty());
    }
}
