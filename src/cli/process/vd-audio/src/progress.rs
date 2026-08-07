//! Progress rendering while polling Runtime jobs (ADR 0018 I6).

use serde_json::Value;
use std::collections::{BTreeMap, VecDeque};
use std::time::Instant;
#[cfg(test)]
use std::time::Duration;
use vd_progress::{Progress, ProgressEvent, ProgressMode};

/// Resolve CLI `--progress` / `--quiet` into a mode.
pub fn resolve_mode(progress: &str, quiet: bool) -> ProgressMode {
    if quiet {
        return ProgressMode::None;
    }
    ProgressMode::parse(progress).unwrap_or(ProgressMode::Text)
}

/// Fingerprint of status fields we render — skip emit when unchanged.
pub fn status_fingerprint(record: &Value) -> String {
    let label = display_label(record);
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let percent = record
        .get("progress")
        .and_then(|v| v.as_u64())
        .unwrap_or(0);
    let processed = record
        .get("processed")
        .and_then(|v| v.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_default();
    let total = record
        .get("total")
        .and_then(|v| v.as_u64())
        .map(|n| n.to_string())
        .unwrap_or_default();
    let unit = record
        .get("unit")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    format!("{job_status}|{label}|{percent}|{processed}|{total}|{unit}")
}

/// Human-readable progress label: who + what is executing now.
///
/// Examples:
/// - `queued · waiting for worker`
/// - `transcribing Владимир`
/// - `transcribing Room + Владимир`
/// - `diarizing`
/// - `merging meeting`
///
/// Parallel preprocess is hidden when ASR/fix/etc. is also running — user
/// cares about the work with visible counters, not ffmpeg pad in the background.
pub fn display_label(record: &Value) -> String {
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if job_status == "queued" {
        return "queued · waiting for worker".into();
    }

    let labels = speaker_labels(record);
    let running = running_nodes_for_display(record);
    if !running.is_empty() {
        return format_running(&running, &labels);
    }

    if let Some(phase) = record.get("phase").and_then(|v| v.as_str()) {
        let human = humanize_phase(phase);
        if human != "starting" {
            return human.to_string();
        }
    }

    match job_status {
        "running" => "starting".into(),
        "" => "running".into(),
        other => other.into(),
    }
}

fn speaker_labels(record: &Value) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    out.insert("room".into(), "Room".into());

    let Some(steps) = record
        .pointer("/job/steps")
        .and_then(|v| v.as_array())
    else {
        return out;
    };

    for step in steps {
        // Leaf meeting-merge may sit at top level or nested; walk shallow + one level.
        collect_speaker_labels(step, &mut out);
        if let Some(parallel) = step.get("parallel").and_then(|v| v.as_array()) {
            for branch in parallel {
                if let Some(seq) = branch.get("sequence").and_then(|v| v.as_array()) {
                    for s in seq {
                        collect_speaker_labels(s, &mut out);
                    }
                }
                collect_speaker_labels(branch, &mut out);
            }
        }
        if let Some(seq) = step.get("sequence").and_then(|v| v.as_array()) {
            for s in seq {
                collect_speaker_labels(s, &mut out);
            }
        }
    }
    out
}

fn collect_speaker_labels(step: &Value, out: &mut BTreeMap<String, String>) {
    let Some(map) = step
        .pointer("/options/speaker_labels")
        .and_then(|v| v.as_object())
    else {
        return;
    };
    for (k, v) in map {
        if let Some(label) = v.as_str() {
            out.insert(k.clone(), label.to_string());
        }
    }
}

struct RunningNode<'a> {
    id: &'a str,
    capability: &'a str,
}

fn running_nodes(record: &Value) -> Vec<RunningNode<'_>> {
    let Some(nodes) = record.get("nodes").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    nodes
        .iter()
        .filter_map(|n| {
            let status = n.get("status")?.as_str()?;
            if status != "running" {
                return None;
            }
            Some(RunningNode {
                id: n.get("id")?.as_str()?,
                capability: n
                    .get("capability")
                    .and_then(|v| v.as_str())
                    .unwrap_or(""),
            })
        })
        .collect()
}

/// Running nodes for the progress label: drop background preprocess when
/// something with user-visible progress (ASR / fix / diarize / merge) is also up.
fn running_nodes_for_display(record: &Value) -> Vec<RunningNode<'_>> {
    let running = running_nodes(record);
    let has_primary = running.iter().any(|n| !is_background_capability(n.capability));
    if has_primary {
        running
            .into_iter()
            .filter(|n| !is_background_capability(n.capability))
            .collect()
    } else {
        running
    }
}

fn is_background_capability(capability: &str) -> bool {
    matches!(capability, "preprocess")
}

fn format_running(running: &[RunningNode<'_>], labels: &BTreeMap<String, String>) -> String {
    // Group subjects that share the same capability verb.
    let mut by_verb: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();
    let mut misc: Vec<String> = Vec::new();

    for node in running {
        let verb = capability_verb(node.capability);
        let who = subject_label(node.id, labels);
        if let Some(v) = verb {
            by_verb.entry(v).or_default().push(who);
        } else {
            misc.push(format!("{} {}", node.capability, who));
        }
    }

    let mut parts: Vec<String> = by_verb
        .into_iter()
        .map(|(verb, whos)| {
            let who = whos.join(" + ");
            if who.is_empty() {
                verb.to_string()
            } else {
                format!("{verb} {who}")
            }
        })
        .collect();
    parts.extend(misc);
    parts.join("; ")
}

fn subject_label(node_id: &str, labels: &BTreeMap<String, String>) -> String {
    let subject = node_id.split('.').next().unwrap_or(node_id);
    match subject {
        "timeline" | "meeting" => String::new(), // verb alone is enough
        other => labels
            .get(other)
            .cloned()
            .unwrap_or_else(|| title_case_slug(other)),
    }
}

fn title_case_slug(slug: &str) -> String {
    let mut chars = slug.chars();
    match chars.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

fn capability_verb(capability: &str) -> Option<&'static str> {
    Some(match capability {
        "transcribe" => "transcribing",
        "preprocess" => "preparing",
        "fix-casing" => "fixing casing",
        "fix-asr" => "fixing ASR",
        "fix-disfluency" => "fixing disfluency",
        "fix-terms" => "fixing terms",
        "fix-layout" => "formatting",
        "diarize" => "diarizing",
        "meeting-merge" => "merging meeting",
        "fix-overlap" => "deduping overlap",
        _ => return None,
    })
}

fn humanize_phase(phase: &str) -> &str {
    match phase {
        "transcribing" => "transcribing",
        "start" => "starting",
        "done" => "done",
        other => other,
    }
}

/// Prefer `processed/total` over Job Store `progress`.
///
/// Runtime `progress` is pipeline-remapped (step base+span), so a mid-ASR phase can
/// sit at 1% while chunks are already 140/310. Counters are the truth for the current phase.
pub fn display_percent(record: &Value) -> Option<u8> {
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let phase = display_label(record);
    if matches!(job_status, "queued") || phase.starts_with("starting") {
        return None;
    }
    let processed = record.get("processed").and_then(|v| v.as_u64());
    let total = record.get("total").and_then(|v| v.as_u64());
    if let (Some(p), Some(t)) = (processed, total) {
        if t > 0 {
            return Some(((p * 100) / t).min(100) as u8);
        }
    }
    record
        .get("progress")
        .and_then(|v| v.as_u64())
        .map(|p| p.min(100) as u8)
}

/// `current/total` media files (room + participants). Current = completed + 1
/// while a media branch is executing; else completed (capped at total).
pub fn file_progress(record: &Value) -> Option<(usize, usize)> {
    let branches = media_branches(record);
    if branches.is_empty() {
        return None;
    }
    let total = branches.len();
    let done = branches
        .iter()
        .filter(|b| branch_complete(record, b))
        .count();
    let working = branches
        .iter()
        .any(|b| branch_has_primary_running(record, b));
    let current = if working {
        (done + 1).min(total)
    } else {
        done.min(total)
    };
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if job_status == "queued" {
        return None;
    }
    Some((current, total))
}

fn media_branches(record: &Value) -> Vec<String> {
    let mut branches = Vec::new();
    let Some(nodes) = record.get("nodes").and_then(|v| v.as_array()) else {
        return branches;
    };
    for n in nodes {
        let id = n.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let subject = id.split('.').next().unwrap_or("");
        if subject.is_empty()
            || subject.eq_ignore_ascii_case("timeline")
            || subject.eq_ignore_ascii_case("meeting")
        {
            continue;
        }
        if !branches.iter().any(|b| b == subject) {
            branches.push(subject.to_string());
        }
    }
    branches.sort_by(|a, b| match (a.as_str() == "room", b.as_str() == "room") {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    });
    branches
}

fn branch_nodes<'a>(record: &'a Value, branch: &str) -> Vec<&'a Value> {
    let Some(nodes) = record.get("nodes").and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    let prefix = format!("{branch}.");
    nodes
        .iter()
        .filter(|n| {
            n.get("id")
                .and_then(|v| v.as_str())
                .map(|id| id.starts_with(&prefix))
                .unwrap_or(false)
        })
        .collect()
}

fn branch_complete(record: &Value, branch: &str) -> bool {
    let nodes = branch_nodes(record, branch);
    if nodes.is_empty() {
        return false;
    }
    // Prefer terminal leaf `{branch}.text` when present.
    if let Some(text) = nodes.iter().find(|n| {
        n.get("id")
            .and_then(|v| v.as_str())
            == Some(&format!("{branch}.text"))
    }) {
        return text.get("status").and_then(|v| v.as_str()) == Some("completed");
    }
    nodes
        .iter()
        .all(|n| n.get("status").and_then(|v| v.as_str()) == Some("completed"))
}

fn branch_has_primary_running(record: &Value, branch: &str) -> bool {
    running_nodes_for_display(record)
        .iter()
        .any(|n| n.id.split('.').next() == Some(branch))
}

/// Full text progress line:
/// `1/3 transcribing Room · 12% (segment 40/310) ~12m left`
pub fn format_progress_line(
    record: &Value,
    elapsed_secs: u64,
    eta: Option<&str>,
) -> String {
    let label = display_label(record);
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");

    let mut out = String::new();
    if let Some((i, n)) = file_progress(record) {
        out.push_str(&format!("{i}/{n} "));
    }
    out.push_str(&label);

    if job_status == "queued" {
        if elapsed_secs > 0 {
            out.push_str(&format!(" · {elapsed_secs}s"));
        }
        return out;
    }

    if let Some(pct) = display_percent(record) {
        out.push_str(&format!(" · {pct}%"));
    }

    let processed = record.get("processed").and_then(|v| v.as_u64());
    let total = record.get("total").and_then(|v| v.as_u64());
    let unit = record.get("unit").and_then(|v| v.as_str());
    match (unit, processed, total) {
        (Some("chunk"), Some(p), Some(t)) => {
            out.push_str(&format!(" (segment {p}/{t})"));
        }
        (Some("byte"), Some(p), Some(t)) => {
            out.push_str(&format!(" ({p}/{t})"));
        }
        (Some("byte"), Some(p), None) => {
            out.push_str(&format!(" ({p} bytes)"));
        }
        (Some("step"), Some(p), Some(t)) => {
            out.push_str(&format!(" (span {p}/{t})"));
        }
        _ => {}
    }

    if let Some(eta) = eta {
        out.push(' ');
        out.push_str(eta);
    }
    out
}

/// How many recent poll samples feed the ETA moving average.
const ETA_WINDOW_SAMPLES: usize = 20;

/// Floor for phase-elapsed bootstrap so the first poll can already show ETA.
const ETA_BOOTSTRAP_MIN_SECS: f64 = 0.5;

/// Sliding-window rate tracker for ETA (`~Xm left`).
///
/// Keeps the last [`ETA_WINDOW_SAMPLES`] measurements of `(time, processed)`.
/// Rate = mean of pairwise Δprocessed/Δt over whatever samples exist (partial
/// window OK). Flat ticks reuse [`Self::last_rate`]. If nothing yet — bootstrap
/// from `processed / phase_elapsed`. Remaining time is always shown when
/// `0 < processed < total`.
pub struct EtaTracker {
    samples: VecDeque<(Instant, u64)>,
    last_total: Option<u64>,
    phase_started: Instant,
    last_rate: Option<f64>,
}

impl Default for EtaTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl EtaTracker {
    pub fn new() -> Self {
        Self {
            samples: VecDeque::new(),
            last_total: None,
            phase_started: Instant::now(),
            last_rate: None,
        }
    }

    fn reset_phase(&mut self) {
        self.samples.clear();
        self.phase_started = Instant::now();
        self.last_rate = None;
    }

    /// Observe current counters; always return ETA when progress is measurable.
    pub fn observe(&mut self, processed: u64, total: Option<u64>) -> Option<String> {
        let phase_changed = self.last_total != total
            || self
                .samples
                .back()
                .map(|(_, p)| processed < *p)
                .unwrap_or(false);
        if phase_changed {
            self.reset_phase();
        }
        self.last_total = total;

        let total = total?;
        if processed == 0 || total <= processed {
            return None;
        }

        let now = Instant::now();
        // Every poll is a measurement — flat ticks still fill the window.
        self.samples.push_back((now, processed));
        while self.samples.len() > ETA_WINDOW_SAMPLES {
            self.samples.pop_front();
        }

        let mut rates = Vec::new();
        let mut prev: Option<(Instant, u64)> = None;
        for &(t, p) in &self.samples {
            if let Some((t0, p0)) = prev {
                let dt = t.duration_since(t0).as_secs_f64();
                let dp = p.saturating_sub(p0) as f64;
                if dt > 0.0 && dp > 0.0 {
                    rates.push(dp / dt);
                }
            }
            prev = Some((t, p));
        }
        if rates.is_empty() {
            // Endpoint across whatever samples we have (partial window OK).
            if self.samples.len() >= 2 {
                let (t0, p0) = *self.samples.front()?;
                let (t1, p1) = *self.samples.back()?;
                let dt = t1.duration_since(t0).as_secs_f64();
                let dp = p1.saturating_sub(p0) as f64;
                if dt > 0.0 && dp > 0.0 {
                    rates.push(dp / dt);
                }
            }
        }

        let rate = if !rates.is_empty() {
            let r = rates.iter().sum::<f64>() / rates.len() as f64;
            self.last_rate = Some(r);
            r
        } else if let Some(r) = self.last_rate {
            // Flat ticks: keep last known rate so ETA never disappears.
            r
        } else {
            // Bootstrap: whatever average we have from phase start.
            let elapsed = self
                .phase_started
                .elapsed()
                .as_secs_f64()
                .max(ETA_BOOTSTRAP_MIN_SECS);
            let r = processed as f64 / elapsed;
            self.last_rate = Some(r);
            r
        };

        if rate <= 0.0 {
            return None;
        }
        let left = (total - processed) as f64 / rate;
        Some(format_eta(left.ceil().max(1.0) as u64))
    }

    #[cfg(test)]
    fn push_sample_for_test(&mut self, age: Duration, processed: u64) {
        self.samples
            .push_back((Instant::now() - age, processed));
        while self.samples.len() > ETA_WINDOW_SAMPLES {
            self.samples.pop_front();
        }
    }
}

/// Emit progress for the current job.status snapshot (no-op when unchanged).
///
/// `elapsed_secs` — wall time since poll started (queued heartbeat).
/// `eta` — precomputed sliding-window ETA from [`EtaTracker`].
pub fn emit_status(
    progress: &Progress,
    record: &Value,
    last: &mut Option<String>,
    elapsed_secs: u64,
    eta: Option<&str>,
) {
    let line = format_progress_line(record, elapsed_secs, eta);
    let heartbeat = elapsed_secs / 5;
    let fp = format!("{line}|t{heartbeat}");
    if last.as_ref() == Some(&fp) {
        return;
    }
    *last = Some(fp);

    // One pre-formatted line as the phase — avoids vd-progress reordering %/ETA.
    progress.emit(&ProgressEvent::Phase {
        phase: &line,
        percent: None,
        span: None,
        span_total: None,
        segment: None,
        segment_total: None,
        bytes_done: None,
        bytes_total: None,
    });
}

fn format_eta(secs: u64) -> String {
    if secs < 60 {
        format!("~{secs}s left")
    } else if secs < 3600 {
        let mins = (secs + 30) / 60;
        format!("~{mins}m left")
    } else {
        let h = secs / 3600;
        let m = (secs % 3600) / 60;
        if m == 0 {
            format!("~{h}h left")
        } else {
            format!("~{h}h{m}m left")
        }
    }
}

pub fn emit_start(progress: &Progress, mode: ProgressMode, job_id: &str, kind: &str) {
    progress.emit(&ProgressEvent::Start {
        input: None,
        output: None,
        artifact_type: Some(kind),
        language: None,
        model: None,
        device: None,
        path: Some(job_id),
    });
    // Text-mode Start ignores most fields; print a clear submit line.
    if mode == ProgressMode::Text {
        eprintln!("{kind} job {job_id}");
    }
}

pub fn emit_done(progress: &Progress) {
    progress.emit(&ProgressEvent::Done {
        output: None,
        model: None,
        path: None,
        duration_sec: None,
        char_count: None,
    });
}

pub fn emit_error(progress: &Progress, message: &str) {
    progress.emit(&ProgressEvent::Error {
        code: "job_failed",
        message,
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn quiet_forces_none() {
        assert_eq!(resolve_mode("text", true), ProgressMode::None);
        assert_eq!(resolve_mode("json", true), ProgressMode::None);
    }

    #[test]
    fn progress_flag_parsed() {
        assert_eq!(resolve_mode("text", false), ProgressMode::Text);
        assert_eq!(resolve_mode("json", false), ProgressMode::Json);
        assert_eq!(resolve_mode("bogus", false), ProgressMode::Text);
    }

    #[test]
    fn queued_label() {
        let record = json!({
            "status": "queued",
            "nodes": [
                {"id": "room.transcript", "capability": "transcribe", "status": "ready"}
            ]
        });
        assert_eq!(display_label(&record), "queued · waiting for worker");
    }

    #[test]
    fn transcribing_participant_uses_speaker_label() {
        let record = json!({
            "status": "running",
            "phase": "transcribing",
            "nodes": [
                {"id": "владимир.transcript", "capability": "transcribe", "status": "running"},
                {"id": "room.transcript", "capability": "transcribe", "status": "ready"},
            ],
            "job": {
                "steps": [{
                    "id": "meeting",
                    "use": "meeting-merge",
                    "options": {
                        "speaker_labels": {
                            "владимир": "Владимир",
                            "николай": "Николай"
                        }
                    }
                }]
            }
        });
        assert_eq!(display_label(&record), "transcribing Владимир");
    }

    #[test]
    fn parallel_participants_listed() {
        let record = json!({
            "status": "running",
            "nodes": [
                {"id": "room.transcript", "capability": "transcribe", "status": "running"},
                {"id": "владимир.transcript", "capability": "transcribe", "status": "running"},
                {"id": "николай.prepared", "capability": "preprocess", "status": "running"},
            ],
            "job": {
                "steps": [{
                    "id": "meeting",
                    "use": "meeting-merge",
                    "options": {
                        "speaker_labels": {
                            "владимир": "Владимир",
                            "николай": "Николай"
                        }
                    }
                }]
            }
        });
        let label = display_label(&record);
        assert!(label.contains("transcribing"), "{label}");
        assert!(label.contains("Room"), "{label}");
        assert!(label.contains("Владимир"), "{label}");
        // Background preprocess hidden while ASR is running.
        assert!(!label.contains("preparing"), "{label}");
        assert!(!label.contains("Николай"), "{label}");
    }

    #[test]
    fn preprocess_shown_when_alone() {
        let record = json!({
            "status": "running",
            "nodes": [
                {"id": "николай.prepared", "capability": "preprocess", "status": "running"},
            ],
            "job": {
                "steps": [{
                    "id": "meeting",
                    "options": {"speaker_labels": {"николай": "Николай"}}
                }]
            }
        });
        assert_eq!(display_label(&record), "preparing Николай");
    }

    #[test]
    fn eta_sliding_window_uses_recent_rate() {
        let mut eta = EtaTracker::new();
        eta.last_total = Some(310);
        // 20 measurements: processed climbs 20 → 40 over ~19s → ~1/s → ~270s left.
        for i in 0..20 {
            let age = Duration::from_secs(19 - i as u64);
            eta.push_sample_for_test(age, 20 + i as u64);
        }
        let out = eta.observe(40, Some(310));
        assert!(out.is_some(), "expected ETA after window fills");
        let s = out.unwrap();
        assert!(s.contains("left"), "{s}");
        // ~270 remaining / ~1 per sec → minutes, not hours from a slow global average.
        assert!(s.contains('m') || s.contains('s'), "{s}");
    }

    #[test]
    fn eta_window_size_is_configurable_const() {
        assert_eq!(ETA_WINDOW_SAMPLES, 20);
    }

    #[test]
    fn eta_shows_immediately_via_bootstrap() {
        let mut eta = EtaTracker::new();
        let out = eta.observe(40, Some(310));
        assert!(out.is_some(), "first poll with progress must show ETA");
        assert!(out.unwrap().contains("left"));
    }

    #[test]
    fn eta_keeps_showing_on_flat_ticks() {
        let mut eta = EtaTracker::new();
        eta.last_total = Some(100);
        eta.push_sample_for_test(Duration::from_secs(10), 10);
        eta.push_sample_for_test(Duration::from_secs(0), 20);
        let first = eta.observe(20, Some(100));
        assert!(first.is_some());
        // Flat processed — still show remaining via last_rate.
        let flat = eta.observe(20, Some(100));
        assert!(flat.is_some(), "ETA must stay on flat ticks");
        assert!(flat.unwrap().contains("left"));
    }

    #[test]
    fn eta_resets_on_processed_regression() {
        let mut eta = EtaTracker::new();
        eta.last_total = Some(310);
        eta.last_rate = Some(10.0);
        eta.push_sample_for_test(Duration::from_secs(10), 100);
        // New phase — rate cleared, but bootstrap still shows ETA.
        let out = eta.observe(1, Some(200));
        assert!(eta.samples.len() <= 1);
        assert!(eta.last_rate.is_some());
        assert!(out.unwrap().contains("left"));
    }

    #[test]
    fn format_line_with_eta() {
        let record = json!({
            "status": "running",
            "processed": 40,
            "total": 310,
            "unit": "chunk",
            "nodes": [
                {"id": "room.transcript", "capability": "transcribe", "status": "running"},
                {"id": "room.text", "status": "waiting_dependencies"},
                {"id": "владимир.text", "status": "waiting_dependencies"},
                {"id": "николай.text", "status": "waiting_dependencies"},
            ]
        });
        let line = format_progress_line(&record, 60, Some("~12m left"));
        assert!(line.starts_with("1/3 "), "{line}");
        assert!(line.contains("transcribing Room"), "{line}");
        assert!(line.contains("12%"), "{line}");
        assert!(line.contains("(segment 40/310)"), "{line}");
        assert!(line.ends_with("~12m left"), "{line}");
    }

    #[test]
    fn file_progress_counts_media_branches() {
        let record = json!({
            "status": "running",
            "processed": 40,
            "total": 310,
            "unit": "chunk",
            "nodes": [
                {"id": "room.transcript", "capability": "transcribe", "status": "running"},
                {"id": "room.text", "capability": "fix-layout", "status": "waiting_dependencies"},
                {"id": "владимир.transcript", "capability": "transcribe", "status": "ready"},
                {"id": "владимир.text", "capability": "fix-layout", "status": "waiting_dependencies"},
                {"id": "николай.prepared", "capability": "preprocess", "status": "running"},
                {"id": "николай.text", "capability": "fix-layout", "status": "waiting_dependencies"},
                {"id": "timeline", "capability": "diarize", "status": "ready"},
                {"id": "meeting", "capability": "meeting-merge", "status": "waiting_dependencies"},
            ]
        });
        assert_eq!(file_progress(&record), Some((1, 3)));
        let line = format_progress_line(&record, 60, None);
        assert!(line.starts_with("1/3 "), "{line}");
        assert!(line.contains("transcribing Room"), "{line}");
        assert!(!line.contains("preparing"), "{line}");
    }

    #[test]
    fn file_progress_second_after_first_done() {
        let record = json!({
            "status": "running",
            "nodes": [
                {"id": "room.transcript", "status": "completed"},
                {"id": "room.text", "status": "completed"},
                {"id": "владимир.transcript", "capability": "transcribe", "status": "running"},
                {"id": "владимир.text", "status": "waiting_dependencies"},
                {"id": "николай.text", "status": "waiting_dependencies"},
            ]
        });
        assert_eq!(file_progress(&record), Some((2, 3)));
    }

    #[test]
    fn starting_when_running_but_no_nodes_yet() {
        let record = json!({"status": "running", "nodes": []});
        assert_eq!(display_label(&record), "starting");
    }

    #[test]
    fn fingerprint_changes_with_chunks() {
        let a = json!({
            "status": "running",
            "phase": "transcribing",
            "progress": 0,
            "processed": 44,
            "total": 310,
            "unit": "chunk",
            "nodes": [{"id": "room.transcript", "capability": "transcribe", "status": "running"}]
        });
        let b = json!({
            "status": "running",
            "phase": "transcribing",
            "progress": 0,
            "processed": 45,
            "total": 310,
            "unit": "chunk",
            "nodes": [{"id": "room.transcript", "capability": "transcribe", "status": "running"}]
        });
        assert_ne!(status_fingerprint(&a), status_fingerprint(&b));
    }

    #[test]
    fn display_percent_from_chunks_not_pipeline_progress() {
        // Pipeline-remapped progress stays at 1% while ASR chunks are ~45%.
        let record = json!({
            "status": "running",
            "progress": 1,
            "processed": 140,
            "total": 310,
            "unit": "chunk",
            "nodes": [{"id": "room.transcript", "capability": "transcribe", "status": "running"}]
        });
        assert_eq!(display_percent(&record), Some(45)); // 140*100/310
    }

    #[test]
    fn display_percent_none_while_queued() {
        let record = json!({"status": "queued", "progress": 0});
        assert_eq!(display_percent(&record), None);
    }
}
