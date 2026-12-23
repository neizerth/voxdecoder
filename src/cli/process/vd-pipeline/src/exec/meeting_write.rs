//! Write meeting-merge JSON and markdown outputs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::job::ArgValue;

use super::super::{ExecError, InvokeResult};
use super::format_meeting_markdown;

pub(super) struct MeetingMergeWrite<'a> {
    pub out: &'a Path,
    pub turns: Vec<crate::meeting_artifact::MeetingTurn>,
    pub participants: Vec<String>,
    pub timeline: Option<crate::meeting_artifact::SpeakerTimeline>,
    pub alignment: &'a ArgValue,
    pub reference: &'a str,
    pub mix_path: Option<&'a PathBuf>,
    pub mix_duration: Option<f64>,
}

pub(super) fn write_meeting_merge_outputs(
    args: MeetingMergeWrite<'_>,
) -> Result<InvokeResult, ExecError> {
    let MeetingMergeWrite {
        out,
        turns,
        participants,
        timeline,
        alignment,
        reference,
        mix_path,
        mix_duration,
    } = args;
    let effective_reference =
        if timeline.is_some() && (reference == "timeline" || reference == "auto") {
            "timeline"
        } else if mix_path.is_some() && (reference == "mix" || reference == "auto") {
            "mix"
        } else {
            "none"
        };

    let artifact = crate::meeting_artifact::MeetingArtifact {
        version: 1,
        title: None,
        participants,
        turns,
        timeline,
    };

    let body = serde_json::json!({
        "version": artifact.version,
        "artifact_type": "meeting",
        "title": artifact.title,
        "participants": artifact.participants,
        "turns": artifact.turns,
        "timeline": artifact.timeline,
        "alignment": {
            "mode": alignment.as_map().and_then(|m| m.get("mode")).and_then(ArgValue::as_string).unwrap_or_else(|| "longest".into()),
            "reference": effective_reference,
            "mix": mix_path.map(|p| p.display().to_string()),
            "mix_duration_sec": mix_duration,
            "requested_reference": reference,
        },
    });
    let text = serde_json::to_string_pretty(&body)
        .map_err(|e| ExecError::Step(format!("meeting-merge json: {e}")))?;
    std::fs::write(out, text).map_err(|e| ExecError::Step(format!("meeting-merge write: {e}")))?;

    let md_path = meeting_md_path(out);
    let md_body = format_meeting_markdown(&artifact.turns);
    std::fs::write(&md_path, md_body)
        .map_err(|e| ExecError::Step(format!("meeting-merge markdown: {e}")))?;

    let mut outputs = BTreeMap::new();
    outputs.insert("markdown".into(), md_path);

    Ok(InvokeResult {
        primary_output: out.to_path_buf(),
        outputs,
    })
}

fn meeting_md_path(json_out: &Path) -> PathBuf {
    let parent = json_out.parent().unwrap_or_else(|| Path::new("."));
    let stem = json_out
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("meeting");
    parent.join(format!("{stem}.md"))
}
