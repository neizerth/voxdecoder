//! `meeting-merge` capability step.

use std::collections::BTreeMap;
use std::path::PathBuf;

use vd_pipeline::{ArgValue, Capability, Step};

use super::overwrite_opt;
use crate::model::{BuildOptions, KnownParticipant, MeetingModel};
use crate::planner::normalize::ResolvedMeeting;
use crate::planner::PlanError;

pub fn append_merge(
    steps: &mut Vec<Step>,
    resolved: &ResolvedMeeting,
    text_ids: &[String],
    timeline_id: Option<&str>,
    mix_ref: Option<&str>,
    options: &BuildOptions,
) -> Result<(), PlanError> {
    let mut inputs: Vec<String> = text_ids.to_vec();
    if let Some(t) = timeline_id {
        inputs.push(t.to_string());
    }
    if let Some(m) = mix_ref {
        if !inputs.iter().any(|i| i == m) {
            inputs.push(m.to_string());
        }
    }

    let mut step = Step::new(Capability::MeetingMerge);
    step.id = Some("meeting".into());
    step.inputs = inputs;
    let stem = crate::planner::artifact_name::meeting_artifact_stem(resolved);
    let json_name = crate::planner::artifact_name::meeting_artifact_json_name(resolved);
    if let Some(dir) = &resolved.output.dir {
        step.output = Some(dir.join(&json_name));
    } else {
        // Let the Executor place it under working_dir with the same stem.
        step.output = Some(PathBuf::from(&json_name));
    }

    let mut opts = overwrite_opt(options);
    opts.insert("artifact_stem".into(), ArgValue::String(stem));
    opts.insert("alignment".into(), alignment_to_arg(&resolved.meeting));
    opts.insert(
        "participants".into(),
        participants_to_arg(&resolved.meeting),
    );
    // Original-script labels for text tracks (Cyrillic filenames stay Cyrillic in .md).
    let mut speaker_labels = BTreeMap::new();
    for &idx in &resolved.text_sources {
        let src = &resolved.inputs[idx];
        if let Some(label) = src.display_name.as_ref().filter(|s| !s.is_empty()) {
            speaker_labels.insert(
                src.branch_id.clone(),
                ArgValue::String(label.clone()),
            );
        }
    }
    if !speaker_labels.is_empty() {
        opts.insert("speaker_labels".into(), ArgValue::Map(speaker_labels));
    }
    opts.insert(
        "texts".into(),
        ArgValue::Strings(text_ids.iter().cloned().collect()),
    );
    // ADR 0016: room/mix transcript ids — subtracted against participant turns at merge.
    let mix_text_ids: Vec<String> = resolved
        .text_sources
        .iter()
        .filter(|&&i| resolved.inputs[i].role == crate::model::InputRole::Room)
        .map(|&i| format!("{}.text", resolved.inputs[i].branch_id))
        .filter(|id| text_ids.iter().any(|t| t == id))
        .collect();
    if !mix_text_ids.is_empty() {
        opts.insert("mix_text_ids".into(), ArgValue::Strings(mix_text_ids));
    }
    if let Some(t) = timeline_id {
        opts.insert("timeline".into(), ArgValue::String(t.to_string()));
    }
    if let Some(m) = mix_ref {
        opts.insert("mix".into(), ArgValue::String(m.to_string()));
    }
    step.options = opts;
    steps.push(step);
    Ok(())
}

fn alignment_to_arg(m: &MeetingModel) -> ArgValue {
    let mut map = BTreeMap::new();
    map.insert(
        "mode".into(),
        ArgValue::String(m.alignment.mode.as_str().into()),
    );
    map.insert(
        "reference".into(),
        ArgValue::String(m.alignment.reference.as_str().into()),
    );
    if let Some(ms) = m.alignment.tolerance_ms {
        map.insert("tolerance_ms".into(), ArgValue::Number(f64::from(ms)));
    }
    if let Some(d) = m.alignment.allow_clock_drift {
        map.insert("allow_clock_drift".into(), ArgValue::Bool(d));
    }
    ArgValue::Map(map)
}

fn participants_to_arg(m: &MeetingModel) -> ArgValue {
    let mut map = BTreeMap::new();
    if !m.participants.known.is_empty() {
        let known: Vec<ArgValue> = m.participants.known.iter().map(known_to_arg).collect();
        let mut known_map = BTreeMap::new();
        for k in &m.participants.known {
            let id = k.id.clone().unwrap_or_else(|| "unknown".into());
            known_map.insert(id, known_to_arg(k));
        }
        map.insert("known".into(), ArgValue::Map(known_map));
        let _ = known;
    }
    if let Some(e) = &m.participants.expected {
        let mut b = BTreeMap::new();
        if let Some(v) = e.min {
            b.insert("min".into(), ArgValue::Number(f64::from(v)));
        }
        if let Some(v) = e.max {
            b.insert("max".into(), ArgValue::Number(f64::from(v)));
        }
        map.insert("expected".into(), ArgValue::Map(b));
    }
    if let Some(c) = &m.participants.constraints {
        let mut b = BTreeMap::new();
        if let Some(v) = c.min {
            b.insert("min".into(), ArgValue::Number(f64::from(v)));
        }
        if let Some(v) = c.max {
            b.insert("max".into(), ArgValue::Number(f64::from(v)));
        }
        if !c.genders.is_empty() {
            let mut gmap = BTreeMap::new();
            for (g, bounds) in &c.genders {
                let mut gb = BTreeMap::new();
                if let Some(v) = bounds.min {
                    gb.insert("min".into(), ArgValue::Number(f64::from(v)));
                }
                if let Some(v) = bounds.max {
                    gb.insert("max".into(), ArgValue::Number(f64::from(v)));
                }
                gmap.insert(g.as_str().into(), ArgValue::Map(gb));
            }
            b.insert("genders".into(), ArgValue::Map(gmap));
        }
        map.insert("constraints".into(), ArgValue::Map(b));
    }
    ArgValue::Map(map)
}

fn known_to_arg(k: &KnownParticipant) -> ArgValue {
    let mut m = BTreeMap::new();
    if let Some(id) = &k.id {
        m.insert("id".into(), ArgValue::String(id.clone()));
    }
    if let Some(name) = &k.name {
        m.insert("name".into(), ArgValue::String(name.clone()));
    }
    if k.optional {
        m.insert("optional".into(), ArgValue::Bool(true));
    }
    let has_gender = k.constraints.gender.is_some();
    let has_age = k.constraints.age.is_some();
    if has_gender || has_age {
        let mut c = BTreeMap::new();
        if let Some(g) = k.constraints.gender {
            c.insert("gender".into(), ArgValue::String(g.as_str().into()));
        }
        if let Some(age) = &k.constraints.age {
            let mut a = BTreeMap::new();
            if let Some(v) = age.min {
                a.insert("min".into(), ArgValue::Number(f64::from(v)));
            }
            if let Some(v) = age.max {
                a.insert("max".into(), ArgValue::Number(f64::from(v)));
            }
            c.insert("age".into(), ArgValue::Map(a));
        }
        m.insert("constraints".into(), ArgValue::Map(c));
    }
    ArgValue::Map(m)
}
