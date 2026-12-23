//! vd-audio: unified local entrypoint (ADR 0018).

pub mod alignment;
pub mod cli;
pub mod config;
pub mod context;
pub mod docs;
pub mod error;
pub mod input_decision;
pub mod overwrite;
pub mod participants;
pub mod progress;
pub mod runtime;

pub use alignment::{prompt_alignment_mode, AlignmentModeChoice};
pub use context::{prompt_context_choice, resolve_context_docs};
pub use docs::resolve_docs_path;
pub use error::AudioError;
pub use input_decision::{
    classify_and_confirm_inputs, collect_media_files, decide, prompt_for_decision, Decision,
    MediaRef,
};
pub use overwrite::resolve_overwrite;
pub use participants::{prompt_additional_participants, AdditionalParticipants};
pub use runtime::{
    build_audio_request, build_meeting_request, cancel_job, cancel_status_lines, cancel_summary,
    job_events, job_status, job_table_rows, latest_active_job_id, list_artifacts, list_jobs,
    parse_duration_secs, poll_job, prune_jobs, submit_request, PlanCliOpts,
};
