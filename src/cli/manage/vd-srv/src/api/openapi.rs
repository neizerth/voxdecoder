//! OpenAPI 3.0 description generated from the HTTP Runtime API surface (ADR 0007).

use serde_json::{json, Value};

/// OpenAPI document for the HTTP transport. Single source for `/openapi.json`.
pub fn document() -> Value {
    json!({
        "openapi": "3.0.3",
        "info": {
            "title": "VoxDecoder Runtime API",
            "version": "0.1",
            "description": "HTTP transport for the Runtime API (ADR 0006 / 0007). Semantics match JSON-RPC and gRPC."
        },
        "paths": paths()
    })
}

fn paths() -> Value {
    let mut paths = serde_json::Map::new();
    merge_paths(&mut paths, operator_paths());
    merge_paths(&mut paths, planning_paths());
    merge_paths(&mut paths, job_paths());
    Value::Object(paths)
}

fn merge_paths(dst: &mut serde_json::Map<String, Value>, src: Value) {
    if let Value::Object(map) = src {
        dst.extend(map);
    }
}

fn operator_get(summary: &str, description: &str) -> Value {
    json!({
        "get": {
            "tags": ["Operator"],
            "summary": summary,
            "responses": { "200": { "description": description } }
        }
    })
}

fn operator_paths() -> Value {
    json!({
        "/live": operator_get("Liveness probe", "Alive"),
        "/ready": operator_get("Readiness probe (same payload as /health)", "Ready"),
        "/health": operator_get("Runtime health (required on every transport)", "Health snapshot"),
        "/doctor": operator_get("Deep health + server_info", "Doctor report"),
        "/server_info": operator_get("Runtime discovery including transports", "Server info"),
        "/openapi.json": operator_get("OpenAPI 3.0 JSON", "OpenAPI document"),
        "/openapi.yaml": operator_get("OpenAPI 3.0 YAML", "OpenAPI document"),
        "/docs": operator_get("Minimal API docs landing page", "HTML")
    })
}

fn planning_paths() -> Value {
    json!({
        "/planning/audio": {
            "post": {
                "tags": ["Planning"],
                "summary": "Plan / submit audio Job",
                "responses": { "200": { "description": "Job or plan" } }
            }
        },
        "/planning/meeting": {
            "post": {
                "tags": ["Planning"],
                "summary": "Plan / submit meeting Job",
                "responses": { "200": { "description": "Job or plan" } }
            }
        }
    })
}

fn job_id_param() -> Value {
    json!([{
        "name": "id",
        "in": "path",
        "required": true,
        "schema": { "type": "string" }
    }])
}

fn job_paths() -> Value {
    json!({
        "/jobs": {
            "get": {
                "tags": ["Execution"],
                "summary": "List Jobs",
                "responses": { "200": { "description": "Job list" } }
            },
            "post": {
                "tags": ["Execution"],
                "summary": "Submit Job",
                "responses": { "200": { "description": "Submitted Job" } }
            }
        },
        "/jobs/{id}": {
            "get": {
                "tags": ["Execution"],
                "summary": "Job status",
                "parameters": job_id_param(),
                "responses": { "200": { "description": "Job record" } }
            }
        },
        "/jobs/{id}/cancel": {
            "post": {
                "tags": ["Execution"],
                "summary": "Cancel Job",
                "parameters": job_id_param(),
                "responses": { "200": { "description": "Cancelled Job" } }
            }
        },
        "/jobs/{id}/artifacts": {
            "get": {
                "tags": ["Execution"],
                "summary": "List Job artifacts",
                "parameters": job_id_param(),
                "responses": { "200": { "description": "Artifact list" } }
            }
        },
        "/jobs/{id}/events": {
            "get": {
                "tags": ["Events"],
                "summary": "Job event stream (SSE)",
                "parameters": job_id_param(),
                "responses": { "200": { "description": "text/event-stream" } }
            }
        }
    })
}

pub fn yaml() -> Result<String, String> {
    serde_yaml::to_string(&document()).map_err(|e| e.to_string())
}

pub fn docs_html() -> String {
    r#"<!DOCTYPE html>
<html lang="en">
<head><meta charset="utf-8"><title>VoxDecoder Runtime API</title></head>
<body>
<h1>VoxDecoder Runtime API</h1>
<p>HTTP transport (ADR 0006 / 0007). Machine-readable OpenAPI:</p>
<ul>
<li><a href="/openapi.json">/openapi.json</a></li>
<li><a href="/openapi.yaml">/openapi.yaml</a></li>
<li><a href="/health">/health</a></li>
</ul>
</body>
</html>
"#
    .into()
}
