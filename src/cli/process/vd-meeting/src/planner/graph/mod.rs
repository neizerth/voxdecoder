//! Build Job workflow tree from ResolvedMeeting.

mod diarize;
mod merge;
mod preprocess;
mod transcript;

use std::path::PathBuf;

use vd_pipeline::{ArgValue, Capability, Job, JobContext, JobInput, JobOutput, Step, WorkflowNode};

use super::normalize::ResolvedMeeting;
use super::PlanError;
use crate::model::BuildOptions;
use crate::model::{AlignmentReference, DiarizationEnabled, InputPurpose, InputRole};

pub fn build_job(resolved: &ResolvedMeeting, options: &BuildOptions) -> Result<Job, PlanError> {
    let mut root: Vec<WorkflowNode> = Vec::new();
    append_context_step(resolved, &mut root);

    let pads = preprocess::compute_align_pads(resolved);
    let text_ids = append_text_branches(resolved, options, &pads, &mut root)?;

    let want_diarize = should_diarize(resolved)?;
    let timeline_id = append_optional_diarize(resolved, options, &pads, want_diarize, &mut root)?;
    let mix_ref = append_optional_mix_ref(resolved, options, &pads, want_diarize, &mut root)?;

    if text_ids.is_empty() && timeline_id.is_none() && mix_ref.is_none() {
        return Err(PlanError::Usage(
            "planner produced no mergeable artifacts".into(),
        ));
    }

    append_merge_and_followups(
        resolved,
        options,
        &text_ids,
        timeline_id.as_deref(),
        mix_ref.as_deref(),
        &mut root,
    )?;

    Ok(Job {
        version: 1,
        // Meeting Jobs key the global cache on run identity, not content hash (ADR 0017
        // Decision B) — a meeting has many inputs, no single file to hash. `resolve_job`
        // uses this id verbatim as the cache key when set.
        id: Some(vd_artifact::new_job_id()),
        name: Some("meeting".into()),
        working_dir: Some(resolved.working_dir.clone()),
        input: JobInput {
            audio: meeting_job_audio(resolved),
        },
        context: meeting_job_context(resolved),
        output: JobOutput {
            dir: resolved.output.dir.clone(),
        },
        continue_on_error: options.executor.continue_on_error,
        max_parallel: options.executor.max_parallel.or(Some(4)),
        resources: default_meeting_resources(
            &options.executor.resources,
            options.ai_clean_enabled,
            options.cloud_postprocess,
        ),
        steps: root,
    })
}

fn append_context_step(resolved: &ResolvedMeeting, root: &mut Vec<WorkflowNode>) {
    if resolved.has_context {
        if let Some(ctx) = resolved
            .inputs
            .iter()
            .find(|i| i.role == InputRole::Context)
        {
            let mut step = Step::new(Capability::PrepareContext);
            step.id = Some("assets".into());
            step.input = Some(ctx.path.display().to_string());
            root.push(step.into());
        }
    }
}

fn append_text_branches(
    resolved: &ResolvedMeeting,
    options: &BuildOptions,
    pads: &preprocess::AlignPads,
    root: &mut Vec<WorkflowNode>,
) -> Result<Vec<String>, PlanError> {
    let mut branch_nodes: Vec<WorkflowNode> = Vec::new();
    let mut text_ids: Vec<String> = Vec::new();
    for &idx in &resolved.text_sources {
        let src = &resolved.inputs[idx];
        let mut leafs: Vec<Step> = Vec::new();
        let final_id = transcript::append_branch(&mut leafs, src, options, pads)?;
        text_ids.push(final_id);
        let seq: Vec<WorkflowNode> = leafs.into_iter().map(Into::into).collect();
        branch_nodes.push(WorkflowNode::sequence(seq));
    }

    if branch_nodes.len() == 1 {
        // Flatten single-branch sequence into root.
        if let WorkflowNode::Sequence { sequence, .. } = branch_nodes.remove(0) {
            root.extend(sequence);
        }
    } else if branch_nodes.len() > 1 {
        root.push(WorkflowNode::parallel(branch_nodes));
    }
    Ok(text_ids)
}

fn append_optional_diarize(
    resolved: &ResolvedMeeting,
    options: &BuildOptions,
    pads: &preprocess::AlignPads,
    want_diarize: bool,
    root: &mut Vec<WorkflowNode>,
) -> Result<Option<String>, PlanError> {
    if !want_diarize {
        return Ok(None);
    }
    let mut leafs = Vec::new();
    let id = diarize::append_diarize(&mut leafs, resolved, options, pads)?;
    root.extend(leafs.into_iter().map(Into::into));
    Ok(Some(id))
}

fn append_optional_mix_ref(
    resolved: &ResolvedMeeting,
    options: &BuildOptions,
    pads: &preprocess::AlignPads,
    want_diarize: bool,
    root: &mut Vec<WorkflowNode>,
) -> Result<Option<String>, PlanError> {
    if !wants_mix_reference(resolved, want_diarize) {
        return Ok(None);
    }
    let mut leafs = Vec::new();
    let id = append_mix_ref(&mut leafs, resolved, options, pads)?;
    root.extend(leafs.into_iter().map(Into::into));
    Ok(Some(id))
}

fn append_merge_and_followups(
    resolved: &ResolvedMeeting,
    options: &BuildOptions,
    text_ids: &[String],
    timeline_id: Option<&str>,
    mix_ref: Option<&str>,
    root: &mut Vec<WorkflowNode>,
) -> Result<(), PlanError> {
    let mut merge_leafs = Vec::new();
    merge::append_merge(
        &mut merge_leafs,
        resolved,
        text_ids,
        timeline_id,
        mix_ref,
        options,
    )?;
    root.extend(merge_leafs.into_iter().map(Into::into));

    // ADR 0016: dedup whenever ≥2 text branches (cross-track bleed), not only when diarized.
    let last_merge_id = if text_ids.len() >= 2 {
        root.push(append_fix_overlap(resolved, options).into());
        "meeting.deduped"
    } else {
        "meeting"
    };

    // ADR 0023 Decision 1: out/{stem}.raw.md — pre-AI, on by default.
    if options.raw_copy_enabled {
        root.push(append_snapshot(last_merge_id, "raw").into());
    }

    // ADR 0020 Tier 2: generative style-polish on the final merged transcript.
    let last_step_id = if options.ai_clean_enabled {
        root.push(append_fix_ai(options, last_merge_id).into());
        root.push(append_snapshot("meeting.ai", "ai").into());
        "meeting.ai"
    } else {
        last_merge_id
    };

    // ADR 0022: prompt-file-driven cloud postprocess — off by default, explicit opt-in.
    if options.cloud_postprocess {
        root.push(append_cloud_postprocess(options, last_step_id).into());
    }
    Ok(())
}

fn meeting_job_context(resolved: &ResolvedMeeting) -> JobContext {
    if resolved.has_context {
        let docs = resolved
            .inputs
            .iter()
            .find(|i| i.role == InputRole::Context)
            .map(|i| i.path.clone());
        JobContext {
            docs,
            assets: Some(resolved.working_dir.join(".voxdecoder")),
        }
    } else {
        JobContext::default()
    }
}

fn meeting_job_audio(resolved: &ResolvedMeeting) -> Option<PathBuf> {
    resolved
        .inputs
        .iter()
        .find(|i| i.role == InputRole::Room)
        .or_else(|| {
            resolved
                .inputs
                .iter()
                .find(|i| i.role == InputRole::Participant)
        })
        .and_then(|i| {
            if i.url.is_some() || i.path.as_os_str().is_empty() {
                None
            } else {
                Some(i.path.clone())
            }
        })
}

fn default_meeting_resources(
    explicit: &std::collections::BTreeMap<String, u32>,
    ai_clean_enabled: bool,
    cloud_postprocess: bool,
) -> std::collections::BTreeMap<String, u32> {
    let mut resources = explicit.clone();
    #[cfg(target_os = "macos")]
    {
        // Parallel transcript branches share one Metal slot (Executor + srv Resource Manager).
        resources.entry("metal_gpu".into()).or_insert(1);
    }
    if ai_clean_enabled {
        resources.entry("llm".into()).or_insert(1);
    }
    if cloud_postprocess {
        resources.entry("cloud_llm".into()).or_insert(1);
    }
    resources
}

fn should_diarize(resolved: &ResolvedMeeting) -> Result<bool, PlanError> {
    match resolved.meeting.alignment.reference {
        AlignmentReference::None | AlignmentReference::Mix => {
            // Explicit tracks-only or align-to-mix: never run diarize.
            return Ok(false);
        }
        AlignmentReference::Timeline => {
            if resolved.timeline_sources.is_empty() {
                return Err(PlanError::Usage(
                    "alignment.reference=timeline requires a room/timeline input".into(),
                ));
            }
            if matches!(
                resolved.meeting.diarization.enabled,
                DiarizationEnabled::False
            ) {
                return Err(PlanError::Usage(
                    "alignment.reference=timeline requires diarization.enabled != false".into(),
                ));
            }
            return Ok(true);
        }
        AlignmentReference::Auto => {}
    }

    Ok(match resolved.meeting.diarization.enabled {
        DiarizationEnabled::False => false,
        DiarizationEnabled::True | DiarizationEnabled::Auto => {
            !resolved.timeline_sources.is_empty()
        }
    })
}

fn wants_mix_reference(resolved: &ResolvedMeeting, want_diarize: bool) -> bool {
    let has_room = resolved.inputs.iter().any(|i| i.role == InputRole::Room);
    match resolved.meeting.alignment.reference {
        AlignmentReference::None | AlignmentReference::Timeline => false,
        AlignmentReference::Mix => has_room,
        AlignmentReference::Auto => has_room && !want_diarize,
    }
}

/// Ensure room media is available as a merge input (path or `{branch}.prepared`).
fn append_mix_ref(
    steps: &mut Vec<Step>,
    resolved: &ResolvedMeeting,
    options: &BuildOptions,
    pads: &preprocess::AlignPads,
) -> Result<String, PlanError> {
    let src = resolved
        .inputs
        .iter()
        .find(|i| i.role == InputRole::Room)
        .or_else(|| {
            resolved
                .timeline_sources
                .iter()
                .map(|&i| &resolved.inputs[i])
                .find(|i| i.purposes.contains(&InputPurpose::Timeline))
        })
        .ok_or_else(|| PlanError::Usage("alignment reference mix requires a room input".into()))?;

    // Reuse prepared artifact when room was already preprocessed for transcript.
    let already_prepared = preprocess::will_preprocess(src, options, pads)
        && resolved
            .text_sources
            .iter()
            .any(|&i| resolved.inputs[i].branch_id == src.branch_id);
    if already_prepared {
        return Ok(format!("{}.prepared", src.branch_id));
    }

    // Prefer stable id `room.mix` when media_input_ref returns a path (audio file).
    let media = preprocess::media_input_ref(steps, src, options, pads)?;
    if media.contains('/')
        || media.ends_with(".wav")
        || media.ends_with(".mp3")
        || media.ends_with(".m4a")
        || media.ends_with(".ogg")
        || media.ends_with(".flac")
    {
        // Filesystem path — register under a stable step id so merge can depend on it
        // and options.mix is an artifact id, not a raw path (paths still allowed).
        Ok(media)
    } else {
        Ok(media)
    }
}

/// fix-overlap needs speaker + timestamp + text together, which only exists
/// once meeting-merge has combined the per-branch transcripts (ADR 0012 /
/// ADR 0016: merge → fix-overlap). Runs for any multi-text meeting so
/// cross-track bleed is removed even when diarize is off. Rewrites the same
/// well-known meeting artifact path meeting-merge just wrote.
fn append_fix_overlap(resolved: &ResolvedMeeting, options: &BuildOptions) -> Step {
    let json_name = crate::planner::artifact_name::meeting_artifact_json_name(resolved);
    let output_path = resolved
        .output
        .dir
        .as_ref()
        .map_or_else(|| PathBuf::from(&json_name), |dir| dir.join(&json_name));
    let mut step = Step::new(Capability::FixOverlap);
    step.id = Some("meeting.deduped".into());
    step.inputs = vec!["meeting".into()];
    step.output = Some(output_path);
    step.options = overwrite_opt(options);
    step
}

/// Generative style-polish pass (ADR 0020 Tier 2) on the final merged
/// transcript — in the default meeting pipeline. `vd-fix-ai` redirects the
/// chained JSON artifact to its `.md` sibling at execution time and writes a
/// non-destructive `{stem}.ai.md` next to it; never touches meeting-merge's
/// own JSON/markdown output.
fn append_fix_ai(options: &BuildOptions, depends_on: &str) -> Step {
    let mut step = Step::new(Capability::FixAi);
    step.id = Some("meeting.ai".into());
    step.inputs = vec![depends_on.into()];
    step.resource = Some("llm".into());
    let mut opts = overwrite_opt(options);
    opts.insert(
        "strategies".into(),
        ArgValue::Strings(vec!["make-natural".into(), "remove-fillers".into()]),
    );
    step.options = opts;
    step
}

/// `out/{stem}.{label}.md` snapshot (ADR 0023 Decision 1) — pure copy, passes
/// its input through unchanged. `label` is `"raw"` or `"ai"`; step id is
/// namespaced by label to avoid colliding with `meeting.ai` (the `fix-ai`
/// step itself) or with each other.
fn append_snapshot(depends_on: &str, label: &str) -> Step {
    let mut step = Step::new(Capability::SnapshotOutput);
    step.id = Some(format!("meeting.snapshot.{label}"));
    step.inputs = vec![depends_on.into()];
    let mut opts = std::collections::BTreeMap::new();
    opts.insert("label".into(), ArgValue::String(label.into()));
    step.options = opts;
    step
}

/// Prompt-file-driven cloud postprocess (ADR 0022) on the final transcript
/// (after Tier 2 AI-clean when that ran, else straight after merge/dedup).
fn append_cloud_postprocess(options: &BuildOptions, depends_on: &str) -> Step {
    let mut step = Step::new(Capability::CloudPostprocess);
    step.id = Some("meeting.cloud".into());
    step.inputs = vec![depends_on.into()];
    step.resource = Some("cloud_llm".into());
    step.options = overwrite_opt(options);
    step
}

fn transcribe_options(options: &BuildOptions) -> std::collections::BTreeMap<String, ArgValue> {
    let mut o = std::collections::BTreeMap::new();
    let engine = options
        .transcribe
        .engine
        .clone()
        .unwrap_or_else(|| "gigaam".into());
    o.insert("engine".into(), ArgValue::String(engine));
    // Chunk-timed segments so meeting-merge can interleave per-speaker tracks.
    o.insert("segments".into(), ArgValue::Bool(true));
    if let Some(m) = &options.transcribe.model {
        o.insert("model".into(), ArgValue::String(m.clone()));
    }
    if let Some(d) = &options.transcribe.device {
        o.insert("device".into(), ArgValue::String(d.clone()));
    }
    if options.transcribe.overwrite {
        o.insert("overwrite".into(), ArgValue::Bool(true));
    }
    o
}

fn overwrite_opt(options: &BuildOptions) -> std::collections::BTreeMap<String, ArgValue> {
    let mut o = std::collections::BTreeMap::new();
    if options.transcribe.overwrite {
        o.insert("overwrite".into(), ArgValue::Bool(true));
    }
    o
}
