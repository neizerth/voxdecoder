//! Per-file orchestration: `path` → [`crate::ClassifiedInput`].
//!
//! **STUB — implementation tracked separately (ADR 0017 P1-B).** Composes
//! [`crate::strip_basename_noise`], [`crate::is_mix_token`], and [`crate::infer_gender`] — no
//! new heuristics belong in this function itself, only wiring.
//!
//! Scope note: this assigns `role` / `name` / `gender` per file only. It does **not** decide
//! diarization mode when both a mix and participant tracks are present — that is the
//! **Mix + tracks** choice from skill.md, a UX decision the `--interactive` wizard (ADR 0017
//! Decision D) makes after showing the user this crate's proposal, not something baked into
//! the classification itself.

use std::path::{Path, PathBuf};

use crate::{
    guess_gender_by_suffix, infer_gender, is_media_file, is_mix_token, strip_basename_noise,
    ClassifiedInput, Role,
};

/// Propose a classification for each of `paths`.
///
/// Only files with a recognized audio/video extension ([`crate::is_media_file`]) are
/// classified — anything else (PDF, DOCX, plain text, glossaries, …) is silently skipped
/// here, never assigned a bogus `Room`/`Participant` role. Use [`partition_media`] first to
/// get the excluded paths back out (they belong in `role: context` / `docs`, not this list).
///
/// For each remaining path: take `Path::file_stem()`, run [`crate::strip_basename_noise`] to
/// get a candidate name, check [`crate::is_mix_token`] on the (lowercased) result to decide
/// `Role::Room` vs `Role::Participant`, and for `Role::Participant` run
/// [`crate::infer_gender`] on the name. Relative order of `paths` is preserved in the output.
///
/// Per skill.md: "Prefer the original script from the filename... never transliterate
/// Cyrillic → Latin for `participant` or display" — the `name` field must be the cleaned
/// stem's original script/casing, not an ASCII slug, when the source name is Cyrillic.
pub fn classify_inputs(paths: &[PathBuf]) -> Vec<ClassifiedInput> {
    paths
        .iter()
        .filter(|path| is_media_file(path))
        .filter_map(|path| classify_one(path))
        .collect()
}

/// Split `paths` into `(media, non_media)` by extension ([`crate::is_media_file`]).
///
/// `non_media` is what a caller (the `classify_meeting_inputs` MCP tool, `vd-meeting
/// --interactive`) should route to `role: context` / `docs` instead of feeding into
/// [`classify_inputs`] — attaching a PDF/DOCX/glossary alongside audio tracks must never
/// produce a spurious `Room`/`Participant` guess for it.
pub fn partition_media(paths: &[PathBuf]) -> (Vec<PathBuf>, Vec<PathBuf>) {
    paths.iter().cloned().partition(|p| is_media_file(p))
}

fn classify_one(path: &Path) -> Option<ClassifiedInput> {
    let stem = path.file_stem()?.to_str()?;
    let name = strip_basename_noise(stem);
    let role = if is_mix_token(&name) {
        Role::Room
    } else {
        Role::Participant
    };
    let (gender, gender_guessed) = if role == Role::Participant {
        infer_gender(&name).map_or_else(
            || guess_gender_by_suffix(&name).map_or((None, false), |g| (Some(g), true)),
            |g| (Some(g), false),
        )
    } else {
        (None, false)
    };
    Some(ClassifiedInput {
        path: path.to_path_buf(),
        role,
        name,
        gender,
        gender_guessed,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_mix_from_participants() {
        let paths = vec![
            PathBuf::from("meeting_mix_2024-01-15.wav"),
            PathBuf::from("Игорь.wav"),
        ];
        let out = classify_inputs(&paths);
        assert_eq!(out.len(), 2);
        assert_eq!(out[0].role, Role::Room);
        assert_eq!(out[1].role, Role::Participant);
        assert_eq!(out[1].name, "Игорь");
    }

    #[test]
    fn merged_timestamped_file_is_room() {
        let paths = vec![PathBuf::from("Merged 20260804 1400.mp3")];
        let out = classify_inputs(&paths);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].role, Role::Room);
        assert_eq!(out[0].name, "Merged");
        assert_eq!(out[0].gender, None);
        assert!(!out[0].gender_guessed);
    }

    #[test]
    fn named_timestamped_file_is_participant() {
        let paths = vec![PathBuf::from("Владимир 20260731 1131.mp3")];
        let out = classify_inputs(&paths);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].role, Role::Participant);
        assert_eq!(out[0].name, "Владимир");
        assert_eq!(out[0].gender, Some(crate::Gender::Male));
        // "Владимир" is in infer_gender's explicit list — confident match, not a guess.
        assert!(!out[0].gender_guessed);
    }

    #[test]
    fn participant_gender_falls_back_to_suffix_guess() {
        // Not in infer_gender's explicit lists, but ends in -я — suffix heuristic kicks in
        // and the result must be flagged as guessed, not confident.
        let paths = vec![PathBuf::from("Ксения 20260804 0900.mp3")];
        let out = classify_inputs(&paths);
        assert_eq!(out[0].role, Role::Participant);
        assert_eq!(out[0].name, "Ксения");
        assert_eq!(out[0].gender, Some(crate::Gender::Female));
        assert!(out[0].gender_guessed);
    }

    #[test]
    fn room_file_never_gets_gender() {
        let paths = vec![PathBuf::from("общая запись.mp3")];
        let out = classify_inputs(&paths);
        assert_eq!(out[0].role, Role::Room);
        assert_eq!(out[0].gender, None);
        assert!(!out[0].gender_guessed);
    }

    #[test]
    fn non_media_attachment_never_gets_a_room_or_participant_role() {
        // A PDF/DOCX attached alongside audio tracks must never be silently
        // misclassified as a recording — it belongs in role: context / docs.
        let paths = vec![
            PathBuf::from("meeting_mix.wav"),
            PathBuf::from("agenda.pdf"),
            PathBuf::from("Игорь.wav"),
            PathBuf::from("glossary.docx"),
        ];
        let out = classify_inputs(&paths);
        assert_eq!(
            out.len(),
            2,
            "only the two media files should be classified"
        );
        assert!(out.iter().all(|c| c.path.extension().unwrap() == "wav"));
    }

    #[test]
    fn partition_media_splits_by_extension() {
        let paths = vec![
            PathBuf::from("meeting_mix.wav"),
            PathBuf::from("agenda.pdf"),
            PathBuf::from("Игорь.wav"),
            PathBuf::from("glossary.docx"),
            PathBuf::from("notes.md"),
        ];
        let (media, non_media) = partition_media(&paths);
        assert_eq!(
            media,
            vec![PathBuf::from("meeting_mix.wav"), PathBuf::from("Игорь.wav")]
        );
        assert_eq!(
            non_media,
            vec![
                PathBuf::from("agenda.pdf"),
                PathBuf::from("glossary.docx"),
                PathBuf::from("notes.md"),
            ]
        );
    }

    #[test]
    fn partition_media_all_media_leaves_non_media_empty() {
        let paths = vec![PathBuf::from("a.wav"), PathBuf::from("b.mp3")];
        let (media, non_media) = partition_media(&paths);
        assert_eq!(media.len(), 2);
        assert!(non_media.is_empty());
    }
}
