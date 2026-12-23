//! vd-audio: unified local entrypoint (ADR 0018).

use clap::Parser;
use std::io::{self, Write};
use vd_audio::cli::{Cli, Command, ConfigAction, JobsAction};
use vd_audio::{
    build_audio_request, build_meeting_request, cancel_job, cancel_status_lines,
    classify_and_confirm_inputs, collect_media_files, decide, job_events, job_status,
    job_table_rows, latest_active_job_id, list_artifacts, list_jobs, parse_duration_secs, poll_job,
    prompt_additional_participants, prompt_alignment_mode, prompt_context_choice,
    prompt_for_decision, prune_jobs, resolve_context_docs, resolve_docs_path, resolve_overwrite,
    submit_request, AudioError, Decision, MediaRef, PlanCliOpts,
};
use vd_progress::{Progress, ProgressMode};

const POLL_DELAY_MS: u64 = 1000;

fn main() {
    let cli = Cli::parse();

    if let Err(e) = run(cli) {
        eprintln!("error: {e}");
        std::process::exit(e.exit_code());
    }
}

fn run(cli: Cli) -> Result<(), AudioError> {
    match &cli.command {
        Some(Command::Config { action }) => return run_config(action),
        Some(Command::Cancel { id, yes }) => return run_cancel(&cli, id.as_deref(), *yes),
        Some(Command::Jobs { action: None }) => return run_jobs(&cli),
        Some(Command::Jobs {
            action:
                Some(JobsAction::Prune {
                    status,
                    older_than,
                    yes,
                }),
        }) => return run_prune(&cli, status.as_deref(), older_than.as_deref(), *yes),
        None => {}
    }

    if cli.meeting && cli.batch {
        return Err(AudioError::Usage(
            "--meeting and --batch are mutually exclusive".into(),
        ));
    }
    if cli.overwrite && cli.reuse {
        return Err(AudioError::Usage(
            "--overwrite and --reuse are mutually exclusive".into(),
        ));
    }

    let files = collect_media_files(&cli.inputs).map_err(AudioError::NoMediaFiles)?;

    // vd-srv runs as a long-lived daemon with its own working directory, unrelated to wherever
    // vd-audio is invoked from — relative paths would resolve against the wrong base on the
    // server side. collect_media_files already canonicalizes file paths; do the same for
    // working_dir so job outputs land next to the invocation, not the daemon's arbitrary cwd.
    let working_dir = match &cli.working_dir {
        Some(wd) => Some(
            std::fs::canonicalize(wd)
                .map_err(|e| AudioError::Usage(format!("--working-dir {}: {}", wd.display(), e)))?,
        ),
        None => Some(
            std::env::current_dir().map_err(|e| AudioError::Other(format!("current dir: {e}")))?,
        ),
    };

    let stdin = io::stdin();
    let mut stdin_lock = stdin.lock();
    let mut stdout = io::stdout();

    let decision = decide(files.len(), cli.meeting, cli.batch).map_err(AudioError::Usage)?;
    let decision = match decision {
        Decision::Ambiguous => {
            prompt_for_decision(&mut stdin_lock, &mut stdout).map_err(AudioError::Ambiguous)?
        }
        other => other,
    };

    let endpoint = vd_audio::runtime::resolve_runtime_endpoint(
        cli.transport.as_deref(),
        cli.socket.as_ref(),
        cli.tcp.as_deref(),
    )
    .map_err(AudioError::RuntimeUnreachable)?;

    match decision {
        Decision::Single => run_audio(
            &cli,
            &endpoint,
            working_dir.as_ref(),
            &[files[0].clone()],
            &mut stdin_lock,
            &mut stdout,
        ),
        Decision::Meeting => run_meeting(
            &cli,
            &endpoint,
            working_dir.as_ref(),
            &files,
            &mut stdin_lock,
            &mut stdout,
        ),
        Decision::Batch => run_batch(
            &cli,
            &endpoint,
            working_dir.as_ref(),
            &files,
            &mut stdin_lock,
            &mut stdout,
        ),
        Decision::Ambiguous => unreachable!("resolved above"),
    }
}

fn resolve_overwrite_for(
    cli: &Cli,
    media: &[MediaRef],
    working_dir: Option<&std::path::PathBuf>,
    input: &mut impl io::BufRead,
    output: &mut impl Write,
) -> Result<bool, AudioError> {
    // Leftover-scanning is inherently filesystem-based (looks for prior-run siblings next to
    // the source media) — URL-sourced inputs have no local file to scan next to, so they
    // simply never contribute a leftover candidate. Not skipping URLs here would be wrong (there
    // is no "next to the media" to scan), but it's also harmless: an empty slice for URL-only
    // input means resolve_overwrite finds nothing and returns false, no prompt.
    let paths: Vec<std::path::PathBuf> =
        media.iter().filter_map(|m| m.as_path().cloned()).collect();
    resolve_overwrite(
        &paths,
        working_dir.map(std::path::PathBuf::as_path),
        cli.overwrite,
        cli.reuse,
        cli.quiet,
        input,
        output,
    )
    .map_err(AudioError::Usage)
}

/// Output directory precedence (ADR 0023 Decision 4/5): explicit `-o`/`--output-dir`
/// flag, then `vdctl config set output_dir <path>`, then omit (Runtime falls back to
/// `out/` next to the input via `out_dir_for_input`).
fn resolve_output_dir(cli: &Cli) -> Option<std::path::PathBuf> {
    cli.output_dir
        .clone()
        .or_else(|| vd_audio::config::get_value("output_dir").map(std::path::PathBuf::from))
}

fn run_audio(
    cli: &Cli,
    endpoint: &vd_srv::api::Endpoint,
    working_dir: Option<&std::path::PathBuf>,
    files: &[MediaRef],
    input: &mut impl io::BufRead,
    output: &mut impl Write,
) -> Result<(), AudioError> {
    let overwrite = resolve_overwrite_for(cli, files, working_dir, input, output)?;
    let effective_context = if cli.context.is_empty() {
        prompt_context_choice(
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        cli.context.clone()
    };
    let docs = if effective_context.is_empty() {
        resolve_docs_path(
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        resolve_context_docs(
            &effective_context,
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
        )
        .map_err(AudioError::Usage)?
    };
    let output_dir = resolve_output_dir(cli);
    let request = build_audio_request(
        &files[0],
        &PlanCliOpts {
            asr: cli.asr.as_deref(),
            model: cli.model.as_deref(),
            device: cli.device.as_deref(),
            docs: docs.as_ref(),
            output_dir: output_dir.as_ref(),
            working_dir,
            overwrite,
            no_ai: cli.no_ai,
            ignore_raw: cli.ignore_raw,
        },
    );
    submit_and_report(cli, endpoint, "plan.audio", "audio", request)
}

fn run_meeting(
    cli: &Cli,
    endpoint: &vd_srv::api::Endpoint,
    working_dir: Option<&std::path::PathBuf>,
    files: &[MediaRef],
    input: &mut impl io::BufRead,
    output: &mut impl Write,
) -> Result<(), AudioError> {
    // Meeting classification derives role/name from a local filename — there's nothing to
    // classify a bare URL against, and no local file to scan for prior-run leftovers either.
    // Scope: URL-sourced meeting inputs aren't supported yet; fail clearly instead of guessing.
    if let Some(url) = files.iter().find_map(|m| match m {
        MediaRef::Url(u) => Some(u.as_str()),
        MediaRef::Path(_) => None,
    }) {
        return Err(AudioError::Usage(format!(
            "meeting mode needs local files to classify roles/names; got a URL: {url}. \
             Process it individually, or download it first."
        )));
    }
    let paths: Vec<std::path::PathBuf> =
        files.iter().filter_map(|m| m.as_path().cloned()).collect();

    let inputs = classify_and_confirm_inputs(&paths, input, output).map_err(AudioError::Other)?;
    let extra_participants =
        prompt_additional_participants(input, output).map_err(AudioError::Usage)?;
    let inputs_vec = inputs
        .as_array()
        .cloned()
        .ok_or_else(|| AudioError::Other("classified inputs not an array".into()))?;
    let alignment_mode =
        prompt_alignment_mode(&inputs_vec, input, output).map_err(AudioError::Usage)?;
    let overwrite = resolve_overwrite_for(cli, files, working_dir, input, output)?;
    let effective_context = if cli.context.is_empty() {
        prompt_context_choice(
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        cli.context.clone()
    };
    let docs = if effective_context.is_empty() {
        resolve_docs_path(
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        resolve_context_docs(
            &effective_context,
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
        )
        .map_err(AudioError::Usage)?
    };
    let output_dir = resolve_output_dir(cli);
    let request = build_meeting_request(
        inputs_vec,
        &PlanCliOpts {
            asr: cli.asr.as_deref(),
            model: cli.model.as_deref(),
            device: cli.device.as_deref(),
            docs: docs.as_ref(),
            output_dir: output_dir.as_ref(),
            working_dir,
            overwrite,
            no_ai: cli.no_ai,
            ignore_raw: cli.ignore_raw,
        },
        extra_participants.as_ref(),
        alignment_mode.map(vd_audio::AlignmentModeChoice::as_str),
    );
    submit_and_report(cli, endpoint, "plan.meeting", "meeting", request)
}

fn run_batch(
    cli: &Cli,
    endpoint: &vd_srv::api::Endpoint,
    working_dir: Option<&std::path::PathBuf>,
    files: &[MediaRef],
    input: &mut impl io::BufRead,
    output: &mut impl Write,
) -> Result<(), AudioError> {
    // One leftovers decision for the whole batch.
    let overwrite = resolve_overwrite_for(cli, files, working_dir, input, output)?;
    let effective_context = if cli.context.is_empty() {
        prompt_context_choice(
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        cli.context.clone()
    };
    let docs = if effective_context.is_empty() {
        resolve_docs_path(
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
            cli.quiet,
            input,
            output,
        )
        .map_err(AudioError::Usage)?
    } else {
        resolve_context_docs(
            &effective_context,
            cli.docs.as_ref(),
            working_dir.map(std::path::PathBuf::as_path),
        )
        .map_err(AudioError::Usage)?
    };
    let output_dir = resolve_output_dir(cli);
    for media in files {
        let request = build_audio_request(
            media,
            &PlanCliOpts {
                asr: cli.asr.as_deref(),
                model: cli.model.as_deref(),
                device: cli.device.as_deref(),
                docs: docs.as_ref(),
                output_dir: output_dir.as_ref(),
                working_dir,
                overwrite,
                no_ai: cli.no_ai,
                ignore_raw: cli.ignore_raw,
            },
        );
        submit_and_report(cli, endpoint, "plan.audio", "audio", request)?;
    }
    Ok(())
}

fn submit_and_report(
    cli: &Cli,
    endpoint: &vd_srv::api::Endpoint,
    method: &str,
    kind: &str,
    request: serde_json::Value,
) -> Result<(), AudioError> {
    let execute = !cli.dry_run;
    let response = submit_request(endpoint, method, request, execute)
        .map_err(AudioError::RuntimeUnreachable)?;

    if cli.dry_run {
        print_json_or_text(cli, &response);
        return Ok(());
    }

    let job_id = response
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AudioError::Other("submit response missing job id".into()))?
        .to_string();

    let mode = vd_audio::progress::resolve_mode(&cli.progress, cli.quiet);
    let progress = Progress::new(mode);
    if mode != ProgressMode::None {
        vd_audio::progress::emit_start(&progress, mode, &job_id, kind);
    }

    let record = poll_job(
        endpoint,
        &job_id,
        None, // until terminal — meeting ASR can exceed any fixed budget
        POLL_DELAY_MS,
        (mode != ProgressMode::None).then_some(&progress),
    )
    .map_err(AudioError::RuntimeUnreachable)?;
    let status = record.get("status").and_then(|v| v.as_str()).unwrap_or("");

    if status == "failed" {
        let reason = record
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("no error detail returned by vd-srv");
        if mode != ProgressMode::None {
            vd_audio::progress::emit_error(&progress, reason);
            if let Ok(events) = job_events(endpoint, &job_id) {
                print_events_tail(&events);
            }
        }
        return Err(AudioError::JobFailed(format!(
            "job {job_id} failed: {reason}"
        )));
    }

    if status == "cancelled" {
        if mode != ProgressMode::None {
            vd_audio::progress::emit_error(&progress, "cancelled");
        }
        return Err(AudioError::JobFailed(format!("job {job_id} cancelled")));
    }

    if mode != ProgressMode::None {
        vd_audio::progress::emit_done(&progress);
    }

    let artifacts = list_artifacts(endpoint, &job_id).map_err(AudioError::RuntimeUnreachable)?;
    print_json_or_text(cli, &artifacts);
    Ok(())
}

fn print_events_tail(events: &serde_json::Value) {
    let Some(arr) = events.as_array() else {
        return;
    };
    let start = arr.len().saturating_sub(20);
    for ev in &arr[start..] {
        let kind = ev.get("kind").and_then(|v| v.as_str()).unwrap_or("?");
        let msg = ev.get("message").and_then(|v| v.as_str()).unwrap_or("");
        if msg.is_empty() {
            eprintln!("{kind}");
        } else {
            eprintln!("{kind}: {msg}");
        }
    }
}

fn print_json_or_text(cli: &Cli, value: &serde_json::Value) {
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(value).unwrap_or_default()
        );
    } else {
        println!("{value}");
    }
}

fn run_jobs(cli: &Cli) -> Result<(), AudioError> {
    let endpoint = vd_audio::runtime::resolve_runtime_endpoint(
        cli.transport.as_deref(),
        cli.socket.as_ref(),
        cli.tcp.as_deref(),
    )
    .map_err(AudioError::RuntimeUnreachable)?;

    let jobs = list_jobs(&endpoint).map_err(AudioError::RuntimeUnreachable)?;

    if cli.json {
        print_json_or_text(cli, &jobs);
        return Ok(());
    }

    let rows = job_table_rows(&jobs);
    if rows.is_empty() {
        println!("No jobs.");
        return Ok(());
    }
    println!(
        "{}",
        vd_cli::render_table(&["ID", "STATUS", "NAME", "CREATED", "PROGRESS"], &rows)
    );
    Ok(())
}

fn run_prune(
    cli: &Cli,
    status: Option<&str>,
    older_than: Option<&str>,
    yes: bool,
) -> Result<(), AudioError> {
    let endpoint = vd_audio::runtime::resolve_runtime_endpoint(
        cli.transport.as_deref(),
        cli.socket.as_ref(),
        cli.tcp.as_deref(),
    )
    .map_err(AudioError::RuntimeUnreachable)?;

    let statuses: Vec<&str> = status
        .map(|s| {
            s.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .collect()
        })
        .unwrap_or_default();
    let older_than_secs = older_than
        .map(parse_duration_secs)
        .transpose()
        .map_err(AudioError::Usage)?;

    // Preview (execute=false) before ever touching anything.
    let preview = prune_jobs(&endpoint, &statuses, older_than_secs, false)
        .map_err(AudioError::RuntimeUnreachable)?;
    let candidates: Vec<serde_json::Value> = preview
        .get("jobs")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();

    if candidates.is_empty() {
        println!("No jobs match — nothing to prune.");
        return Ok(());
    }

    let rows = job_table_rows(&serde_json::Value::Array(candidates.clone()));
    println!(
        "{}",
        vd_cli::render_table(&["ID", "STATUS", "NAME", "CREATED", "PROGRESS"], &rows)
    );

    if !yes {
        let stdin = io::stdin();
        let mut stdin_lock = stdin.lock();
        let mut stdout = io::stdout();
        let options = ["Delete these jobs", "Cancel (keep them)"];
        let prompt = format!("Prune {} job(s) — this cannot be undone.", candidates.len());
        match vd_cli::choose(&prompt, &options, Some(1), &mut stdin_lock, &mut stdout) {
            Ok(0) => {}
            Ok(_) | Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => {
                println!("aborted");
                return Ok(());
            }
            Err(vd_cli::ChooseError::Invalid(s)) => {
                return Err(AudioError::Usage(format!("invalid choice: {s}")));
            }
        }
    }

    let result = prune_jobs(&endpoint, &statuses, older_than_secs, true)
        .map_err(AudioError::RuntimeUnreachable)?;

    if cli.json {
        print_json_or_text(cli, &result);
    } else {
        let removed = result
            .get("jobs")
            .and_then(|v| v.as_array())
            .map(Vec::len)
            .unwrap_or(0);
        println!("Pruned {removed} job(s).");
    }
    Ok(())
}

fn run_cancel(cli: &Cli, id: Option<&str>, yes: bool) -> Result<(), AudioError> {
    let endpoint = vd_audio::runtime::resolve_runtime_endpoint(
        cli.transport.as_deref(),
        cli.socket.as_ref(),
        cli.tcp.as_deref(),
    )
    .map_err(AudioError::RuntimeUnreachable)?;

    let job_id = if let Some(id) = id {
        id.to_string()
    } else {
        let jobs = list_jobs(&endpoint).map_err(AudioError::RuntimeUnreachable)?;
        latest_active_job_id(&jobs)
            .ok_or_else(|| AudioError::Usage("no running or queued job to cancel".into()))?
    };

    let preview = job_status(&endpoint, &job_id).map_err(AudioError::RuntimeUnreachable)?;

    if yes {
        for line in cancel_status_lines(&preview) {
            eprintln!("{line}");
        }
    } else {
        for line in cancel_status_lines(&preview) {
            eprintln!("{line}");
        }
        eprint!("Cancel? [y/N]: ");
        let _ = io::stderr().flush();
        let mut line = String::new();
        io::stdin()
            .read_line(&mut line)
            .map_err(|e| AudioError::Usage(format!("read stdin: {e}")))?;
        if !line.trim().eq_ignore_ascii_case("y") {
            println!("aborted");
            return Ok(());
        }
    }

    let record = cancel_job(&endpoint, &job_id).map_err(AudioError::RuntimeUnreachable)?;
    let status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("cancelled");
    if cli.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&record).unwrap_or_default()
        );
    } else {
        println!("cancelled {job_id} ({status})");
    }
    Ok(())
}

fn run_config(action: &ConfigAction) -> Result<(), AudioError> {
    match action {
        ConfigAction::List => vd_audio::config::list().map_err(AudioError::Other),
        ConfigAction::Get { key } => vd_audio::config::get(key).map_err(AudioError::Other),
        ConfigAction::Set { key, value } => {
            vd_audio::config::set(key, value).map_err(AudioError::Other)
        }
        ConfigAction::Path => vd_audio::config::show_path().map_err(AudioError::Other),
    }
}
