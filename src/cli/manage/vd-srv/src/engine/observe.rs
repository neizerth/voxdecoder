//! Binder that emits Node*/Artifact Runtime events while a Job runs.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};

use vd_pipeline::{Binder, ExecError, InvokeRequest, InvokeResult, SubprocessBinder};

use crate::engine::Engine;
use crate::store::{now_rfc3339, EventRecord, NodeStatus};

pub struct ObservingBinder {
    pub engine: Engine,
    pub job_id: String,
    pub inner: SubprocessBinder,
    /// Parallel branches may interleave; pair by capability + Ready status.
    pub seq: AtomicUsize,
}

impl ObservingBinder {
    pub fn new(engine: Engine, job_id: String) -> Self {
        Self {
            engine,
            job_id,
            inner: SubprocessBinder,
            seq: AtomicUsize::new(0),
        }
    }
}

impl Binder for ObservingBinder {
    fn invoke(&self, req: &InvokeRequest) -> Result<InvokeResult, ExecError> {
        let seq = self.seq.fetch_add(1, Ordering::SeqCst);
        let cap = req.capability.as_str();
        let node_id = self
            .engine
            .mark_node_started(&self.job_id, cap, req.step_id.as_deref())
            .unwrap_or_else(|| {
                req.step_id
                    .clone()
                    .unwrap_or_else(|| format!("{cap}-{seq}"))
            });

        let mut fields = BTreeMap::new();
        fields.insert(
            "capability".into(),
            serde_json::Value::String(cap.to_string()),
        );
        if let Some(id) = &req.step_id {
            fields.insert("id".into(), serde_json::Value::String(id.clone()));
        }
        fields.insert(
            "input".into(),
            serde_json::Value::String(req.input.display().to_string()),
        );
        let _ = self.engine.append_event(
            &self.job_id,
            EventRecord {
                ts: now_rfc3339(),
                kind: "NodeStarted".into(),
                node_id: Some(node_id.clone()),
                message: None,
                fields: fields.clone(),
            },
        );

        match self.inner.invoke(req) {
            Ok(result) => {
                self.record_success(cap, &node_id, &result, fields);
                Ok(result)
            }
            Err(e) => {
                self.record_failure(&node_id, &e, fields);
                Err(e)
            }
        }
    }
}

impl ObservingBinder {
    fn record_success(
        &self,
        cap: &str,
        node_id: &str,
        result: &InvokeResult,
        fields: BTreeMap<String, serde_json::Value>,
    ) {
        let mut art_fields = BTreeMap::new();
        art_fields.insert(
            "path".into(),
            serde_json::Value::String(result.primary_output.display().to_string()),
        );
        art_fields.insert(
            "capability".into(),
            serde_json::Value::String(cap.to_string()),
        );
        let _ = self.engine.append_event(
            &self.job_id,
            EventRecord {
                ts: now_rfc3339(),
                kind: "ArtifactProduced".into(),
                node_id: Some(node_id.to_string()),
                message: Some(result.primary_output.display().to_string()),
                fields: art_fields,
            },
        );
        let _ = self
            .engine
            .mark_node_finished(&self.job_id, node_id, NodeStatus::Completed, None);
        let _ = self.engine.append_event(
            &self.job_id,
            EventRecord {
                ts: now_rfc3339(),
                kind: "NodeCompleted".into(),
                node_id: Some(node_id.to_string()),
                message: None,
                fields,
            },
        );
    }

    fn record_failure(
        &self,
        node_id: &str,
        err: &ExecError,
        fields: BTreeMap<String, serde_json::Value>,
    ) {
        let msg = err.to_string();
        let _ = self.engine.mark_node_finished(
            &self.job_id,
            node_id,
            NodeStatus::Failed,
            Some(msg.clone()),
        );
        let _ = self.engine.append_event(
            &self.job_id,
            EventRecord {
                ts: now_rfc3339(),
                kind: "NodeFailed".into(),
                node_id: Some(node_id.to_string()),
                message: Some(msg),
                fields,
            },
        );
    }
}

impl Binder for &ObservingBinder {
    fn invoke(&self, req: &InvokeRequest) -> Result<InvokeResult, ExecError> {
        (*self).invoke(req)
    }
}
