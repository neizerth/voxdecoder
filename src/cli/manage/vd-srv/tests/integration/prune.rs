//! Engine::prune — queue cleanup for terminal jobs (stale/completed).

#![allow(clippy::default_trait_access, clippy::field_reassign_with_default)]

use std::path::PathBuf;

use tempfile::TempDir;
use vd_pipeline::{Capability, Job, JobInput, Step};
use vd_srv::config::ServerConfig;
use vd_srv::store::{JobStatus, Priority, RestartPolicy};
use vd_srv::Engine;

fn sample_job() -> Job {
    Job {
        version: 1,
        id: None,
        name: Some("t".into()),
        working_dir: Some(PathBuf::from(".")),
        input: JobInput::default(),
        context: Default::default(),
        output: Default::default(),
        continue_on_error: false,
        max_parallel: Some(1),
        resources: Default::default(),
        steps: vec![Step::new(Capability::FixCasing).into()],
    }
}

fn start_engine(dir: &std::path::Path) -> Engine {
    let cfg = ServerConfig {
        workers: 0, // never actually run the job — cancel() is enough to reach terminal
        ..ServerConfig::default()
    };
    Engine::start(dir.to_path_buf(), cfg).unwrap()
}

#[test]
fn dry_run_lists_candidates_without_deleting() {
    let dir = TempDir::new().unwrap();
    let engine = start_engine(dir.path());
    let rec = engine
        .submit(sample_job(), Priority::Normal, RestartPolicy::Resume)
        .unwrap();
    engine.cancel(&rec.id).unwrap();

    let candidates = engine.prune(&[JobStatus::Cancelled], None, false).unwrap();
    assert_eq!(candidates.len(), 1);
    assert_eq!(candidates[0].id, rec.id);

    // Dry-run must not delete.
    assert!(engine.job(&rec.id).is_ok());
}

#[test]
fn execute_deletes_matching_jobs() {
    let dir = TempDir::new().unwrap();
    let engine = start_engine(dir.path());
    let rec = engine
        .submit(sample_job(), Priority::Normal, RestartPolicy::Resume)
        .unwrap();
    engine.cancel(&rec.id).unwrap();

    let removed = engine.prune(&[JobStatus::Cancelled], None, true).unwrap();
    assert_eq!(removed.len(), 1);
    assert_eq!(removed[0].id, rec.id);

    assert!(engine.job(&rec.id).is_err(), "job should be gone");
}

#[test]
fn never_touches_non_terminal_jobs() {
    let dir = TempDir::new().unwrap();
    let engine = start_engine(dir.path());
    let rec = engine
        .submit(sample_job(), Priority::Normal, RestartPolicy::Resume)
        .unwrap();
    // Still Queued — not terminal.

    // Even asking for every status must not touch a non-terminal job.
    let candidates = engine
        .prune(
            &[
                JobStatus::Submitted,
                JobStatus::Queued,
                JobStatus::WaitingResources,
                JobStatus::Scheduled,
                JobStatus::Running,
                JobStatus::Completed,
                JobStatus::Failed,
                JobStatus::Cancelled,
            ],
            None,
            true,
        )
        .unwrap();
    assert!(candidates.is_empty(), "{candidates:?}");
    assert!(engine.job(&rec.id).is_ok());
}

#[test]
fn status_filter_excludes_non_matching_terminal_jobs() {
    let dir = TempDir::new().unwrap();
    let engine = start_engine(dir.path());
    let rec = engine
        .submit(sample_job(), Priority::Normal, RestartPolicy::Resume)
        .unwrap();
    engine.cancel(&rec.id).unwrap();

    // Asking only for Failed must not match a Cancelled job.
    let candidates = engine.prune(&[JobStatus::Failed], None, true).unwrap();
    assert!(candidates.is_empty());
    assert!(engine.job(&rec.id).is_ok());
}

#[test]
fn older_than_filter_excludes_recent_jobs() {
    let dir = TempDir::new().unwrap();
    let engine = start_engine(dir.path());
    let rec = engine
        .submit(sample_job(), Priority::Normal, RestartPolicy::Resume)
        .unwrap();
    engine.cancel(&rec.id).unwrap();

    // Just cancelled — nowhere near an hour old.
    let candidates = engine
        .prune(&[JobStatus::Cancelled], Some(3600), false)
        .unwrap();
    assert!(candidates.is_empty());

    // But it's at least 0 seconds old.
    let candidates = engine
        .prune(&[JobStatus::Cancelled], Some(0), false)
        .unwrap();
    assert_eq!(candidates.len(), 1);
}
