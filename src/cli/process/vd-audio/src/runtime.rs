//! Runtime API client and request building (I4).

use serde_json::{json, Value};
use std::path::PathBuf;
use vd_srv::api::{resolve_endpoint, Endpoint, TransportKind};

use crate::input_decision::MediaRef;
use crate::participants::AdditionalParticipants;

/// Resolve Runtime endpoint (simplified for I4).
pub fn resolve_runtime_endpoint(
    transport: Option<&str>,
    socket: Option<&PathBuf>,
    tcp: Option<&str>,
) -> Result<Endpoint, String> {
    let transport_str = transport
        .map(|s| s.to_string())
        .or_else(|| std::env::var("VD_TRANSPORT").ok())
        .unwrap_or_else(|| "auto".to_string());

    let kind = TransportKind::parse(&transport_str)
        .ok_or_else(|| format!("unknown transport: {}", transport_str))?;

    let tcp_opt = tcp.map(|s| s.to_string()).or_else(|| std::env::var("VD_TCP").ok());
    let socket_opt = socket
        .cloned()
        .or_else(|| std::env::var("VD_SOCKET").ok().map(PathBuf::from));

    let data_dir = vd_srv::paths::data_dir();

    resolve_endpoint(kind, socket_opt.as_deref(), None, tcp_opt.as_deref(), &data_dir)
        .map_err(|e| e.to_string())
}

/// Build AudioRequest from CLI args. `media` is XOR: a local path or a remote URL — never both
/// (matches `vd-srv`'s `InputSource` wire shape).
pub fn build_audio_request(
    media: &MediaRef,
    asr: Option<&str>,
    model: Option<&str>,
    device: Option<&str>,
    docs: Option<&PathBuf>,
    output_dir: Option<&PathBuf>,
    working_dir: Option<&PathBuf>,
    overwrite: bool,
    no_ai: bool,
    ignore_raw: bool,
) -> Value {
    let audio = match media {
        MediaRef::Path(p) => json!({ "path": p }),
        MediaRef::Url(u) => json!({ "url": u }),
    };
    json!({
        "audio": audio,
        "engine": asr.unwrap_or("gigaam"),
        "model": model,
        "device": device,
        "docs": docs,
        "output_dir": output_dir,
        "working_dir": working_dir,
        "overwrite": overwrite,
        "no_ai": no_ai,
        "no_raw": ignore_raw,
    })
}

/// Build MeetingPlanRequest from CLI args + classified inputs.
pub fn build_meeting_request(
    inputs: Vec<Value>,
    asr: Option<&str>,
    model: Option<&str>,
    device: Option<&str>,
    docs: Option<&PathBuf>,
    output_dir: Option<&PathBuf>,
    working_dir: Option<&PathBuf>,
    overwrite: bool,
    no_ai: bool,
    ignore_raw: bool,
    extra_participants: Option<&AdditionalParticipants>,
    alignment_mode: Option<&str>,
) -> Value {
    let mut req = json!({
        "inputs": inputs,
        "engine": asr.unwrap_or("gigaam"),
        "model": model,
        "device": device,
        "docs": docs,
        "output_dir": output_dir,
        "working_dir": working_dir,
        "overwrite": overwrite,
    });
    if no_ai || ignore_raw {
        let mut options = serde_json::Map::new();
        if no_ai {
            options.insert("ai_clean_enabled".into(), json!(false));
        }
        if ignore_raw {
            options.insert("raw_copy_enabled".into(), json!(false));
        }
        req["options"] = Value::Object(options);
    }
    if let Some(extra) = extra_participants {
        req["meeting"] = json!({ "participants": participants_json(inputs_participant_count(&req), extra) });
    }
    if let Some(mode) = alignment_mode {
        if req.get("meeting").is_none() {
            req["meeting"] = json!({});
        }
        req["meeting"]["alignment"] = json!({ "mode": mode });
    }
    req
}

fn inputs_participant_count(req: &Value) -> u32 {
    req["inputs"].as_array().map(Vec::len).unwrap_or(0) as u32
}

/// Build `meeting.participants` — `expected` count (recorded tracks + the count hint) and
/// `known[]` for any named extras (`optional: true`: no recorded track). See module docs on
/// [`crate::participants`] for why gender/child only affect labeling, not diarization itself.
fn participants_json(recorded_count: u32, extra: &AdditionalParticipants) -> Value {
    let mut expected = json!({ "min": recorded_count + extra.count.min });
    if let Some(max) = extra.count.max {
        expected["max"] = json!(recorded_count + max);
    }

    let known: Vec<Value> = extra
        .named
        .iter()
        .map(|p| {
            let mut constraints = serde_json::Map::new();
            if let Some(g) = p.gender {
                constraints.insert("gender".into(), json!(g));
            }
            if p.is_child {
                // 12 is a documented convention for "child" here, not a hard biological cutoff —
                // see crate::participants module docs.
                constraints.insert("age".into(), json!({ "max": 12 }));
            }
            let mut obj = json!({ "name": p.name, "optional": true });
            if !constraints.is_empty() {
                obj["constraints"] = Value::Object(constraints);
            }
            obj
        })
        .collect();

    let mut participants = json!({ "expected": expected });
    if !known.is_empty() {
        participants["known"] = json!(known);
    }
    participants
}

/// Submit request to vd-srv.
pub fn submit_request(
    endpoint: &Endpoint,
    method: &str,
    mut params: Value,
    execute: bool,
) -> Result<Value, String> {
    params["execute"] = json!(execute);
    call_rpc(endpoint, method, params)
}

fn call_rpc(endpoint: &Endpoint, method: &str, params: Value) -> Result<Value, String> {
    vd_srv::api::call(endpoint, method, Some(params)).map_err(|e| e.to_string())
}

/// Extract terminal status ("completed" or "failed") from a job.status response.
/// Returns None if the job is still running (or the response is malformed) — caller keeps polling.
fn terminal_status(response: &Value) -> Option<&str> {
    let status = response.get("status")?.as_str()?;
    if matches!(status, "completed" | "failed" | "cancelled") {
        Some(status)
    } else {
        None
    }
}

fn job_status_params(job_id: &str) -> Value {
    json!({"id": job_id})
}

/// Poll job status until terminal (I6).
/// Returns the full terminal `job.status` response (a `JobRecord` — has `status` and,
/// when failed, an `error` field with the reason) so callers can report *why* a job failed
/// instead of just that it did.
///
/// When `progress` is `Some`, renders `--progress` from Job Store fields (`phase`,
/// `progress`, `processed`/`total`/`unit`, running node id) on each change.
/// `max_attempts = None` polls until terminal (long meetings exceed any fixed budget).
pub fn poll_job(
    endpoint: &Endpoint,
    job_id: &str,
    max_attempts: Option<usize>,
    delay_ms: u64,
    progress: Option<&vd_progress::Progress>,
) -> Result<Value, String> {
    let mut last_fp: Option<String> = None;
    let mut attempt = 0usize;
    let started = std::time::Instant::now();
    let mut eta_tracker = crate::progress::EtaTracker::new();
    loop {
        if let Some(max) = max_attempts {
            if attempt >= max {
                return Err(format!(
                    "job {} polling timeout after {} attempts",
                    job_id, max
                ));
            }
        }

        let response = call_rpc(endpoint, "job.status", job_status_params(job_id))?;

        if let Some(p) = progress {
            let processed = response
                .get("processed")
                .and_then(|v| v.as_u64())
                .unwrap_or(0);
            let total = response.get("total").and_then(|v| v.as_u64());
            let eta = eta_tracker.observe(processed, total);
            crate::progress::emit_status(
                p,
                &response,
                &mut last_fp,
                started.elapsed().as_secs(),
                eta.as_deref(),
            );
        }

        if terminal_status(&response).is_some() {
            return Ok(response);
        }

        attempt += 1;
        std::thread::sleep(std::time::Duration::from_millis(delay_ms));
    }
}

/// Tail of `job.events` for failure reporting (I6).
pub fn job_events(endpoint: &Endpoint, job_id: &str) -> Result<Value, String> {
    call_rpc(endpoint, "job.events", job_status_params(job_id))
}

/// Cancel a job by id (`job.cancel`).
pub fn cancel_job(endpoint: &Endpoint, job_id: &str) -> Result<Value, String> {
    call_rpc(endpoint, "job.cancel", job_status_params(job_id))
}

/// Fetch a single job record (`job.status`).
pub fn job_status(endpoint: &Endpoint, job_id: &str) -> Result<Value, String> {
    call_rpc(endpoint, "job.status", job_status_params(job_id))
}

/// List all jobs (`job.list`).
pub fn list_jobs(endpoint: &Endpoint) -> Result<Value, String> {
    call_rpc(endpoint, "job.list", json!({}))
}

/// Format a `job.list` timestamp for display. `vd-srv` currently emits `created_at` as raw
/// Unix epoch seconds with a stray trailing `Z` (e.g. `1785940708.498Z` — not real RFC3339,
/// just a formatting quirk) — parse that shape into `YYYY-MM-DD HH:MM:SS` UTC. Anything that
/// doesn't parse as epoch seconds (e.g. an already-proper RFC3339 string) is returned as-is.
fn format_created_at(raw: &str) -> String {
    let Ok(epoch_secs) = raw.trim_end_matches('Z').parse::<f64>() else {
        return raw.to_string();
    };
    let total_secs = epoch_secs.floor() as i64;
    let days = total_secs.div_euclid(86400);
    let secs_of_day = total_secs.rem_euclid(86400);
    let (y, m, d) = civil_from_days(days);
    let h = secs_of_day / 3600;
    let mi = (secs_of_day % 3600) / 60;
    let s = secs_of_day % 60;
    format!("{y:04}-{m:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Days-since-epoch → (year, month, day). Howard Hinnant's `civil_from_days`
/// (http://howardhinnant.github.io/date_algorithms.html) — proleptic Gregorian, no
/// dependency needed for a single display-formatting helper.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = if m <= 2 { y + 1 } else { y };
    (y, m, d)
}

/// Build `vd_cli::render_table` rows (ID, STATUS, NAME, CREATED, PROGRESS) from a `job.list`
/// response. Newest-first (by `created_at`); a job missing that field sorts last rather than
/// panicking. Pure/testable — the CLI layer owns printing.
pub fn job_table_rows(jobs: &Value) -> Vec<Vec<String>> {
    let Some(arr) = jobs.as_array() else {
        return Vec::new();
    };

    let mut records: Vec<&Value> = arr.iter().collect();
    records.sort_by(|a, b| {
        let ca = a.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        let cb = b.get("created_at").and_then(|v| v.as_str()).unwrap_or("");
        cb.cmp(ca)
    });

    records
        .into_iter()
        .map(|record| {
            let id = record.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            let status = record
                .get("status")
                .and_then(|v| v.as_str())
                .unwrap_or("?");
            let name = record
                .pointer("/job/name")
                .and_then(|v| v.as_str())
                .unwrap_or("job");
            let created = record
                .get("created_at")
                .and_then(|v| v.as_str())
                .map(format_created_at)
                .unwrap_or_default();

            let mut progress = crate::progress::display_label(record);
            if let Some(pct) = crate::progress::display_percent(record) {
                progress.push_str(&format!(" {pct}%"));
            }

            vec![
                id.to_string(),
                status.to_string(),
                name.to_string(),
                created.to_string(),
                progress,
            ]
        })
        .collect()
}

/// Parse a duration flag like `7d` / `24h` / `30m` / `90s` (or a bare number of seconds) into
/// seconds. No unit suffix means seconds.
pub fn parse_duration_secs(s: &str) -> Result<u64, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty duration".into());
    }
    let (num_part, multiplier) = match s.chars().last().unwrap() {
        'd' => (&s[..s.len() - 1], 86_400),
        'h' => (&s[..s.len() - 1], 3_600),
        'm' => (&s[..s.len() - 1], 60),
        's' => (&s[..s.len() - 1], 1),
        c if c.is_ascii_digit() => (s, 1),
        other => return Err(format!("unknown duration unit: {other:?} (use d/h/m/s)")),
    };
    num_part
        .parse::<u64>()
        .map(|n| n * multiplier)
        .map_err(|_| format!("invalid duration: {s:?}"))
}

fn prune_params(statuses: &[&str], older_than_secs: Option<u64>, execute: bool) -> Value {
    let mut params = json!({ "execute": execute });
    if !statuses.is_empty() {
        params["statuses"] = json!(statuses);
    }
    if let Some(secs) = older_than_secs {
        params["older_than_secs"] = json!(secs);
    }
    params
}

/// Preview or execute a job queue cleanup (`job.prune`). `statuses` defaults server-side to
/// completed/failed/cancelled when empty; `execute: false` (the default) only previews.
pub fn prune_jobs(
    endpoint: &Endpoint,
    statuses: &[&str],
    older_than_secs: Option<u64>,
    execute: bool,
) -> Result<Value, String> {
    call_rpc(
        endpoint,
        "job.prune",
        prune_params(statuses, older_than_secs, execute),
    )
}

/// Multi-line status block for cancel confirmation.
pub fn cancel_status_lines(record: &Value) -> Vec<String> {
    let id = record
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("?");
    let name = record
        .pointer("/job/name")
        .and_then(|v| v.as_str())
        .unwrap_or("job");

    let mut lines = vec![format!("{id} ({name})"), format!("status: {status}")];

    let detail = crate::progress::display_label(record);
    if !detail.is_empty() && detail != status && detail != "starting" {
        let mut phase_line = detail;
        if let Some(pct) = crate::progress::display_percent(record) {
            phase_line.push_str(&format!(" {pct}%"));
        }
        if let Some(counters) = progress_counters(record) {
            phase_line.push_str(&format!(" ({counters})"));
        }
        lines.push(format!("  {phase_line}"));
    } else if let Some(counters) = progress_counters(record) {
        lines.push(format!("  {counters}"));
    }

    if let Some(nodes) = node_tally(record) {
        lines.push(format!("  nodes: {nodes}"));
    }

    lines
}

/// One-line summary (tests / compact callers).
pub fn cancel_summary(record: &Value) -> String {
    cancel_status_lines(record).join(" · ")
}

fn progress_counters(record: &Value) -> Option<String> {
    let processed = record.get("processed").and_then(|v| v.as_u64())?;
    let total = record.get("total").and_then(|v| v.as_u64())?;
    let unit = record
        .get("unit")
        .and_then(|v| v.as_str())
        .unwrap_or("unit");
    Some(format!("{processed}/{total} {unit}"))
}

fn node_tally(record: &Value) -> Option<String> {
    let nodes = record.get("nodes")?.as_array()?;
    if nodes.is_empty() {
        return None;
    }
    let mut completed = 0usize;
    let mut running = 0usize;
    let mut ready = 0usize;
    let mut waiting = 0usize;
    let mut other = 0usize;
    for n in nodes {
        match n.get("status").and_then(|v| v.as_str()).unwrap_or("") {
            "completed" => completed += 1,
            "running" => running += 1,
            "ready" => ready += 1,
            "waiting_dependencies" => waiting += 1,
            _ => other += 1,
        }
    }
    let total = nodes.len();
    let mut parts = vec![format!("{completed}/{total} completed")];
    if running > 0 {
        parts.push(format!("{running} running"));
    }
    if ready > 0 {
        parts.push(format!("{ready} ready"));
    }
    if waiting > 0 {
        parts.push(format!("{waiting} waiting"));
    }
    if other > 0 {
        parts.push(format!("{other} other"));
    }
    Some(parts.join(", "))
}

/// Pick the latest running/queued job id, if any.
pub fn latest_active_job_id(jobs: &Value) -> Option<String> {
    let arr = jobs.as_array()?;
    let mut active: Vec<(&str, &str)> = arr
        .iter()
        .filter_map(|j| {
            let status = j.get("status")?.as_str()?;
            if !matches!(status, "running" | "queued") {
                return None;
            }
            let id = j.get("id")?.as_str()?;
            // Prefer started_at, then queued_at, then created_at for recency.
            let ts = j
                .get("started_at")
                .and_then(|v| v.as_str())
                .or_else(|| j.get("queued_at").and_then(|v| v.as_str()))
                .or_else(|| j.get("created_at").and_then(|v| v.as_str()))
                .unwrap_or("");
            Some((id, ts))
        })
        .collect();
    active.sort_by(|a, b| a.1.cmp(b.1));
    active.pop().map(|(id, _)| id.to_string())
}

fn artifact_list_params(job_id: &str) -> Value {
    json!({"id": job_id})
}

/// List artifacts for a completed job (I6).
/// Returns array of artifact objects {name, path, size, ...}.
pub fn list_artifacts(endpoint: &Endpoint, job_id: &str) -> Result<Value, String> {
    call_rpc(endpoint, "artifact.list", artifact_list_params(job_id))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_duration_days() {
        assert_eq!(parse_duration_secs("7d"), Ok(7 * 86_400));
    }

    #[test]
    fn parse_duration_hours() {
        assert_eq!(parse_duration_secs("24h"), Ok(24 * 3_600));
    }

    #[test]
    fn parse_duration_minutes() {
        assert_eq!(parse_duration_secs("30m"), Ok(30 * 60));
    }

    #[test]
    fn parse_duration_seconds_suffix() {
        assert_eq!(parse_duration_secs("90s"), Ok(90));
    }

    #[test]
    fn parse_duration_bare_number_is_seconds() {
        assert_eq!(parse_duration_secs("120"), Ok(120));
    }

    #[test]
    fn parse_duration_rejects_unknown_unit() {
        assert!(parse_duration_secs("7x").is_err());
    }

    #[test]
    fn parse_duration_rejects_empty() {
        assert!(parse_duration_secs("").is_err());
    }

    #[test]
    fn parse_duration_rejects_non_numeric() {
        assert!(parse_duration_secs("abc").is_err());
    }

    #[test]
    fn prune_params_includes_execute_statuses_and_age() {
        let params = super::prune_params(&["completed", "failed"], Some(3600), true);
        assert_eq!(params["execute"], true);
        assert_eq!(params["statuses"][0], "completed");
        assert_eq!(params["statuses"][1], "failed");
        assert_eq!(params["older_than_secs"], 3600);
    }

    #[test]
    fn prune_params_omits_statuses_when_empty() {
        let params = super::prune_params(&[], None, false);
        assert_eq!(params["execute"], false);
        assert!(params.get("statuses").is_none());
        assert!(params.get("older_than_secs").is_none());
    }

    #[test]
    fn prune_params_defaults_execute_false() {
        let params = super::prune_params(&[], None, false);
        assert_eq!(params["execute"], false);
    }

    #[test]
    fn job_table_rows_extracts_fields() {
        let jobs = json!([
            {
                "id": "job-1",
                "status": "running",
                "created_at": "2026-08-05T10:00:00Z",
                "job": {"name": "audio"},
                "nodes": [{"id": "prep", "capability": "preprocess", "status": "running"}]
            }
        ]);
        let rows = job_table_rows(&jobs);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0][0], "job-1");
        assert_eq!(rows[0][1], "running");
        assert_eq!(rows[0][2], "audio");
        assert_eq!(rows[0][3], "2026-08-05T10:00:00Z");
        assert!(rows[0][4].contains("preparing"), "{:?}", rows[0]);
    }

    #[test]
    fn job_table_rows_sorts_newest_first() {
        let jobs = json!([
            {"id": "old", "status": "completed", "created_at": "2026-08-01T00:00:00Z"},
            {"id": "new", "status": "completed", "created_at": "2026-08-05T00:00:00Z"},
        ]);
        let rows = job_table_rows(&jobs);
        assert_eq!(rows[0][0], "new");
        assert_eq!(rows[1][0], "old");
    }

    #[test]
    fn job_table_rows_missing_fields_use_placeholders() {
        let jobs = json!([{"status": "queued"}]);
        let rows = job_table_rows(&jobs);
        assert_eq!(rows[0][0], "?");
        assert_eq!(rows[0][2], "job");
    }

    #[test]
    fn format_created_at_parses_epoch_seconds_with_stray_z() {
        // The actual shape vd-srv emits today: unix epoch seconds + a trailing "Z" that
        // isn't real RFC3339 — 2026-08-05 14:38:28 UTC.
        assert_eq!(
            super::format_created_at("1785940708.498Z"),
            "2026-08-05 14:38:28"
        );
    }

    #[test]
    fn format_created_at_passes_through_non_epoch_strings() {
        assert_eq!(
            super::format_created_at("2026-08-05T10:00:00Z"),
            "2026-08-05T10:00:00Z"
        );
        assert_eq!(super::format_created_at(""), "");
    }

    #[test]
    fn format_created_at_epoch_zero_is_unix_epoch() {
        assert_eq!(super::format_created_at("0"), "1970-01-01 00:00:00");
    }

    #[test]
    fn job_table_rows_formats_created_at_for_display() {
        let jobs = json!([{"id": "job-1", "status": "running", "created_at": "1785940708.498Z"}]);
        let rows = job_table_rows(&jobs);
        assert_eq!(rows[0][3], "2026-08-05 14:38:28");
    }

    #[test]
    fn job_table_rows_empty_for_non_array() {
        assert_eq!(job_table_rows(&json!({})), Vec::<Vec<String>>::new());
    }

    #[test]
    fn build_audio_request_minimal() {
        let req = build_audio_request(
            &MediaRef::Path(PathBuf::from("test.wav")),
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            false,
            false,
        );
        assert_eq!(req["engine"], "gigaam");
        assert_eq!(req["audio"]["path"], "test.wav");
        assert_eq!(req["overwrite"], false);
    }

    #[test]
    fn build_audio_request_with_url() {
        let req = build_audio_request(
            &MediaRef::Url("https://example.com/audio.mp3".to_string()),
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            false,
            false,
        );
        assert_eq!(req["audio"]["url"], "https://example.com/audio.mp3");
        assert!(req["audio"].get("path").is_none());
    }

    #[test]
    fn build_audio_request_with_options() {
        let req = build_audio_request(
            &MediaRef::Path(PathBuf::from("test.wav")),
            Some("gigaam"),
            Some("v3"),
            Some("metal"),
            Some(&PathBuf::from("./docs")),
            Some(&PathBuf::from("./out")),
            None,
            true,
            false,
            false,
        );
        assert_eq!(req["model"], "v3");
        assert_eq!(req["device"], "metal");
        assert_eq!(req["overwrite"], true);
    }

    #[test]
    fn build_meeting_request_with_inputs() {
        let inputs = vec![
            json!({"role": "room", "path": "mix.wav"}),
            json!({"role": "participant", "path": "alice.wav"}),
        ];
        let req = super::build_meeting_request(
            inputs,
            Some("gigaam"),
            None,
            None,
            None,
            None,
            None,
            false,
            false,
            false,
            None,
            None,
        );
        assert_eq!(req["inputs"].as_array().unwrap().len(), 2);
        assert_eq!(req["overwrite"], false);
        assert!(req.get("meeting").is_none());
    }

    #[test]
    fn build_meeting_request_with_alignment_mode() {
        let inputs = vec![json!({"role": "room", "path": "mix.wav"})];
        let req = super::build_meeting_request(
            inputs, None, None, None, None, None, None, false, false, false, None, Some("end"),
        );
        assert_eq!(req["meeting"]["alignment"]["mode"], "end");
    }

    #[test]
    fn build_meeting_request_alignment_preserves_participants() {
        use crate::participants::{AdditionalParticipants, CountHint};
        let inputs = vec![json!({"role": "room", "path": "mix.wav"})];
        let extra = AdditionalParticipants {
            count: CountHint {
                min: 1,
                max: Some(1),
            },
            named: Vec::new(),
        };
        let req = super::build_meeting_request(
            inputs,
            None,
            None,
            None,
            None,
            None,
            None,
            false,
            false,
            false,
            Some(&extra),
            Some("start"),
        );
        assert_eq!(req["meeting"]["alignment"]["mode"], "start");
        assert_eq!(req["meeting"]["participants"]["expected"]["min"], 2);
    }

    #[test]
    fn build_meeting_request_with_extra_participants_count_only() {
        use crate::participants::{AdditionalParticipants, CountHint};
        let inputs = vec![
            json!({"role": "room", "path": "mix.wav"}),
            json!({"role": "participant", "path": "alice.wav"}),
        ];
        let extra = AdditionalParticipants {
            count: CountHint {
                min: 5,
                max: Some(7),
            },
            named: Vec::new(),
        };
        let req = super::build_meeting_request(
            inputs, None, None, None, None, None, None, false, false, false, Some(&extra), None,
        );
        // 2 recorded + hint(5-7) = 7-9.
        assert_eq!(req["meeting"]["participants"]["expected"]["min"], 7);
        assert_eq!(req["meeting"]["participants"]["expected"]["max"], 9);
        assert!(req["meeting"]["participants"].get("known").is_none());
    }

    #[test]
    fn build_meeting_request_with_named_extra_participants() {
        use crate::participants::{AdditionalParticipants, CountHint, ExtraParticipant};
        let inputs = vec![json!({"role": "room", "path": "mix.wav"})];
        let extra = AdditionalParticipants {
            count: CountHint {
                min: 2,
                max: Some(2),
            },
            named: vec![
                ExtraParticipant {
                    name: "Ivan".into(),
                    gender: Some("male"),
                    is_child: false,
                },
                ExtraParticipant {
                    name: "Timmy".into(),
                    gender: Some("male"),
                    is_child: true,
                },
            ],
        };
        let req = super::build_meeting_request(
            inputs, None, None, None, None, None, None, false, false, false, Some(&extra), None,
        );
        let known = req["meeting"]["participants"]["known"].as_array().unwrap();
        assert_eq!(known.len(), 2);
        assert_eq!(known[0]["name"], "Ivan");
        assert_eq!(known[0]["optional"], true);
        assert_eq!(known[0]["constraints"]["gender"], "male");
        assert!(known[0]["constraints"].get("age").is_none());
        assert_eq!(known[1]["name"], "Timmy");
        assert_eq!(known[1]["constraints"]["age"]["max"], 12);
    }

    #[test]
    fn build_meeting_request_unnamed_no_gender_has_no_constraints() {
        use crate::participants::{AdditionalParticipants, CountHint, ExtraParticipant};
        let inputs = vec![json!({"role": "room", "path": "mix.wav"})];
        let extra = AdditionalParticipants {
            count: CountHint { min: 1, max: None },
            named: vec![ExtraParticipant {
                name: "Someone".into(),
                gender: None,
                is_child: false,
            }],
        };
        let req = super::build_meeting_request(
            inputs, None, None, None, None, None, None, false, false, false, Some(&extra), None,
        );
        let known = req["meeting"]["participants"]["known"].as_array().unwrap();
        assert!(known[0].get("constraints").is_none());
    }

    #[test]
    fn terminal_status_recognizes_completed() {
        let response = json!({"status": "completed"});
        assert_eq!(super::terminal_status(&response), Some("completed"));
    }

    #[test]
    fn terminal_status_recognizes_failed() {
        let response = json!({"status": "failed"});
        assert_eq!(super::terminal_status(&response), Some("failed"));
    }

    #[test]
    fn terminal_status_none_while_running() {
        let response = json!({"status": "running"});
        assert_eq!(super::terminal_status(&response), None);
    }

    #[test]
    fn terminal_status_none_when_missing() {
        let response = json!({});
        assert_eq!(super::terminal_status(&response), None);
    }

    #[test]
    fn terminal_status_none_when_status_not_string() {
        let response = json!({"status": 42});
        assert_eq!(super::terminal_status(&response), None);
    }

    #[test]
    fn job_status_params_includes_id() {
        let params = super::job_status_params("job123");
        assert_eq!(params["id"], "job123");
    }

    #[test]
    fn artifact_list_params_includes_id() {
        let params = super::artifact_list_params("job456");
        assert_eq!(params["id"], "job456");
    }

    #[test]
    fn latest_active_job_id_picks_newest_running() {
        let jobs = json!([
            {
                "id": "job-old",
                "status": "running",
                "created_at": "1000",
                "started_at": "1001"
            },
            {
                "id": "job-done",
                "status": "completed",
                "created_at": "2000",
                "started_at": "2001"
            },
            {
                "id": "job-new",
                "status": "queued",
                "created_at": "3000",
                "queued_at": "3000"
            }
        ]);
        assert_eq!(
            super::latest_active_job_id(&jobs).as_deref(),
            Some("job-new")
        );
    }

    #[test]
    fn latest_active_job_id_none_when_idle() {
        let jobs = json!([{"id": "job-x", "status": "completed", "created_at": "1"}]);
        assert_eq!(super::latest_active_job_id(&jobs), None);
    }

    #[test]
    fn cancel_summary_includes_name_and_label() {
        let record = json!({
            "id": "job-1",
            "status": "running",
            "phase": "transcribing",
            "processed": 140,
            "total": 310,
            "unit": "chunk",
            "progress": 1,
            "nodes": [
                {"id": "a.transcript", "capability": "transcribe", "status": "completed"},
                {"id": "владимир.transcript", "capability": "transcribe", "status": "running"},
                {"id": "b.cased", "capability": "fix-casing", "status": "waiting_dependencies"}
            ],
            "job": {
                "name": "meeting",
                "steps": [{
                    "id": "meeting",
                    "options": {"speaker_labels": {"владимир": "Владимир"}}
                }]
            }
        });
        let lines = super::cancel_status_lines(&record);
        let blob = lines.join("\n");
        assert!(blob.contains("job-1"), "{blob}");
        assert!(blob.contains("meeting"), "{blob}");
        assert!(blob.contains("status: running"), "{blob}");
        assert!(blob.contains("Владимир"), "{blob}");
        assert!(blob.contains("45%"), "{blob}");
        assert!(blob.contains("140/310 chunk"), "{blob}");
        assert!(blob.contains("1/3 completed"), "{blob}");
        assert!(blob.contains("1 running"), "{blob}");
    }
}
