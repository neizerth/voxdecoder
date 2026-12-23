//! Per-input normalization for meeting plans.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use super::normalize::{
    prefer_original_script, resolve_path, resolve_purposes, sanitize_id, slugify, unique_id,
    validate_source, ResolvedInput,
};
use super::PlanError;
use crate::model::{DiarizationEnabled, InputRole, InputSource};

pub(super) struct NormalizeIds<'a> {
    pub used_ids: &'a mut HashSet<String>,
    pub track_idx: &'a mut u32,
    pub has_room: &'a mut bool,
    pub has_context: &'a mut bool,
}

pub(super) fn normalize_one_input(
    src: &InputSource,
    working_dir: &Path,
    has_participant: bool,
    diarization: DiarizationEnabled,
    ids: NormalizeIds<'_>,
) -> Result<ResolvedInput, PlanError> {
    let NormalizeIds {
        used_ids,
        track_idx,
        has_room,
        has_context,
    } = ids;
    validate_source(src)?;
    let url = src
        .url
        .as_deref()
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(str::to_string);
    let path = if url.is_some() {
        PathBuf::new()
    } else {
        resolve_path(working_dir, &src.path)
    };
    let purposes = resolve_purposes(src, has_participant, diarization)?;
    let branch_id = branch_id_for(
        src,
        url.as_deref(),
        &path,
        used_ids,
        track_idx,
        has_room,
        has_context,
    );
    let display_name = display_name_for(src, &path);
    Ok(ResolvedInput {
        role: src.role,
        path,
        url,
        subtitles: src.subtitles.clone(),
        participant: src.participant.clone(),
        purposes,
        branch_id,
        display_name,
    })
}

fn branch_id_for(
    src: &InputSource,
    url: Option<&str>,
    path: &Path,
    used_ids: &mut HashSet<String>,
    track_idx: &mut u32,
    has_room: &mut bool,
    has_context: &mut bool,
) -> String {
    match src.role {
        InputRole::Room => {
            *has_room = true;
            unique_id("room", used_ids)
        }
        InputRole::Participant => {
            let base = src
                .participant
                .clone()
                .or_else(|| {
                    url.map_or_else(
                        || {
                            path.file_stem()
                                .and_then(|s| s.to_str())
                                .map(str::to_string)
                        },
                        |u| Some(slugify(u)),
                    )
                })
                .unwrap_or_else(|| {
                    let id = format!("track-{track_idx}");
                    *track_idx += 1;
                    id
                });
            sanitize_id(&base, used_ids)
        }
        InputRole::Context => {
            *has_context = true;
            unique_id("context", used_ids)
        }
    }
}

fn display_name_for(src: &InputSource, path: &Path) -> Option<String> {
    match src.role {
        InputRole::Participant => {
            let from_participant = src
                .participant
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty());
            let from_stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(str::trim)
                .filter(|s| !s.is_empty());
            prefer_original_script(from_participant, from_stem)
        }
        InputRole::Room | InputRole::Context => None,
    }
}
