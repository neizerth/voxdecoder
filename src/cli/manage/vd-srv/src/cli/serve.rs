//! `vd-srv serve`.

use std::fs;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crate::api;
use crate::cli::{CliError, ServeArgs};
use crate::config;
use crate::engine::{Engine, TransportEndpoint, TransportStatus};
use crate::paths;

pub fn run(args: ServeArgs) -> Result<(), CliError> {
    let mut cfg = config::load(&paths::config_path()).map_err(CliError::usage)?;
    if let Some(w) = args.workers {
        cfg.raw.workers = w;
    }
    let data = config::effective_data_dir(&cfg.raw, args.data_dir.as_deref());
    fs::create_dir_all(&data).map_err(|e| CliError::with_code(1, e.to_string()))?;

    let primary = config::effective_endpoint(
        &cfg.raw,
        &data,
        args.transport,
        args.socket.as_deref(),
        args.tcp.as_deref(),
    )
    .map_err(CliError::usage)?;

    // Optional secondary TCP listener when primary is IPC and `tcp` is configured.
    let secondary = if matches!(primary, api::Endpoint::Tcp(_)) {
        None
    } else {
        let tcp = args.tcp.as_deref().or(cfg.raw.tcp.as_deref());
        tcp.and_then(|addr| {
            api::resolve_endpoint(api::TransportKind::Tcp, None, None, Some(addr), &data).ok()
        })
    };

    let http_bind = cfg.raw.http.listen_addr(args.http.as_deref());
    let grpc_bind = cfg.raw.grpc.listen_addr(args.grpc.as_deref());

    let engine = Engine::start(data.clone(), cfg.raw.clone())
        .map_err(|e| CliError::with_code(1, e.to_string()))?;

    engine.set_transports(transport_status(
        &primary,
        secondary.as_ref(),
        http_bind.as_deref(),
        grpc_bind.as_deref(),
    ));

    fs::write(paths::pid_path(&data), std::process::id().to_string())
        .map_err(|e| CliError::with_code(1, e.to_string()))?;

    log_listen(
        &primary,
        &data,
        cfg.raw.workers,
        secondary.as_ref(),
        http_bind.as_deref(),
        grpc_bind.as_deref(),
    );

    let stop_serve = Arc::new(AtomicBool::new(false));
    let handles = spawn_listeners(
        &engine,
        &stop_serve,
        primary,
        secondary,
        http_bind,
        grpc_bind,
    );

    while !engine.is_stopped() && !stop_serve.load(Ordering::SeqCst) {
        thread::sleep(Duration::from_millis(200));
    }
    stop_serve.store(true, Ordering::SeqCst);
    engine.stop();
    for h in handles {
        let _ = h.join();
    }
    let _ = fs::remove_file(paths::pid_path(&data));
    let _ = args.foreground;
    Ok(())
}

fn transport_status(
    primary: &api::Endpoint,
    secondary: Option<&api::Endpoint>,
    http_bind: Option<&str>,
    grpc_bind: Option<&str>,
) -> TransportStatus {
    let mut transports = TransportStatus::default();
    match primary {
        api::Endpoint::Uds(p) => {
            transports.uds = Some(TransportEndpoint::on(format!("unix://{}", p.display())));
        }
        api::Endpoint::Tcp(a) => {
            transports.tcp = Some(TransportEndpoint::on(format!("tcp://{a}")));
        }
        api::Endpoint::Pipe(p) => {
            transports.uds = Some(TransportEndpoint::on(format!("pipe://{p}")));
        }
    }
    if let Some(api::Endpoint::Tcp(a)) = secondary {
        transports.tcp = Some(TransportEndpoint::on(format!("tcp://{a}")));
    }
    transports.http = Some(http_bind.map_or_else(TransportEndpoint::off, |b| {
        TransportEndpoint::on(format!("http://{b}"))
    }));
    transports.grpc = Some(grpc_bind.map_or_else(TransportEndpoint::off, |b| {
        TransportEndpoint::on(format!("grpc://{b}"))
    }));
    transports
}

fn log_listen(
    primary: &api::Endpoint,
    data: &std::path::Path,
    workers: u32,
    secondary: Option<&api::Endpoint>,
    http_bind: Option<&str>,
    grpc_bind: Option<&str>,
) {
    eprintln!(
        "vd-srv listening on {} (data {}) workers={workers}",
        primary.display(),
        data.display()
    );
    if let Some(sec) = secondary {
        eprintln!("vd-srv also listening on {}", sec.display());
    }
    if let Some(http) = http_bind {
        eprintln!("vd-srv HTTP transport on http://{http}");
    }
    if let Some(grpc) = grpc_bind {
        eprintln!("vd-srv gRPC transport on grpc://{grpc}");
    }
}

fn spawn_listeners(
    engine: &Engine,
    stop_serve: &Arc<AtomicBool>,
    primary: api::Endpoint,
    secondary: Option<api::Endpoint>,
    http_bind: Option<String>,
    grpc_bind: Option<String>,
) -> Vec<thread::JoinHandle<Result<(), String>>> {
    let mut handles = Vec::new();
    {
        let stop_flag = Arc::clone(stop_serve);
        let eng = engine.clone();
        handles.push(thread::spawn(move || {
            let r = api::serve(&primary, eng.clone(), Arc::clone(&stop_flag));
            eng.stop();
            r
        }));
    }
    if let Some(sec) = secondary {
        let stop_flag = Arc::clone(stop_serve);
        let eng = engine.clone();
        handles.push(thread::spawn(move || api::serve(&sec, eng, stop_flag)));
    }
    if let Some(bind) = http_bind {
        let stop_flag = Arc::clone(stop_serve);
        let eng = engine.clone();
        handles.push(thread::spawn(move || {
            api::http::serve(&bind, eng, stop_flag)
        }));
    }
    if let Some(bind) = grpc_bind {
        let stop_flag = Arc::clone(stop_serve);
        let eng = engine.clone();
        handles.push(thread::spawn(move || {
            api::grpc::serve(&bind, eng, stop_flag)
        }));
    }
    handles
}
