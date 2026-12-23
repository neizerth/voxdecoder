//! Input classification: single vs. meeting vs. batch (I3), interactive confirmation (I5).

use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use vd_classify::is_media_file;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Decision {
    Single,
    Meeting,
    Batch,
    /// Multiple files, no --meeting/--batch flag — caller must prompt.
    Ambiguous,
}

/// One input to process: a local file or a remote URL.
///
/// Remote URLs are `vd-url`-importable (YouTube, direct media links, etc.)
/// and resolved server-side by `vd-srv`. Never mix the two representations
/// in one JSON field — the wire shape is `{"path": ...}` XOR `{"url": ...}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MediaRef {
    Path(PathBuf),
    Url(String),
}

impl MediaRef {
    pub fn display(&self) -> String {
        match self {
            Self::Path(p) => p.display().to_string(),
            Self::Url(u) => u.clone(),
        }
    }

    pub fn as_path(&self) -> Option<&PathBuf> {
        match self {
            Self::Path(p) => Some(p),
            Self::Url(_) => None,
        }
    }
}

/// Collect media inputs from paths/URLs or scan cwd.
///
/// Local files are always returned as absolute, canonicalized paths.
/// `vd-srv` is a long-lived daemon with its own working directory, so a
/// relative path submitted from here would resolve against the wrong base.
/// URLs pass through unchanged; resolution happens server-side.
pub fn collect_media_files(paths: &[PathBuf]) -> Result<Vec<MediaRef>, String> {
    let refs = if paths.is_empty() {
        scan_cwd()?.into_iter().map(MediaRef::Path).collect()
    } else {
        let mut refs = Vec::new();
        for path in paths {
            let raw = path.to_string_lossy();
            if vd_url::parse_url_ok(&raw) {
                refs.push(MediaRef::Url(raw.into_owned()));
                continue;
            }
            if path.is_file() && is_media_file(path) {
                refs.push(MediaRef::Path(path.clone()));
            } else if path.is_dir() {
                match std::fs::read_dir(path) {
                    Ok(entries) => {
                        for entry in entries.flatten() {
                            let p = entry.path();
                            if p.is_file() && is_media_file(&p) {
                                refs.push(MediaRef::Path(p));
                            }
                        }
                    }
                    Err(e) => return Err(format!("read_dir {}: {}", path.display(), e)),
                }
            }
        }
        if refs.is_empty() {
            return Err("no media files found".into());
        }
        refs
    };

    refs.into_iter()
        .map(|r| match r {
            MediaRef::Path(p) => std::fs::canonicalize(&p)
                .map(MediaRef::Path)
                .map_err(|e| format!("canonicalize {}: {}", p.display(), e)),
            MediaRef::Url(u) => Ok(MediaRef::Url(u)),
        })
        .collect()
}

fn scan_cwd() -> Result<Vec<PathBuf>, String> {
    let mut files = Vec::new();
    match std::fs::read_dir(".") {
        Ok(entries) => {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    if let Some(name) = path.file_name() {
                        let name_str = name.to_string_lossy();
                        if !name_str.starts_with('.') && is_media_file(&path) {
                            files.push(path);
                        }
                    }
                }
            }
        }
        Err(e) => return Err(format!("scan cwd: {e}")),
    }
    files.sort();
    if files.is_empty() {
        Err("no media files found in current directory".into())
    } else {
        Ok(files)
    }
}

/// Decide single/meeting/batch from file count and flags.
pub fn decide(file_count: usize, meeting_flag: bool, batch_flag: bool) -> Result<Decision, String> {
    if meeting_flag && batch_flag {
        return Err("--meeting and --batch are mutually exclusive".into());
    }

    match file_count {
        0 => Err("no media files found".into()),
        1 => Ok(Decision::Single),
        _ => {
            if meeting_flag {
                Ok(Decision::Meeting)
            } else if batch_flag {
                Ok(Decision::Batch)
            } else {
                Ok(Decision::Ambiguous)
            }
        }
    }
}

/// Prompt user for meeting vs. batch when ambiguous. Arrow-key select on a real terminal,
/// numbered fallback otherwise. No default — the user must answer explicitly.
/// Non-TTY input without flags → exit 2.
pub fn prompt_for_decision<R: BufRead, W: Write>(
    input: &mut R,
    output: &mut W,
) -> Result<Decision, String> {
    let options = [
        "Meeting (merge as participants)",
        "Batch (independent per-file)",
    ];
    match vd_cli::choose(
        "Multiple files detected. Process as one meeting or individually?",
        &options,
        None,
        input,
        output,
    ) {
        Ok(0) => Ok(Decision::Meeting),
        Ok(_) => Ok(Decision::Batch),
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => {
            Err("ambiguous inputs — pass --meeting or --batch".into())
        }
        Err(vd_cli::ChooseError::Invalid(s)) => Err(format!("invalid choice: {s}")),
    }
}

/// Render gender for display: `Male` / `Female` / `Unknown` — never Rust's `Some(...)` wrapper.
fn format_gender(gender: Option<vd_classify::Gender>, guessed: bool) -> String {
    match gender {
        Some(g) if guessed => format!("{g:?} (guessed, please confirm)"),
        Some(g) => format!("{g:?}"),
        None => "Unknown".to_string(),
    }
}

/// Parse an edit line like `role=participant,name=Ivan,gender=male` into the mutable fields.
/// Unrecognized keys/values are reported as errors; recognized fields are applied even if a
/// later field in the same line fails to parse.
fn apply_edit(
    line: &str,
    role: &mut vd_classify::Role,
    name: &mut String,
    gender: &mut Option<vd_classify::Gender>,
    gender_guessed: &mut bool,
) -> Result<(), String> {
    for part in line.split(',') {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let (key, val) = part
            .split_once('=')
            .ok_or_else(|| format!("expected key=value, got: {part}"))?;
        match key.trim() {
            "role" => {
                *role = match val.trim() {
                    "room" | "merged" => vd_classify::Role::Room,
                    "participant" => vd_classify::Role::Participant,
                    other => return Err(format!("unknown role: {other}")),
                };
            }
            "name" => *name = val.trim().to_string(),
            "gender" => {
                *gender = match val.trim() {
                    "male" | "m" => Some(vd_classify::Gender::Male),
                    "female" | "f" => Some(vd_classify::Gender::Female),
                    "?" | "unknown" | "none" => None,
                    other => return Err(format!("unknown gender: {other}")),
                };
                *gender_guessed = false;
            }
            other => return Err(format!("unknown field: {other}")),
        }
    }
    Ok(())
}

/// Classify files interactively and build JSON inputs for meeting request.
/// Returns array of {role, path, participant?} JSON values.
pub fn classify_and_confirm_inputs<R: BufRead, W: Write>(
    paths: &[PathBuf],
    input: &mut R,
    output: &mut W,
) -> Result<Value, String> {
    let classified = vd_classify::classify_inputs(paths);

    let mut inputs = Vec::new();
    for item in classified {
        let path_display = item.path.to_string_lossy().to_string();
        let mut role = item.role;
        let mut name = item.name;
        let mut gender = item.gender;
        let mut gender_guessed = item.gender_guessed;

        loop {
            let summary = match role {
                vd_classify::Role::Room => format!("Role: {role:?}, Name: {name}"),
                vd_classify::Role::Participant => format!(
                    "Role: {:?}, Name: {}, Gender: {}",
                    role,
                    name,
                    format_gender(gender, gender_guessed)
                ),
            };
            let prompt = format!("{path_display}:\n  {summary}");
            let options = ["Accept", "Edit", "Drop"];

            let choice = match vd_cli::choose(&prompt, &options, Some(0), input, output) {
                Ok(i) => i,
                // Never treat a closed/aborted stream as consent — drop rather than accept.
                Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => 2,
                Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
            };

            match choice {
                0 => {
                    let input_obj = match role {
                        vd_classify::Role::Room => {
                            json!({
                                "role": "room",
                                "path": path_display,
                            })
                        }
                        vd_classify::Role::Participant => {
                            json!({
                                "role": "participant",
                                "path": path_display,
                                "participant": name,
                            })
                        }
                    };
                    inputs.push(input_obj);
                    break;
                }
                1 => {
                    writeln!(
                        output,
                        "  Edit format: role=room|participant,name=...,gender=male|female|?"
                    )
                    .ok();
                    write!(output, "  > ").ok();
                    let _ = output.flush();

                    let mut edit_line = String::new();
                    if input.read_line(&mut edit_line).is_err() {
                        return Err("read stdin failed".into());
                    }
                    if let Err(e) = apply_edit(
                        edit_line.trim(),
                        &mut role,
                        &mut name,
                        &mut gender,
                        &mut gender_guessed,
                    ) {
                        writeln!(output, "  parse error: {e}").ok();
                    }
                    // Loop back and re-show the (possibly edited) summary for confirmation.
                }
                _ => {
                    writeln!(output, "  Dropped.").ok();
                    break;
                }
            }
        }
    }

    if inputs.is_empty() {
        return Err("no inputs accepted".into());
    }

    Ok(json!(inputs))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn collect_media_files_returns_absolute_paths() {
        // vd-srv is a long-lived daemon with its own cwd; a relative path submitted from here
        // would resolve against the wrong base on the server side (the real bug this guards).
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("test.wav");
        std::fs::write(&file_path, b"").unwrap();

        // Pass a relative-looking path (relative to cwd via a symlink-free absolute join is
        // hard to fake portably, so instead assert canonicalize actually ran: result must be
        // absolute and equal to the canonical form of what we passed in).
        let result = collect_media_files(std::slice::from_ref(&file_path)).unwrap();
        assert_eq!(result.len(), 1);
        let path = result[0].as_path().expect("path variant");
        assert!(path.is_absolute(), "{path:?}");
        assert_eq!(path, &std::fs::canonicalize(&file_path).unwrap());
    }

    #[test]
    fn collect_media_files_accepts_a_url() {
        let result =
            collect_media_files(&[PathBuf::from("https://example.com/audio.mp3")]).unwrap();
        assert_eq!(result.len(), 1);
        assert_eq!(
            result[0],
            MediaRef::Url("https://example.com/audio.mp3".to_string())
        );
    }

    #[test]
    fn collect_media_files_mixes_url_and_local_path() {
        let dir = tempfile::tempdir().unwrap();
        let file_path = dir.path().join("test.wav");
        std::fs::write(&file_path, b"").unwrap();

        let result =
            collect_media_files(&[PathBuf::from("https://example.com/audio.mp3"), file_path])
                .unwrap();
        assert_eq!(result.len(), 2);
        assert!(matches!(result[0], MediaRef::Url(_)));
        assert!(matches!(result[1], MediaRef::Path(_)));
    }

    #[test]
    fn collect_media_files_rejects_non_url_non_file() {
        // Doesn't exist on disk and isn't URL-shaped — must error, not silently vanish.
        let result = collect_media_files(&[PathBuf::from("not-a-real-file-or-url")]);
        assert!(result.is_err());
    }

    #[test]
    fn media_ref_display_shows_url_or_path() {
        assert_eq!(
            MediaRef::Url("https://example.com/a.mp3".into()).display(),
            "https://example.com/a.mp3"
        );
        assert_eq!(
            MediaRef::Path(PathBuf::from("/tmp/a.wav")).display(),
            "/tmp/a.wav"
        );
    }

    #[test]
    fn decide_single_file() {
        assert_eq!(decide(1, false, false), Ok(Decision::Single));
    }

    #[test]
    fn decide_multiple_with_meeting_flag() {
        assert_eq!(decide(3, true, false), Ok(Decision::Meeting));
    }

    #[test]
    fn decide_multiple_with_batch_flag() {
        assert_eq!(decide(3, false, true), Ok(Decision::Batch));
    }

    #[test]
    fn decide_flags_conflict() {
        let result = decide(3, true, true);
        assert!(result.is_err());
    }

    #[test]
    fn decide_multiple_no_flags_is_ambiguous() {
        assert_eq!(decide(3, false, false), Ok(Decision::Ambiguous));
    }

    #[test]
    fn prompt_meeting_choice() {
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_for_decision(&mut input, &mut output).unwrap();
        assert_eq!(result, Decision::Meeting);
    }

    #[test]
    fn prompt_batch_choice() {
        let mut input = Cursor::new(b"2\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_for_decision(&mut input, &mut output).unwrap();
        assert_eq!(result, Decision::Batch);
    }

    #[test]
    fn prompt_eof_aborts() {
        let mut input = Cursor::new(b"".to_vec());
        let mut output = Vec::new();
        let result = prompt_for_decision(&mut input, &mut output);
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("ambiguous"));
    }

    #[test]
    fn prompt_empty_input_aborts() {
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_for_decision(&mut input, &mut output);
        assert!(result.is_err());
    }

    #[test]
    fn classify_and_confirm_accept_all() {
        let paths = vec![PathBuf::from("mix.wav"), PathBuf::from("alice.wav")];
        let mut input = Cursor::new(b"1\n1\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        assert!(result.is_array());
        assert_eq!(result.as_array().unwrap().len(), 2);
    }

    #[test]
    fn classify_and_confirm_drop_one() {
        let paths = vec![PathBuf::from("mix.wav"), PathBuf::from("alice.wav")];
        let mut input = Cursor::new(b"3\n1\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        assert_eq!(result.as_array().unwrap().len(), 1);
    }

    #[test]
    fn classify_and_confirm_all_dropped_fails() {
        let paths = vec![PathBuf::from("mix.wav")];
        let mut input = Cursor::new(b"3\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output);
        assert!(result.is_err());
        assert!(result.err().unwrap().contains("no inputs"));
    }

    #[test]
    fn classify_and_confirm_flags_guessed_gender() {
        // "Ксения" isn't in infer_gender's explicit list — suffix heuristic guesses it,
        // and the prompt must tell the user it's a guess, not a confident match.
        let paths = vec![PathBuf::from("Ксения.wav")];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("guessed, please confirm"), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_room_has_no_gender_line() {
        let paths = vec![PathBuf::from("Merged.wav")];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(!printed.contains("Gender"), "{}", printed);
        assert!(printed.contains("Role: Room"), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_confident_gender_has_no_guess_note() {
        let paths = vec![PathBuf::from("Владимир.wav")];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(!printed.contains("guessed"), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_gender_display_has_no_some_wrapper() {
        let paths = vec![PathBuf::from("Владимир.wav")];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("Gender: Male"), "{}", printed);
        assert!(!printed.contains("Some("), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_unknown_gender_shows_unknown_not_none() {
        let paths = vec![PathBuf::from("Alex.wav")];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("Gender: Unknown"), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_edit_then_accept() {
        // "Николай" already resolves confidently, so edit here overrides name/role/gender —
        // exercises the previously-unimplemented "e" path end to end.
        let paths = vec![PathBuf::from("Николай.wav")];
        let mut input = Cursor::new(b"2\nname=Kolya,gender=male\n1\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let arr = result.as_array().unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["participant"], "Kolya");
    }

    #[test]
    fn classify_and_confirm_edit_role_to_room_drops_participant_field() {
        let paths = vec![PathBuf::from("alice.wav")];
        let mut input = Cursor::new(b"2\nrole=room\n1\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let arr = result.as_array().unwrap();
        assert_eq!(arr[0]["role"], "room");
        assert!(arr[0].get("participant").is_none());
    }

    #[test]
    fn classify_and_confirm_edit_invalid_field_reprompts() {
        let paths = vec![PathBuf::from("alice.wav")];
        let mut input = Cursor::new(b"2\nbogus=value\n1\n".to_vec());
        let mut output = Vec::new();
        let result = classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        assert_eq!(result.as_array().unwrap().len(), 1);
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("parse error"), "{}", printed);
    }

    #[test]
    fn classify_and_confirm_edit_gender_clears_guessed_flag() {
        // "Ксения" is a guessed gender; explicitly editing it should stop showing the note.
        let paths = vec![PathBuf::from("Ксения.wav")];
        let mut input = Cursor::new(b"2\ngender=female\n1\n".to_vec());
        let mut output = Vec::new();
        classify_and_confirm_inputs(&paths, &mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        // First render (before edit) shows the guess note; the second (post-edit) must not.
        let renders: Vec<&str> = printed.split("Choice (").collect();
        assert!(renders[0].contains("guessed"), "{}", printed);
        assert!(!renders[1].contains("guessed"), "{}", printed);
    }

    #[test]
    fn apply_edit_parses_all_fields() {
        let mut role = vd_classify::Role::Room;
        let mut name = "mix".to_string();
        let mut gender = None;
        let mut gender_guessed = false;
        apply_edit(
            "role=participant,name=Игорь,gender=male",
            &mut role,
            &mut name,
            &mut gender,
            &mut gender_guessed,
        )
        .unwrap();
        assert_eq!(role, vd_classify::Role::Participant);
        assert_eq!(name, "Игорь");
        assert_eq!(gender, Some(vd_classify::Gender::Male));
        assert!(!gender_guessed);
    }

    #[test]
    fn apply_edit_rejects_unknown_role() {
        let mut role = vd_classify::Role::Participant;
        let mut name = "x".to_string();
        let mut gender = None;
        let mut gender_guessed = false;
        let err = apply_edit(
            "role=bogus",
            &mut role,
            &mut name,
            &mut gender,
            &mut gender_guessed,
        );
        assert!(err.is_err());
    }

    #[test]
    fn format_gender_confident_has_no_some_or_note() {
        assert_eq!(
            format_gender(Some(vd_classify::Gender::Male), false),
            "Male"
        );
    }

    #[test]
    fn format_gender_guessed_has_note() {
        assert_eq!(
            format_gender(Some(vd_classify::Gender::Female), true),
            "Female (guessed, please confirm)"
        );
    }

    #[test]
    fn format_gender_none_is_unknown() {
        assert_eq!(format_gender(None, false), "Unknown");
    }
}
