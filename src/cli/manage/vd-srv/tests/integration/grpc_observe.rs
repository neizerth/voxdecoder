//! gRPC transport (ADR 0007) — typed Health / GetJob / WatchJob.

#![allow(clippy::default_trait_access, clippy::field_reassign_with_default)]

use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use tempfile::TempDir;
use tokio_stream::StreamExt;
use vd_pipeline::{Capability, Job, JobInput, Step};
use vd_srv::api::grpc;
use vd_srv::api::grpc::pb::event::Payload;
use vd_srv::api::grpc::pb::event_service_client::EventServiceClient;
use vd_srv::api::grpc::pb::execution_service_client::ExecutionServiceClient;
use vd_srv::api::grpc::pb::operator_service_client::OperatorServiceClient;
use vd_srv::api::grpc::pb::{Empty, JobId, JobStatus};
use vd_srv::config::ServerConfig;
use vd_srv::engine::{TransportEndpoint, TransportStatus};
use vd_srv::store::{Priority, RestartPolicy};
use vd_srv::Engine;

fn lazy_channel(
    endpoint: &str,
    rpc_timeout: Duration,
) -> Result<tonic::transport::Channel, String> {
    tonic::transport::Endpoint::from_shared(endpoint.to_string())
        .map(|ep| {
            ep.connect_timeout(Duration::from_millis(300))
                .timeout(rpc_timeout)
                .connect_lazy()
        })
        .map_err(|e| e.to_string())
}

async fn wait_lazy_channel(endpoint: &str, rpc_timeout: Duration) -> tonic::transport::Channel {
    let mut last_err = String::new();
    for _ in 0..50 {
        match lazy_channel(endpoint, rpc_timeout) {
            Ok(channel) => return channel,
            Err(e) => {
                last_err = e;
                tokio::time::sleep(Duration::from_millis(40)).await;
            }
        }
    }
    panic!("connect failed: {last_err}");
}

fn sample_job(dir: &std::path::Path) -> Job {
    let sample = dir.join("sample.txt");
    std::fs::write(&sample, "hello world\n").unwrap();
    Job {
        version: 1,
        id: None,
        name: Some("fix".into()),
        working_dir: Some(dir.to_path_buf()),
        input: JobInput::default(),
        context: Default::default(),
        output: Default::default(),
        continue_on_error: false,
        max_parallel: Some(1),
        resources: Default::default(),
        steps: vec![{
            let mut s = Step::new(Capability::FixCasing);
            s.input = Some(sample.display().to_string());
            s.options
                .insert("overwrite".into(), vd_pipeline::ArgValue::Bool(true));
            s.into()
        }],
    }
}

fn start_grpc(engine: &Engine) -> (String, Arc<AtomicBool>, thread::JoinHandle<()>) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    drop(listener);
    let bind = addr.to_string();
    engine.set_transports(TransportStatus {
        grpc: Some(TransportEndpoint::on(format!("grpc://{bind}"))),
        http: Some(TransportEndpoint::off()),
        ..Default::default()
    });
    let stop = Arc::new(AtomicBool::new(false));
    let serve_engine = engine.clone();
    let serve_stop = Arc::clone(&stop);
    let handle = thread::spawn(move || {
        let _ = grpc::serve(&bind, serve_engine, serve_stop);
    });
    (format!("http://{addr}"), stop, handle)
}

#[test]
fn grpc_transport_health_typed() {
    let dir = TempDir::new().unwrap();
    let cfg = ServerConfig {
        workers: 1,
        ..ServerConfig::default()
    };
    let engine = Engine::start(dir.path().to_path_buf(), cfg).unwrap();
    let (endpoint, stop, handle) = start_grpc(&engine);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();

    let health = rt.block_on(async {
        let mut last_err = String::new();
        for _ in 0..50 {
            let channel = match lazy_channel(&endpoint, Duration::from_secs(2)) {
                Ok(channel) => channel,
                Err(e) => {
                    last_err = e;
                    tokio::time::sleep(Duration::from_millis(40)).await;
                    continue;
                }
            };
            let health = tokio::time::timeout(
                Duration::from_secs(2),
                OperatorServiceClient::new(channel.clone()).health(Empty {}),
            )
            .await;
            drop(channel);
            match health {
                Ok(Ok(resp)) => return resp.into_inner(),
                Ok(Err(e)) => last_err = e.to_string(),
                Err(_) => last_err = "health RPC timed out".into(),
            }
            tokio::time::sleep(Duration::from_millis(40)).await;
        }
        panic!("grpc health failed: {last_err}");
    });

    assert!(health.workers >= 1, "health={health:?}");
    assert!(!health.data_dir.is_empty());

    stop.store(true, Ordering::SeqCst);
    engine.stop();
    let _ = handle.join();
}

#[test]
fn grpc_get_job_and_watch_job_typed() {
    let dir = TempDir::new().unwrap();
    let cfg = ServerConfig {
        workers: 1,
        ..ServerConfig::default()
    };
    let engine = Engine::start(dir.path().to_path_buf(), cfg).unwrap();
    let rec = engine
        .submit(
            sample_job(dir.path()),
            Priority::Normal,
            RestartPolicy::Resume,
        )
        .unwrap();
    let (endpoint, stop, handle) = start_grpc(&engine);

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .unwrap();

    let job_id = rec.id;
    rt.block_on(async {
        let channel = wait_lazy_channel(&endpoint, Duration::from_secs(10)).await;
        let view = ExecutionServiceClient::new(channel.clone())
            .get_job(JobId { id: job_id.clone() })
            .await
            .expect("GetJob")
            .into_inner();
        assert_eq!(view.id, job_id);
        assert_ne!(view.status, JobStatus::Unspecified as i32);

        let mut stream = EventServiceClient::new(channel.clone())
            .watch_job(JobId { id: job_id })
            .await
            .expect("WatchJob")
            .into_inner();
        drop(channel);

        let mut saw_terminal = false;
        let mut n = 0usize;
        while let Some(item) = stream.next().await {
            let ev = item.expect("event");
            n += 1;
            if let Some(
                Payload::JobCompleted(_)
                | Payload::JobFinished(_)
                | Payload::JobFailed(_)
                | Payload::JobCancelled(_),
            ) = ev.payload
            {
                saw_terminal = true;
                break;
            }
            if n > 200 {
                break;
            }
        }
        assert!(n > 0, "expected at least one event");
        assert!(saw_terminal, "expected terminal job event");
    });

    stop.store(true, Ordering::SeqCst);
    engine.stop();
    let _ = handle.join();
}
