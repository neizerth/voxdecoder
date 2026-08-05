//! Progress rendering while polling Runtime jobs (ADR 0018 I6).

use serde_json::Value;
use std::collections::BTreeMap;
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

/// Human-readable progress label: who + what (meeting-aware).
///
/// Examples:
/// - `queued`
/// - `transcribing Владимир`
/// - `transcribing Room + Владимир; preparing Николай`
/// - `diarizing`
/// - `merging meeting`
pub fn display_label(record: &Value) -> String {
    let job_status = record
        .get("status")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if job_status == "queued" {
        return "queued".into();
    }

    let labels = speaker_labels(record);
    let running = running_nodes(record);
    if !running.is_empty() {
        return format_running(&running, &labels);
    }

    if let Some(phase) = record.get("phase").and_then(|v| v.as_str()) {
        return humanize_phase(phase).to_string();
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
    if matches!(job_status, "queued") || phase == "starting" {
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

/// Emit progress for the current job.status snapshot (no-op when unchanged).
pub fn emit_status(progress: &Progress, record: &Value, last: &mut Option<String>) {
    let fp = status_fingerprint(record);
    if last.as_ref() == Some(&fp) {
        return;
    }
    *last = Some(fp);

    let phase = display_label(record);
    let percent = display_percent(record);
    let processed = record.get("processed").and_then(|v| v.as_u64());
    let total = record.get("total").and_then(|v| v.as_u64());
    let unit = record.get("unit").and_then(|v| v.as_str());

    let event = match (unit, processed, total) {
        (Some("chunk"), Some(p), Some(t)) => {
            ProgressEvent::phase_segment(&phase, percent.unwrap_or(0), p as u32, t as u32)
        }
        (Some("byte"), Some(p), t) => {
            ProgressEvent::phase_download(&phase, percent.unwrap_or(0), p, t)
        }
        (Some("step"), Some(p), Some(t)) => {
            ProgressEvent::phase_span(&phase, percent.unwrap_or(0), p as u32, t as u32)
        }
        _ => ProgressEvent::Phase {
            phase: &phase,
            percent,
            span: None,
            span_total: None,
            segment: None,
            segment_total: None,
            bytes_done: None,
            bytes_total: None,
        },
    };
    progress.emit(&event);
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
        assert_eq!(display_label(&record), "queued");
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
        assert!(label.contains("preparing Николай"), "{label}");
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
