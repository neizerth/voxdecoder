//! CLI parsing tests for vd-audio (I1).

use clap::Parser;
use std::path::PathBuf;
use vd_audio::cli::Cli;

#[test]
fn shorthand_single_file() {
    let args = Cli::try_parse_from(["vd-audio", "test.wav"]).unwrap();
    assert_eq!(args.inputs.len(), 1);
    assert_eq!(args.inputs[0], PathBuf::from("test.wav"));
}

#[test]
fn shorthand_inserts_run_implicitly() {
    let args = Cli::try_parse_from(["vd-audio", "test.wav"]).unwrap();
    // No explicit "run" command, but shorthand still parses as run semantics
    assert!(args.command.is_none());
    assert!(!args.inputs.is_empty());
}

#[test]
fn meeting_and_batch_both_set() {
    // Clap parses both flags; main.rs validates they're mutually exclusive
    let args = Cli::try_parse_from(["vd-audio", "--meeting", "--batch", "a.wav"]).unwrap();
    assert!(args.meeting);
    assert!(args.batch);
}

#[test]
fn meeting_flag_alone_ok() {
    let args = Cli::try_parse_from(["vd-audio", "--meeting", "a.wav", "b.wav"]).unwrap();
    assert!(args.meeting);
    assert!(!args.batch);
    assert_eq!(args.inputs.len(), 2);
}

#[test]
fn batch_flag_alone_ok() {
    let args = Cli::try_parse_from(["vd-audio", "--batch", "a.wav", "b.wav"]).unwrap();
    assert!(!args.meeting);
    assert!(args.batch);
}

#[test]
fn dry_run_json_combination() {
    let args = Cli::try_parse_from(["vd-audio", "--dry-run", "--json", "test.wav"]).unwrap();
    assert!(args.dry_run);
    assert!(args.json);
}

#[test]
fn asr_model_device_flags() {
    let args = Cli::try_parse_from([
        "vd-audio",
        "--asr",
        "gigaam",
        "--model",
        "v3",
        "--device",
        "metal",
        "test.wav",
    ])
    .unwrap();
    assert_eq!(args.asr, Some("gigaam".to_string()));
    assert_eq!(args.model, Some("v3".to_string()));
    assert_eq!(args.device, Some("metal".to_string()));
}

#[test]
fn docs_and_output_dir_flags() {
    let args = Cli::try_parse_from([
        "vd-audio",
        "--docs",
        "./context",
        "--output-dir",
        "./out",
        "test.wav",
    ])
    .unwrap();
    assert_eq!(args.docs, Some(PathBuf::from("./context")));
    assert_eq!(args.output_dir, Some(PathBuf::from("./out")));
}

#[test]
fn no_inputs_scans_cwd() {
    let args = Cli::try_parse_from(["vd-audio"]).unwrap();
    assert!(args.inputs.is_empty());
}

#[test]
fn progress_defaults_to_text() {
    let args = Cli::try_parse_from(["vd-audio", "test.wav"]).unwrap();
    assert_eq!(args.progress, "text");
}

#[test]
fn quiet_disables_progress() {
    let args = Cli::try_parse_from(["vd-audio", "--quiet", "test.wav"]).unwrap();
    assert!(args.quiet);
}

#[test]
fn transport_socket_tcp_flags() {
    let args = Cli::try_parse_from([
        "vd-audio",
        "--transport",
        "tcp",
        "--tcp",
        "localhost:8080",
        "test.wav",
    ])
    .unwrap();
    assert_eq!(args.transport, Some("tcp".to_string()));
    assert_eq!(args.tcp, Some("localhost:8080".to_string()));
}

#[test]
fn config_subcommand_list() {
    let cli = Cli::try_parse_from(["vd-audio", "config", "list"]).unwrap();
    assert!(matches!(
        cli.command,
        Some(vd_audio::cli::Command::Config { .. })
    ));
}

#[test]
fn multiple_input_files() {
    let args = Cli::try_parse_from(["vd-audio", "a.wav", "b.wav", "c.wav"]).unwrap();
    assert_eq!(args.inputs.len(), 3);
    assert_eq!(args.inputs[0], PathBuf::from("a.wav"));
    assert_eq!(args.inputs[2], PathBuf::from("c.wav"));
}
