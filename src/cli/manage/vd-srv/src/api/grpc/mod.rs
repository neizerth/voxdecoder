//! Optional gRPC transport for the Runtime API (ADR 0007).
//!
//! Disabled by default. Every service maps to the same Engine / dispatch semantics
//! as HTTP and JSON-RPC. Observe path (`GetJob` / `ListJobs` / `CancelJob` /
//! `WatchJob` / `Health`) is typed for codegen; Planning + `SubmitJob` stay
//! `JsonBody` until the Job DAG is modeled in proto.
//!
//! `OperatorService::Health` is required on every transport.

mod convert;

use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};
use tokio::sync::mpsc;
use tokio_stream::wrappers::{ReceiverStream, TcpListenerStream};
use tokio_stream::Stream;
use tonic::{Request, Response, Status};

use crate::engine::Engine;
use crate::store::JobStatus;

use super::dispatch;
use super::rpc::{Id, Request as RpcRequest, Response as RpcResponse};

pub mod pb {
    #![allow(
        clippy::derive_partial_eq_without_eq,
        clippy::too_many_lines,
        clippy::must_use_candidate,
        clippy::missing_const_for_fn
    )]
    tonic::include_proto!("voxdecoder.runtime.v1");
}

use pb::event_service_server::{EventService, EventServiceServer};
use pb::execution_service_server::{ExecutionService, ExecutionServiceServer};
use pb::operator_service_server::{OperatorService, OperatorServiceServer};
use pb::planning_service_server::{PlanningService, PlanningServiceServer};
use pb::{Empty, Event, HealthResponse, JobId, JobView, JsonBody, ListJobsResponse};

#[derive(Clone)]
struct GrpcState {
    engine: Engine,
    stop: Arc<AtomicBool>,
}

/// Listen for gRPC on `bind` until `stop`.
pub fn serve(bind: &str, engine: Engine, stop: Arc<AtomicBool>) -> Result<(), String> {
    let addr: SocketAddr = bind
        .parse()
        .map_err(|e| format!("invalid grpc bind {bind}: {e}"))?;
    let state = GrpcState {
        engine,
        stop: Arc::clone(&stop),
    };

    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;

    rt.block_on(async move {
        let listener = tokio::net::TcpListener::bind(addr)
            .await
            .map_err(|e| e.to_string())?;
        let local = listener.local_addr().map_err(|e| e.to_string())?;
        eprintln!("vd-srv gRPC listening on grpc://{local}");

        let stop_flag = Arc::clone(&state.stop);
        let incoming = TcpListenerStream::new(listener);
        tonic::transport::Server::builder()
            .add_service(OperatorServiceServer::new(state.clone()))
            .add_service(PlanningServiceServer::new(state.clone()))
            .add_service(ExecutionServiceServer::new(state.clone()))
            .add_service(EventServiceServer::new(state.clone()))
            .serve_with_incoming_shutdown(incoming, async move {
                while !stop_flag.load(Ordering::SeqCst) {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
            })
            .await
            .map_err(|e| e.to_string())
    })
}

fn rpc_json(engine: &Engine, method: &str, params: Option<Value>) -> Result<Value, Box<Status>> {
    let req = RpcRequest::call(Id::number(1), method, params);
    match dispatch::handle(engine, req) {
        Some(RpcResponse {
            result: Some(v), ..
        }) => Ok(v),
        Some(RpcResponse {
            error: Some(err), ..
        }) => Err(Box::new(Status::internal(err.message))),
        Some(_) => Err(Box::new(Status::internal("empty response"))),
        None => Err(Box::new(Status::internal("notification-only"))),
    }
}

fn json_ok(v: Value) -> Result<Response<JsonBody>, Box<Status>> {
    Ok(Response::new(JsonBody {
        json: serde_json::to_string(&v).unwrap_or_else(|_| "{}".into()),
    }))
}

fn parse_body(body: &JsonBody) -> Result<Value, Box<Status>> {
    if body.json.trim().is_empty() {
        return Ok(json!({}));
    }
    serde_json::from_str(&body.json).map_err(|e| Box::new(Status::invalid_argument(e.to_string())))
}

fn engine_status(e: impl ToString) -> Status {
    let msg = e.to_string();
    if msg.contains("not found") {
        Status::not_found(msg)
    } else {
        Status::internal(msg)
    }
}

#[tonic::async_trait]
impl OperatorService for GrpcState {
    async fn health(&self, _: Request<Empty>) -> Result<Response<HealthResponse>, Status> {
        Ok(Response::new(self.health_pb()))
    }

    async fn ready(&self, _: Request<Empty>) -> Result<Response<HealthResponse>, Status> {
        Ok(Response::new(self.health_pb()))
    }

    async fn live(&self, _: Request<Empty>) -> Result<Response<JsonBody>, Status> {
        json_ok(json!({"ok": true})).map_err(|e| *e)
    }

    async fn doctor(&self, _: Request<Empty>) -> Result<Response<JsonBody>, Status> {
        let health = self.engine.health_json();
        let info = rpc_json(&self.engine, "server.info", None).map_err(|e| *e)?;
        json_ok(json!({"health": health, "server_info": info})).map_err(|e| *e)
    }

    async fn server_info(&self, _: Request<Empty>) -> Result<Response<JsonBody>, Status> {
        json_ok(rpc_json(&self.engine, "server.info", None).map_err(|e| *e)?).map_err(|e| *e)
    }
}

impl GrpcState {
    fn health_pb(&self) -> HealthResponse {
        let v = self.engine.health_json();
        let workers = v
            .get("workers")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;
        let workers_busy = v
            .get("workers_busy")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0) as u32;
        let data_dir = v
            .get("data_dir")
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        let resources = v.get("resources").cloned().unwrap_or_else(|| json!({}));
        convert::health_response(workers, workers_busy, data_dir, &resources)
    }
}

#[tonic::async_trait]
impl PlanningService for GrpcState {
    async fn plan_audio(&self, req: Request<JsonBody>) -> Result<Response<JsonBody>, Status> {
        let params = parse_body(req.get_ref()).map_err(|e| *e)?;
        json_ok(rpc_json(&self.engine, "plan.audio", Some(params)).map_err(|e| *e)?).map_err(|e| *e)
    }

    async fn plan_meeting(&self, req: Request<JsonBody>) -> Result<Response<JsonBody>, Status> {
        let params = parse_body(req.get_ref()).map_err(|e| *e)?;
        json_ok(rpc_json(&self.engine, "plan.meeting", Some(params)).map_err(|e| *e)?)
            .map_err(|e| *e)
    }
}

#[tonic::async_trait]
impl ExecutionService for GrpcState {
    async fn submit_job(&self, req: Request<JsonBody>) -> Result<Response<JsonBody>, Status> {
        let params = parse_body(req.get_ref()).map_err(|e| *e)?;
        json_ok(rpc_json(&self.engine, "job.submit", Some(params)).map_err(|e| *e)?).map_err(|e| *e)
    }

    async fn list_jobs(&self, _: Request<Empty>) -> Result<Response<ListJobsResponse>, Status> {
        let jobs = self.engine.list().map_err(engine_status)?;
        Ok(Response::new(convert::list_jobs_response(&jobs)))
    }

    async fn get_job(&self, req: Request<JobId>) -> Result<Response<JobView>, Status> {
        let id = req.into_inner().id;
        if id.is_empty() {
            return Err(Status::invalid_argument("id required"));
        }
        let rec = self.engine.job(&id).map_err(engine_status)?;
        Ok(Response::new(convert::job_record_to_view(&rec)))
    }

    async fn cancel_job(&self, req: Request<JobId>) -> Result<Response<JobView>, Status> {
        let id = req.into_inner().id;
        if id.is_empty() {
            return Err(Status::invalid_argument("id required"));
        }
        let rec = self.engine.cancel(&id).map_err(engine_status)?;
        Ok(Response::new(convert::job_record_to_view(&rec)))
    }
}

type EventStream = Pin<Box<dyn Stream<Item = Result<Event, Status>> + Send>>;

#[tonic::async_trait]
impl EventService for GrpcState {
    type WatchJobStream = EventStream;

    async fn watch_job(
        &self,
        req: Request<JobId>,
    ) -> Result<Response<Self::WatchJobStream>, Status> {
        let id = req.into_inner().id;
        if id.is_empty() {
            return Err(Status::invalid_argument("id required"));
        }
        let _ = self.engine.job(&id).map_err(engine_status)?;

        let engine = self.engine.clone();
        let stop = Arc::clone(&self.stop);
        let (tx, rx) = mpsc::channel(64);

        thread::spawn(move || {
            let mut sent = 0usize;
            loop {
                if stop.load(Ordering::SeqCst) || engine.is_stopped() {
                    break;
                }
                let Ok(events) = engine.events(&id) else {
                    break;
                };
                while sent < events.len() {
                    let ev = &events[sent];
                    let pb = convert::event_record_to_pb(ev);
                    let kind = ev.kind.as_str();
                    if tx.blocking_send(Ok(pb)).is_err() {
                        return;
                    }
                    sent += 1;
                    if matches!(
                        kind,
                        "JobCompleted" | "JobFinished" | "JobFailed" | "JobCancelled"
                    ) {
                        return;
                    }
                }
                if let Ok(rec) = engine.job(&id) {
                    if matches!(
                        rec.status,
                        JobStatus::Completed | JobStatus::Failed | JobStatus::Cancelled
                    ) && sent >= events.len()
                    {
                        break;
                    }
                }
                thread::sleep(Duration::from_millis(300));
            }
        });

        let stream: EventStream = Box::pin(ReceiverStream::new(rx));
        Ok(Response::new(stream))
    }
}
