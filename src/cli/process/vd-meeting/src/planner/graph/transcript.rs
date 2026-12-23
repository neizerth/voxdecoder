//! One transcript branch: (preprocess?) → transcribe → fix-casing → fix-asr →
//! fix-disfluency → fix-terms → fix-layout (same order as `vd-pipeline` default).

use vd_pipeline::{Capability, Step};

use super::preprocess::{media_input_ref, AlignPads};
use super::{overwrite_opt, transcribe_options};
use crate::model::BuildOptions;
use crate::planner::normalize::ResolvedInput;
use crate::planner::PlanError;

/// Append branch steps; returns final text artifact id (`{branch}.text`).
pub fn append_branch(
    steps: &mut Vec<Step>,
    src: &ResolvedInput,
    options: &BuildOptions,
    pads: &AlignPads,
) -> Result<String, PlanError> {
    let bid = &src.branch_id;
    let media = media_input_ref(steps, src, options, pads)?;

    let transcript_id = format!("{bid}.transcript");
    let mut transcribe = Step::new(Capability::Transcribe);
    transcribe.id = Some(transcript_id.clone());
    transcribe.input = Some(media);
    transcribe.options = transcribe_options(options);
    steps.push(transcribe);

    let cased_id = format!("{bid}.cased");
    let mut casing = Step::new(Capability::FixCasing);
    casing.id = Some(cased_id.clone());
    casing.inputs = vec![transcript_id];
    casing.options = overwrite_opt(options);
    steps.push(casing);

    let asr_id = format!("{bid}.asr");
    let mut asr = Step::new(Capability::FixAsr);
    asr.id = Some(asr_id.clone());
    asr.inputs = vec![cased_id];
    asr.options = overwrite_opt(options);
    steps.push(asr);

    let disfluency_id = format!("{bid}.disfluency");
    let mut disfluency = Step::new(Capability::FixDisfluency);
    disfluency.id = Some(disfluency_id.clone());
    disfluency.inputs = vec![asr_id];
    disfluency.options = overwrite_opt(options);
    steps.push(disfluency);

    let terms_id = format!("{bid}.terms");
    let mut terms = Step::new(Capability::FixTerms);
    terms.id = Some(terms_id.clone());
    terms.inputs = vec![disfluency_id];
    terms.options = overwrite_opt(options);
    steps.push(terms);

    let text_id = format!("{bid}.text");
    let mut layout = Step::new(Capability::FixLayout);
    layout.id = Some(text_id.clone());
    layout.inputs = vec![terms_id];
    layout.options = overwrite_opt(options);
    steps.push(layout);

    Ok(text_id)
}
