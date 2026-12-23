//! Request building and dry-run printing for `vd-postprocess run`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{CliError, RunArgs};
use crate::config;
use crate::postprocess::{self, ArtifactBinding, PostprocessRequest, RunnerSpec};
use crate::status;

pub(super) fn build_request(
    args: &RunArgs,
    file_cfg: &config::FileConfig,
) -> Result<(PostprocessRequest, String, Option<String>), CliError> {
    let mut inputs = BTreeMap::new();
    for spec in &args.inputs {
        let (name, path, artifact) = parse_input(spec)?;
        inputs.insert(
            name,
            ArtifactBinding {
                path: PathBuf::from(path),
                artifact,
                format: None,
            },
        );
    }
    if let Some(path) = &args.input_file {
        inputs
            .entry("input".into())
            .or_insert_with(|| ArtifactBinding {
                path: path.clone(),
                artifact: Some("input".into()),
                format: None,
            });
    }
    if inputs.is_empty() {
        return Err(CliError::usage("no inputs specified"));
    }

    let mut variables = BTreeMap::new();
    for spec in &args.vars {
        let (k, v) = parse_kv(spec, "var")?;
        variables.insert(k, v);
    }

    // CLI > Config > Recipe (Recipe applied in plan). Empty type ⇒ leave for recipe / stub fallback.
    let runner_type = args
        .runner
        .clone()
        .or(file_cfg.runner_type.clone())
        .unwrap_or_default();
    let model = args.model.clone().or(file_cfg.runner_model.clone());
    let req = PostprocessRequest {
        inputs,
        recipes: args.recipes.clone(),
        runner: RunnerSpec {
            r#type: runner_type.clone(),
            model: model.clone(),
            ..Default::default()
        },
        variables,
        output_dir: args.output_dir.clone(),
        overwrite: args.overwrite,
    };
    Ok((req, runner_type, model))
}

pub(super) fn print_plan(
    req: &PostprocessRequest,
    json: bool,
    progress: &vd_progress::Progress,
) -> Result<(), CliError> {
    let plan =
        postprocess::plan(req).map_err(|e| CliError::with_code(e.exit_code(), e.to_string()))?;
    status::emit_phase(progress, "planned", 100);
    if json {
        println!(
            "{}",
            serde_json::to_string_pretty(&plan)
                .map_err(|e| CliError::with_code(1, e.to_string()))?
        );
    } else {
        println!(
            "{}",
            serde_yaml::to_string(&plan).map_err(|e| CliError::with_code(1, e.to_string()))?
        );
    }
    Ok(())
}

pub(super) fn print_outputs(result: &postprocess::PostprocessResult) {
    for rr in &result.results {
        for o in &rr.outputs {
            println!("{}: {}", o.id, o.path.display());
        }
    }
}

fn parse_input(spec: &str) -> Result<(String, String, Option<String>), CliError> {
    // name.artifact=path  OR  name=path
    let (k, v) = spec
        .split_once('=')
        .ok_or_else(|| CliError::usage(format!("bad --input (expected name=path): {spec}")))?;
    let k = k.trim();
    let v = v.trim();
    if k.is_empty() || v.is_empty() {
        return Err(CliError::usage(format!("bad --input: {spec}")));
    }
    if let Some(name) = k.strip_suffix(".artifact") {
        return Ok((name.to_string(), v.to_string(), Some(v.to_string())));
    }
    Ok((k.to_string(), v.to_string(), Some(k.to_string())))
}

fn parse_kv(spec: &str, kind: &str) -> Result<(String, String), CliError> {
    let (k, v) = spec
        .split_once('=')
        .ok_or_else(|| CliError::usage(format!("bad --{kind} (expected key=value): {spec}")))?;
    let k = k.trim();
    let v = v.trim();
    if k.is_empty() || v.is_empty() {
        return Err(CliError::usage(format!("bad --{kind}: {spec}")));
    }
    Ok((k.to_string(), v.to_string()))
}
