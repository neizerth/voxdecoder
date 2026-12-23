//! CLI flags → default Job (static pipeline — ADR 0008).
//!
//! Input resolution (`InputSource` → artifacts) happens in `vd-input` before this builder runs.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::schema::{
    ArgValue, Capability, Job, JobContext, JobInput, JobOutput, Step, TranscribeEngine,
    WorkflowNode,
};

#[derive(Debug, Clone)]
pub struct DefaultJobArgs {
    pub audio: PathBuf,
    pub engine: TranscribeEngine,
    pub model: Option<String>,
    pub device: Option<String>,
    pub flash: bool,
    /// Optional preprocess `speed` factor (e.g. 2.0–2.2). Remapped via TimeMap.
    pub speed: Option<f64>,
    pub docs: Option<PathBuf>,
    pub output_dir: Option<PathBuf>,
    pub working_dir: Option<PathBuf>,
    pub continue_on_error: bool,
    pub overwrite: bool,
    /// Generative style-polish pass (ADR 0020 Tier 2) — in the default
    /// pipeline. `None` runs it with the default strategies/model; `Some`
    /// overrides strategies/model/host. Ignored entirely when
    /// `ai_clean_enabled` is `false`.
    pub ai_clean: Option<AiCleanArgs>,
    /// On by default. `--no-ai` (vd-audio) / equivalent flag turns this off,
    /// dropping the `fix-ai` step from the pipeline entirely.
    pub ai_clean_enabled: bool,
    /// Prompt-file-driven cloud postprocess (ADR 0022) — **off by default**,
    /// explicit opt-in only (Decision 5: consent required before sending a
    /// transcript to a third-party API, unlike Tier 2's local-only default-on
    /// Ollama pass). The step itself no-ops when `prompts/` has nothing in it.
    pub cloud_postprocess: bool,
    /// On by default. `--ignore-raw` (vd-audio) turns this off. Writes
    /// `out/{stem}.raw.md` — the deterministic pipeline's own result, before
    /// any AI touches it (ADR 0023 Decision 1) — regardless of whether Tier 2
    /// / cloud postprocess also run.
    pub raw_copy_enabled: bool,
}

#[derive(Debug, Clone)]
pub struct AiCleanArgs {
    /// At least one required (ADR 0011: "select at least one ... or Skip").
    pub strategies: Vec<String>,
    pub model: Option<String>,
    pub host: Option<String>,
}

impl Default for AiCleanArgs {
    fn default() -> Self {
        Self {
            strategies: vec!["make-natural".into(), "remove-fillers".into()],
            model: None,
            host: None,
        }
    }
}

/// True when the path looks like a video container (preprocess should extract audio).
pub fn is_video_path(path: &Path) -> bool {
    matches!(
        path.extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .as_deref(),
        Some("mp4" | "mkv" | "mov" | "webm" | "avi" | "m4v" | "mpeg" | "mpg" | "flv" | "wmv")
    )
}

/// Default ASR preprocess filter chain. Video inputs get `extract-audio` first (ffmpeg).
pub fn default_preprocess_filters(input: &Path, speed: Option<f64>) -> (String, Vec<ArgValue>) {
    let video = is_video_path(input);
    let mut filters = Vec::new();
    if video {
        filters.push(filter_type("extract-audio", &[]));
    }
    filters.push(filter_type(
        "resample",
        &[("rate", ArgValue::Number(16_000.0))],
    ));
    filters.push(filter_type("mono", &[]));
    if let Some(factor) = speed {
        filters.push(filter_type(
            "speed",
            &[("factor", ArgValue::Number(factor))],
        ));
    }
    filters.push(filter_type("trim-silence", &[]));
    filters.push(filter_type("normalize", &[]));
    let provider = if video {
        "ffmpeg".into()
    } else {
        "stub".into()
    };
    (provider, filters)
}

/// Default audio Job from a **resolved** audio artifact path.
///
/// Pipeline is static: preprocess → transcribe → prepare-context → fix-*.
pub fn default_job(args: &DefaultJobArgs) -> Job {
    let mut steps: Vec<WorkflowNode> = vec![
        Step {
            id: Some("prepared".into()),
            options: default_preprocess_opts(args),
            ..Step::new(Capability::Preprocess)
        }
        .into(),
        Step {
            id: Some("transcript".into()),
            input: Some("prepared".into()),
            options: default_transcribe_opts(args),
            ..Step::new(Capability::Transcribe)
        }
        .into(),
    ];

    steps.push(Step::new(Capability::PrepareContext).into());
    push_default_fix_steps(&mut steps, args.overwrite);
    let resources = push_default_optional_steps(&mut steps, args);

    Job {
        version: 1,
        id: None,
        name: None,
        working_dir: args.working_dir.clone(),
        input: JobInput {
            audio: Some(args.audio.clone()),
        },
        context: JobContext {
            docs: args.docs.clone(),
            assets: None,
        },
        output: JobOutput {
            dir: args.output_dir.clone(),
        },
        continue_on_error: args.continue_on_error,
        max_parallel: None,
        resources,
        steps,
    }
}

fn default_preprocess_opts(args: &DefaultJobArgs) -> BTreeMap<String, ArgValue> {
    let (provider, filters) = default_preprocess_filters(&args.audio, args.speed);
    let mut preprocess_opts = BTreeMap::new();
    preprocess_opts.insert("provider".into(), ArgValue::String(provider));
    preprocess_opts.insert("filters".into(), ArgValue::List(filters));
    if args.overwrite {
        preprocess_opts.insert("overwrite".into(), ArgValue::Bool(true));
    }
    preprocess_opts
}

fn default_transcribe_opts(args: &DefaultJobArgs) -> BTreeMap<String, ArgValue> {
    let mut options = BTreeMap::new();
    options.insert(
        "engine".into(),
        ArgValue::String(args.engine.as_str().into()),
    );
    if let Some(m) = &args.model {
        options.insert("model".into(), ArgValue::String(m.clone()));
    }
    let device = args.device.clone().or_else(default_transcribe_device);
    if let Some(d) = device {
        options.insert("device".into(), ArgValue::String(d));
    }
    if args.flash {
        options.insert("flash".into(), ArgValue::Bool(true));
    }
    if args.overwrite {
        options.insert("overwrite".into(), ArgValue::Bool(true));
    }
    options
}

fn push_default_optional_steps(
    steps: &mut Vec<WorkflowNode>,
    args: &DefaultJobArgs,
) -> BTreeMap<String, u32> {
    if args.raw_copy_enabled {
        steps.push(
            Step {
                options: snapshot_opts("raw"),
                ..Step::new(Capability::SnapshotOutput)
            }
            .into(),
        );
    }

    let mut resources = BTreeMap::new();
    if args.ai_clean_enabled {
        let ai = args.ai_clean.clone().unwrap_or_default();
        let mut options = overwrite_opts(args.overwrite);
        options.insert(
            "strategies".into(),
            ArgValue::Strings(ai.strategies.clone()),
        );
        if let Some(model) = &ai.model {
            options.insert("model".into(), ArgValue::String(model.clone()));
        }
        if let Some(host) = &ai.host {
            options.insert("host".into(), ArgValue::String(host.clone()));
        }
        steps.push(
            Step {
                options,
                resource: Some("llm".into()),
                ..Step::new(Capability::FixAi)
            }
            .into(),
        );
        resources.insert("llm".into(), 1);
        steps.push(
            Step {
                options: snapshot_opts("ai"),
                ..Step::new(Capability::SnapshotOutput)
            }
            .into(),
        );
    }
    if args.cloud_postprocess {
        steps.push(
            Step {
                options: overwrite_opts(args.overwrite),
                resource: Some("cloud_llm".into()),
                ..Step::new(Capability::CloudPostprocess)
            }
            .into(),
        );
        resources.insert("cloud_llm".into(), 1);
    }
    resources
}

fn push_default_fix_steps(steps: &mut Vec<WorkflowNode>, overwrite: bool) {
    steps.push(
        Step {
            input: Some("transcript".into()),
            options: overwrite_opts(overwrite),
            ..Step::new(Capability::FixCasing)
        }
        .into(),
    );
    for capability in [
        Capability::FixAsr,
        Capability::FixDisfluency,
        Capability::FixTerms,
        Capability::FixLayout,
    ] {
        steps.push(
            Step {
                options: overwrite_opts(overwrite),
                ..Step::new(capability)
            }
            .into(),
        );
    }
}

fn default_transcribe_device() -> Option<String> {
    #[cfg(target_os = "macos")]
    {
        Some("metal".into())
    }
    #[cfg(not(target_os = "macos"))]
    {
        None
    }
}

fn filter_type(op: &str, extra: &[(&str, ArgValue)]) -> ArgValue {
    let mut m = BTreeMap::new();
    m.insert("type".into(), ArgValue::String(op.into()));
    for (k, v) in extra {
        m.insert((*k).into(), v.clone());
    }
    ArgValue::Map(m)
}

fn overwrite_opts(overwrite: bool) -> BTreeMap<String, ArgValue> {
    let mut o = BTreeMap::new();
    if overwrite {
        o.insert("overwrite".into(), ArgValue::Bool(true));
    }
    o
}

fn snapshot_opts(label: &str) -> BTreeMap<String, ArgValue> {
    let mut o = BTreeMap::new();
    o.insert("label".into(), ArgValue::String(label.into()));
    o
}
