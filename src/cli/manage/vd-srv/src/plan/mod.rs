//! Runtime-owned domain request planning (resolve via `vd-input`, then plan).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
pub use vd_input::InputSource;
use vd_input::{resolve, ResolveContext, SubtitlePolicy};
use vd_meeting::{
    plan_job, BuildOptions, InputPurpose, InputRole, MeetingModel, MeetingOutput, MeetingRequest,
    TranscribeDefaults,
};
use vd_pipeline::{default_job, AiCleanArgs, DefaultJobArgs, Job, TranscribeEngine};

use crate::store::JobStore;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioRequest {
    pub audio: InputSource,
    #[serde(default)]
    pub engine: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub device: Option<String>,
    #[serde(default)]
    pub flash: bool,
    #[serde(default)]
    pub speed: Option<f64>,
    #[serde(default)]
    pub subtitles: Option<String>,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub docs: Option<PathBuf>,
    /// Named Context bundle(s) from `vdctl context add` (ADR 0021). Layers on top of
    /// `docs`, not a replacement — see `resolve_named_context`. Requires `working_dir`
    /// (there's no server-side cwd equivalent to anchor `.voxdecoder/contexts/` against).
    #[serde(default)]
    pub context: Vec<String>,
    #[serde(default)]
    pub output_dir: Option<PathBuf>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub continue_on_error: bool,
    #[serde(default = "default_true")]
    pub overwrite: bool,
    /// Generative style-polish pass (ADR 0020 Tier 2) overrides — `None`/absent
    /// runs it with default strategies/model. Ignored when `no_ai` is set.
    #[serde(default)]
    pub ai_clean: Option<AiCleanRequest>,
    /// On by default. `true` drops the `fix-ai` step from the pipeline entirely.
    #[serde(default)]
    pub no_ai: bool,
    /// Prompt-file-driven cloud postprocess (ADR 0022) — **off by default**,
    /// explicit opt-in required (Decision 5: consent before sending a
    /// transcript to a third-party API). `true` adds the step; it no-ops on
    /// its own when `prompts/` next to the audio has nothing in it.
    #[serde(default)]
    pub cloud_postprocess: bool,
    /// On by default. `true` skips writing `out/{stem}.raw.md` (ADR 0023
    /// Decision 1) — the deterministic pipeline's own result, before any AI
    /// touches it.
    #[serde(default)]
    pub no_raw: bool,
}

/// `strategies` must be non-empty when `ai_clean` is set at all — ADR 0011: "select at
/// least one ... or Skip for none." Omitting the whole `ai_clean` object *is* Skip.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiCleanRequest {
    pub strategies: Vec<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub host: Option<String>,
}

/// Resolve `context` names (+ `docs`) into the single `docs` path to pass into
/// `DefaultJobArgs`/`MeetingRequest`. Shared by `plan_audio` and `materialize_meeting`.
fn resolve_named_context(
    context: &[String],
    docs: Option<&Path>,
    working_dir: Option<&Path>,
) -> Result<Option<PathBuf>, PlanError> {
    if context.is_empty() {
        return Ok(docs.map(Path::to_path_buf));
    }
    let root = working_dir.ok_or_else(|| {
        PlanError::InvalidInput(
            "context requires working_dir (no server-side cwd to locate .voxdecoder/contexts/)"
                .into(),
        )
    })?;
    let voxdecoder_dir = root.join(vd_artifact::paths::DEFAULT_PROJECT_DIR_NAME);
    vd_context::resolve_docs(&voxdecoder_dir, context, docs).map_err(|e| match e {
        vd_context::ResolveError::NotFound(..) => PlanError::InvalidInput(e.to_string()),
        vd_context::ResolveError::Merge(_) => PlanError::Io(e.to_string()),
    })
}

fn default_true() -> bool {
    true
}

type ArtifactLookup<'a> = Box<dyn Fn(&str) -> Result<PathBuf, String> + 'a>;

fn lookup(store: Option<&JobStore>) -> Option<ArtifactLookup<'_>> {
    let store = store?;
    Some(Box::new(move |id: &str| {
        store.resolve_artifact(id).map_err(|e| e.to_string())
    }))
}

pub fn plan_audio(
    request: &AudioRequest,
    data_dir: &Path,
    store: Option<&JobStore>,
) -> Result<Job, PlanError> {
    if let Some(speed) = request.speed {
        if !(0.25..=4.0).contains(&speed) {
            return Err(PlanError::InvalidInput(format!(
                "speed must be between 0.25 and 4.0 (got {speed})"
            )));
        }
    }

    let mut ctx = ResolveContext::new(data_dir);
    ctx.overwrite = request.overwrite;
    ctx.provider_hint = request.provider.as_deref();
    if let Some(s) = &request.subtitles {
        ctx.subtitles = SubtitlePolicy::parse(s).map_err(PlanError::InvalidInput)?;
    }

    let boxed = lookup(store);
    let lookup_ref = boxed
        .as_ref()
        .map(|b| b.as_ref() as &dyn Fn(&str) -> Result<PathBuf, String>);
    let resolved = resolve(&request.audio, &ctx, lookup_ref)
        .map_err(|e| PlanError::InvalidInput(e.to_string()))?;
    let audio = resolved
        .require_audio()
        .map_err(|e| PlanError::InvalidInput(e.to_string()))?
        .clone();

    let engine = match request.engine.as_deref() {
        Some(engine) => TranscribeEngine::parse(engine).ok_or_else(|| {
            PlanError::InvalidInput(format!("unknown transcription engine: {engine}"))
        })?,
        None => TranscribeEngine::Gigaam,
    };

    let docs = resolve_named_context(
        &request.context,
        request.docs.as_deref(),
        request.working_dir.as_deref(),
    )?;
    let ai_clean = resolve_ai_clean(request.ai_clean.as_ref())?;

    Ok(default_job(&DefaultJobArgs {
        audio,
        engine,
        model: request.model.clone(),
        device: request.device.clone(),
        flash: request.flash,
        speed: request.speed,
        docs,
        output_dir: request.output_dir.clone(),
        working_dir: request.working_dir.clone(),
        continue_on_error: request.continue_on_error,
        overwrite: request.overwrite,
        ai_clean,
        ai_clean_enabled: !request.no_ai,
        cloud_postprocess: request.cloud_postprocess,
        raw_copy_enabled: !request.no_raw,
    }))
}

/// `ai_clean: Some({strategies: []})` is a caller mistake, not "Skip" (Skip is
/// omitting `ai_clean` entirely) — reject it clearly instead of silently
/// running `vd-fix-ai` with nothing to do.
fn resolve_ai_clean(req: Option<&AiCleanRequest>) -> Result<Option<AiCleanArgs>, PlanError> {
    let Some(req) = req else { return Ok(None) };
    if req.strategies.is_empty() {
        return Err(PlanError::InvalidInput(
            "ai_clean.strategies must be non-empty when ai_clean is set (omit ai_clean entirely to skip)".into(),
        ));
    }
    Ok(Some(AiCleanArgs {
        strategies: req.strategies.clone(),
        model: req.model.clone(),
        host: req.host.clone(),
    }))
}

/// Runtime-facing meeting input: role + shared InputSource fields.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingInput {
    pub role: InputRole,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub path: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uri: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub artifact: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blob: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub participant: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub purposes: Vec<InputPurpose>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub subtitles: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<String>,
}

impl MeetingInput {
    fn to_wire_source(&self) -> InputSource {
        InputSource {
            path: self.path.clone(),
            uri: self.uri.clone(),
            url: self.url.clone(),
            artifact: self.artifact.clone(),
            blob: self.blob.clone(),
        }
    }

    fn to_meeting_source(
        &self,
        data_dir: &Path,
        store: Option<&JobStore>,
    ) -> Result<vd_meeting::InputSource, PlanError> {
        let wire = self.to_wire_source();
        wire.validate_xor()
            .map_err(|e| PlanError::InvalidInput(e.to_string()))?;

        if self.role == InputRole::Context {
            if wire.as_url().is_some() {
                return Err(PlanError::InvalidInput(
                    "context inputs cannot use url (use path/uri for docs)".into(),
                ));
            }
            let boxed = lookup(store);
            let lookup_ref = boxed
                .as_ref()
                .map(|b| b.as_ref() as &dyn Fn(&str) -> Result<PathBuf, String>);
            let resolved = resolve(&wire, &ResolveContext::new(data_dir), lookup_ref)
                .map_err(|e| PlanError::InvalidInput(e.to_string()))?;
            let path = resolved
                .audio
                .or(resolved.metadata)
                .ok_or_else(|| PlanError::InvalidInput("context input unresolved".into()))?;
            return Ok(vd_meeting::InputSource {
                role: self.role,
                path,
                url: None,
                participant: self.participant.clone(),
                purposes: self.purposes.clone(),
                subtitles: None,
                provider: None,
            });
        }

        if wire.as_url().is_some() {
            return Ok(vd_meeting::InputSource {
                role: self.role,
                path: PathBuf::new(),
                url: wire.url.clone(),
                participant: self.participant.clone(),
                purposes: self.purposes.clone(),
                subtitles: self.subtitles.clone(),
                provider: self.provider.clone(),
            });
        }

        let boxed = lookup(store);
        let lookup_ref = boxed
            .as_ref()
            .map(|b| b.as_ref() as &dyn Fn(&str) -> Result<PathBuf, String>);
        let resolved = resolve(&wire, &ResolveContext::new(data_dir), lookup_ref)
            .map_err(|e| PlanError::InvalidInput(e.to_string()))?;
        Ok(vd_meeting::InputSource {
            role: self.role,
            path: resolved
                .require_audio()
                .map_err(|e| PlanError::InvalidInput(e.to_string()))?
                .clone(),
            url: None,
            participant: self.participant.clone(),
            purposes: self.purposes.clone(),
            subtitles: None,
            provider: None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MeetingPlanRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub working_dir: Option<PathBuf>,
    #[serde(default)]
    pub inputs: Vec<MeetingInput>,
    #[serde(default)]
    pub meeting: MeetingModel,
    #[serde(default)]
    pub output: MeetingOutput,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub audio: Option<InputSource>,
    #[serde(default)]
    pub options: BuildOptions,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub engine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub device: Option<String>,
    /// Preprocess playback speed (e.g. 1.5 / 2.0 / 2.2). Remapped via TimeMap.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speed: Option<f64>,
    /// Accompanying documents (folder or file) → `role: context` for prepare-context / fix-*.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub docs: Option<PathBuf>,
    /// Named Context bundle(s) from `vdctl context add` (ADR 0021), repeatable — each
    /// becomes its own `role: context` input alongside `docs`. Requires `working_dir`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub context: Vec<String>,
    /// Overwrite existing prepared / transcript / meeting artifacts (default false = reuse).
    #[serde(default)]
    pub overwrite: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub meeting_yaml: Option<String>,
}

pub fn plan_meeting(
    request: &MeetingPlanRequest,
    data_dir: &Path,
    store: Option<&JobStore>,
) -> Result<Job, PlanError> {
    let (meeting_req, mut options) = materialize_meeting(request, data_dir, store)?;
    if request.overwrite {
        options.transcribe.overwrite = true;
    }
    if request.engine.is_some()
        || request.model.is_some()
        || request.device.is_some()
        || request.speed.is_some()
    {
        options.transcribe = TranscribeDefaults {
            engine: request.engine.clone().or(options.transcribe.engine),
            model: request.model.clone().or(options.transcribe.model),
            device: request.device.clone().or(options.transcribe.device),
            speed: request.speed.or(options.transcribe.speed),
            overwrite: options.transcribe.overwrite,
        };
    }
    if let Some(factor) = options.transcribe.speed {
        if !(0.25..=4.0).contains(&factor) {
            return Err(PlanError::InvalidInput(format!(
                "speed must be between 0.25 and 4.0 (got {factor})"
            )));
        }
    }
    plan_job(&meeting_req, &options).map_err(|e| PlanError::InvalidInput(e.to_string()))
}

fn materialize_meeting(
    request: &MeetingPlanRequest,
    data_dir: &Path,
    store: Option<&JobStore>,
) -> Result<(MeetingRequest, BuildOptions), PlanError> {
    if let Some(raw) = request
        .document
        .as_deref()
        .or(request.meeting_yaml.as_deref())
    {
        let (meeting, options) = parse_meeting_document(raw)?;
        return Ok((meeting, options.unwrap_or_else(|| request.options.clone())));
    }

    let mut inputs = Vec::with_capacity(request.inputs.len().max(1));
    for input in &request.inputs {
        inputs.push(input.to_meeting_source(data_dir, store)?);
    }
    if inputs.is_empty() {
        inputs.push(room_from_audio(request, data_dir, store)?);
    }
    attach_docs(&mut inputs, request.docs.as_ref());
    attach_named_contexts(&mut inputs, request)?;

    Ok((
        MeetingRequest {
            working_dir: request.working_dir.clone(),
            inputs,
            meeting: request.meeting.clone(),
            output: request.output.clone(),
        },
        request.options.clone(),
    ))
}

fn room_from_audio(
    request: &MeetingPlanRequest,
    data_dir: &Path,
    store: Option<&JobStore>,
) -> Result<vd_meeting::InputSource, PlanError> {
    let audio = request.audio.as_ref().ok_or_else(|| {
        PlanError::InvalidInput("meeting requires inputs, audio, document, or meeting_yaml".into())
    })?;
    audio
        .validate_xor()
        .map_err(|e| PlanError::InvalidInput(e.to_string()))?;
    if let Some(url) = audio.as_url() {
        return Ok(vd_meeting::InputSource {
            role: InputRole::Room,
            path: PathBuf::new(),
            url: Some(url.to_string()),
            participant: None,
            purposes: Vec::new(),
            subtitles: None,
            provider: None,
        });
    }
    let boxed = lookup(store);
    let lookup_ref = boxed
        .as_ref()
        .map(|b| b.as_ref() as &dyn Fn(&str) -> Result<PathBuf, String>);
    let resolved = resolve(audio, &ResolveContext::new(data_dir), lookup_ref)
        .map_err(|e| PlanError::InvalidInput(e.to_string()))?;
    Ok(vd_meeting::InputSource {
        role: InputRole::Room,
        path: resolved
            .require_audio()
            .map_err(|e| PlanError::InvalidInput(e.to_string()))?
            .clone(),
        url: None,
        participant: None,
        purposes: Vec::new(),
        subtitles: None,
        provider: None,
    })
}

fn attach_docs(inputs: &mut Vec<vd_meeting::InputSource>, docs: Option<&PathBuf>) {
    let Some(docs) = docs else {
        return;
    };
    if inputs.iter().any(|i| i.role == InputRole::Context) {
        return;
    }
    inputs.push(vd_meeting::InputSource {
        role: InputRole::Context,
        path: docs.clone(),
        url: None,
        participant: None,
        purposes: Vec::new(),
        subtitles: None,
        provider: None,
    });
}

fn attach_named_contexts(
    inputs: &mut Vec<vd_meeting::InputSource>,
    request: &MeetingPlanRequest,
) -> Result<(), PlanError> {
    if request.context.is_empty() {
        return Ok(());
    }
    let root = request.working_dir.as_deref().ok_or_else(|| {
        PlanError::InvalidInput(
            "context requires working_dir (no server-side cwd to locate .voxdecoder/contexts/)"
                .into(),
        )
    })?;
    let voxdecoder_dir = root.join(vd_artifact::paths::DEFAULT_PROJECT_DIR_NAME);
    for name in &request.context {
        let slug = vd_context::slugify(name);
        let dir = vd_context::contexts_root(&voxdecoder_dir).join(&slug);
        if !dir.is_dir() {
            return Err(PlanError::InvalidInput(format!(
                "context '{name}' not found (looked for {}) — run `vdctl context list`",
                dir.display()
            )));
        }
        inputs.push(vd_meeting::InputSource {
            role: InputRole::Context,
            path: dir,
            url: None,
            participant: None,
            purposes: Vec::new(),
            subtitles: None,
            provider: None,
        });
    }
    Ok(())
}

fn parse_meeting_document(raw: &str) -> Result<(MeetingRequest, Option<BuildOptions>), PlanError> {
    use vd_meeting::model::MeetingDocument;

    let trimmed = raw.trim_start();
    let doc: MeetingDocument = if trimmed.starts_with('{') {
        serde_json::from_str(trimmed).map_err(|e| PlanError::InvalidInput(e.to_string()))?
    } else {
        serde_yaml::from_str(raw).map_err(|e| PlanError::InvalidInput(e.to_string()))?
    };
    if doc.version != 1 {
        return Err(PlanError::InvalidInput(format!(
            "unsupported meeting document version: {}",
            doc.version
        )));
    }
    if doc.inputs.is_empty() {
        return Err(PlanError::InvalidInput(
            "meeting document has no inputs".into(),
        ));
    }
    let build = doc.build.clone();
    Ok((doc.into_request(), build))
}

pub fn wants_execute(params: &serde_json::Value) -> bool {
    params
        .get("execute")
        .or_else(|| params.get("run"))
        .and_then(serde_json::Value::as_bool)
        .unwrap_or(true)
}

#[derive(Debug, thiserror::Error)]
pub enum PlanError {
    #[error("{0}")]
    InvalidInput(String),
    #[error("{0}")]
    Io(String),
}
