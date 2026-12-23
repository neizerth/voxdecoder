//! `plan.classify` — non-media attachments must never get a Room/Participant role.

use tempfile::TempDir;
use vd_srv::api::dispatch;
use vd_srv::api::rpc::{Id, Request};
use vd_srv::config::ServerConfig;
use vd_srv::Engine;

#[test]
fn non_media_paths_come_back_as_context_paths_not_classified() {
    let dir = TempDir::new().unwrap();
    let cfg = ServerConfig {
        workers: 1,
        ..ServerConfig::default()
    };
    let engine = Engine::start(dir.path().to_path_buf(), cfg).unwrap();

    let req = Request::call(
        Id::number(1),
        "plan.classify",
        Some(serde_json::json!({
            "paths": ["meeting_mix.wav", "agenda.pdf", "Игорь.wav", "glossary.docx"]
        })),
    );
    let resp = dispatch::handle(&engine, req).unwrap();
    let result = resp.result.expect("plan.classify must succeed");

    let classified = result["classified"].as_array().unwrap();
    assert_eq!(
        classified.len(),
        2,
        "only media paths get classified: {result}"
    );

    let context_paths = result["context_paths"].as_array().unwrap();
    let context_strs: Vec<&str> = context_paths.iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(context_strs, vec!["agenda.pdf", "glossary.docx"]);

    engine.stop();
}
