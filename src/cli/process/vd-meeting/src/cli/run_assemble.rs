//! Assemble a MeetingRequest from CLI args.

use std::path::PathBuf;

use super::RunArgs;
use crate::cli::CliError;
use crate::model::{
    BuildOptions, InputRole, InputSource, MeetingModel, MeetingOutput, MeetingRequest,
};

pub(super) fn assemble_request(
    args: &RunArgs,
) -> Result<(MeetingRequest, Option<BuildOptions>), CliError> {
    let mut request = MeetingRequest {
        working_dir: args.working_dir.clone(),
        inputs: Vec::new(),
        meeting: MeetingModel::default(),
        output: MeetingOutput::default(),
    };
    let mut build = None;

    if let Some(path) = &args.meeting_file {
        let (doc_req, doc_build) =
            crate::model::load_meeting_file(path).map_err(CliError::usage)?;
        request = doc_req;
        build = doc_build;
        if request.working_dir.is_none() {
            request.working_dir.clone_from(&args.working_dir);
        }
    }

    for spec in &args.inputs {
        request.inputs.push(parse_input_spec(spec)?);
    }
    if let Some(ctx) = &args.context {
        request.inputs.push(InputSource {
            role: InputRole::Context,
            path: ctx.clone(),
            url: None,
            participant: None,
            purposes: Vec::new(),
            subtitles: None,
            provider: None,
        });
    }
    if let Some(dir) = &args.output_dir {
        request.output.dir = Some(dir.clone());
    }
    if request.inputs.is_empty() {
        return Err(CliError::usage("no inputs after assembling request"));
    }
    Ok((request, build))
}

fn parse_input_spec(spec: &str) -> Result<InputSource, CliError> {
    let mut role = None;
    let mut path = None;
    let mut url = None;
    let mut participant = None;
    let mut purposes = Vec::new();
    let mut subtitles = None;
    for part in spec.split(',') {
        let (k, v) = part
            .split_once('=')
            .ok_or_else(|| CliError::usage(format!("bad --input fragment: {part}")))?;
        match k.trim() {
            "role" => {
                role = Some(
                    InputRole::parse(v.trim())
                        .ok_or_else(|| CliError::usage(format!("unknown role: {v}")))?,
                );
            }
            "path" => path = Some(PathBuf::from(v.trim())),
            "url" => url = Some(v.trim().to_string()),
            "participant" => participant = Some(v.trim().to_string()),
            "subtitles" => subtitles = Some(v.trim().to_string()),
            "purposes" => {
                for p in v.split('|') {
                    let p = p.trim();
                    if p.is_empty() {
                        continue;
                    }
                    purposes.push(crate::model::InputPurpose::parse(p).ok_or_else(|| {
                        CliError::usage(format!(
                            "unknown purpose: {p} (expected transcript|timeline)"
                        ))
                    })?);
                }
            }
            other => {
                return Err(CliError::usage(format!("unknown --input key: {other}")));
            }
        }
    }
    let path = path.unwrap_or_default();
    if path.as_os_str().is_empty() && url.is_none() {
        return Err(CliError::usage("--input needs path=… or url=…"));
    }
    if !path.as_os_str().is_empty() && url.is_some() {
        return Err(CliError::usage("--input must not set both path and url"));
    }
    Ok(InputSource {
        role: role.ok_or_else(|| CliError::usage("--input needs role=…"))?,
        path,
        url,
        participant,
        purposes,
        subtitles,
        provider: None,
    })
}
