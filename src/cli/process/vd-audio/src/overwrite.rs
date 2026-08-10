//! Prior-run leftovers: detect + overwrite vs reuse prompt (skills parity).

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};

/// Resolve overwrite: CLI flags beat prompt; no leftovers → `false` (nothing to wipe).
pub fn resolve_overwrite<R: BufRead, W: Write>(
    media: &[PathBuf],
    working_dir: Option<&Path>,
    overwrite_flag: bool,
    reuse_flag: bool,
    quiet: bool,
    input: &mut R,
    output: &mut W,
) -> Result<bool, String> {
    if overwrite_flag && reuse_flag {
        return Err("--overwrite and --reuse are mutually exclusive".into());
    }
    if overwrite_flag {
        return Ok(true);
    }
    if reuse_flag {
        return Ok(false);
    }

    let leftovers = find_leftovers(media, working_dir);
    if leftovers.is_empty() {
        return Ok(false);
    }

    if quiet {
        return Err(format!(
            "existing outputs found ({}). Pass --overwrite or --reuse",
            leftovers.len()
        ));
    }

    prompt_overwrite(&leftovers, input, output)
}

/// Scan media folders (+ `out/` — ADR 0023 — and the legacy `.voxdecoder/work/`)
/// and working_dir for prior-run artifacts.
pub fn find_leftovers(media: &[PathBuf], working_dir: Option<&Path>) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = Vec::new();
    for path in media {
        if let Some(parent) = path.parent() {
            push_unique(&mut dirs, parent.to_path_buf());
            push_unique(&mut dirs, parent.join("out"));
            push_unique(&mut dirs, parent.join(".voxdecoder/work"));
        }
    }
    if let Some(wd) = working_dir {
        push_unique(&mut dirs, wd.to_path_buf());
        push_unique(&mut dirs, wd.join("out"));
        push_unique(&mut dirs, wd.join(".voxdecoder/work"));
    }

    let media_stems: Vec<String> = media
        .iter()
        .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
        .collect();

    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let Some(name) = path.file_name().map(|n| n.to_string_lossy().to_string()) else {
                continue;
            };
            if is_leftover_name(&name, &media_stems) {
                found.push(path);
            }
        }
    }
    found.sort();
    found.dedup();
    found
}

fn push_unique(dirs: &mut Vec<PathBuf>, path: PathBuf) {
    if !dirs.iter().any(|d| d == &path) {
        dirs.push(path);
    }
}

/// Match skill patterns: prepared/fixed/timemap/segments + meeting_* finals + stem.txt.
pub fn is_leftover_name(name: &str, media_stems: &[String]) -> bool {
    let lower = name.to_lowercase();
    if lower.contains(".prepared.")
        || lower.ends_with(".timemap.json")
        || lower.ends_with(".segments.json")
        || lower.ends_with(".fixed.txt")
        || lower.ends_with(".raw.md")
        || lower.ends_with(".ai.md")
        || lower.ends_with(".deduped.json")
        || lower == "meeting.json"
        || lower == "meeting.md"
        || (lower.starts_with("meeting_")
            && (lower.ends_with(".json") || lower.ends_with(".md") || lower.ends_with(".txt")))
    {
        return true;
    }
    // Stem-adjacent transcript / clean siblings (not the source media itself).
    for stem in media_stems {
        if name == *stem {
            continue;
        }
        let stem_lower = stem.to_lowercase();
        if lower == format!("{stem_lower}.txt")
            || lower == format!("{stem_lower}.md")
            || lower == format!("{stem_lower}.clean.txt")
            || lower == format!("{stem_lower}.clean.md")
            || lower.starts_with(&format!("{stem_lower}.prepared."))
        {
            return true;
        }
    }
    false
}

/// Choices UX (skills): overwrite, or reuse (default). Arrow-key select with highlight on a
/// real terminal; numbered `1`/`2` prompt fallback otherwise (piped input, CI, tests).
pub fn prompt_overwrite<R: BufRead, W: Write>(
    leftovers: &[PathBuf],
    input: &mut R,
    output: &mut W,
) -> Result<bool, String> {
    writeln!(
        output,
        "Existing outputs found ({}):",
        leftovers.len()
    )
    .ok();
    let show = leftovers.len().min(8);
    for path in &leftovers[..show] {
        writeln!(output, "  {}", path.display()).ok();
    }
    if leftovers.len() > show {
        writeln!(output, "  … and {} more", leftovers.len() - show).ok();
    }

    let options = ["Overwrite / reprocess from scratch", "Continue / reuse existing"];
    match vd_cli::choose(
        "Existing outputs found — choose an action:",
        &options,
        Some(1),
        input,
        output,
    ) {
        Ok(0) => Ok(true),
        Ok(_) => Ok(false),
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => {
            Err("existing outputs — pass --overwrite or --reuse".into())
        }
        Err(vd_cli::ChooseError::Invalid(s)) => Err(format!(
            "invalid choice {s:?} — pass 1, 2, --overwrite, or --reuse"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use tempfile::tempdir;

    #[test]
    fn leftover_name_meeting_artifacts() {
        let stems = vec!["Merged".into()];
        assert!(is_leftover_name(
            "meeting_2026-07-29_Владимир_Николай.json",
            &stems
        ));
        assert!(is_leftover_name("meeting.md", &stems));
        assert!(is_leftover_name("track.prepared.wav", &stems));
        assert!(is_leftover_name("track.timemap.json", &stems));
        assert!(!is_leftover_name("Merged.mp3", &stems));
    }

    #[test]
    fn find_leftovers_in_media_dir() {
        let dir = tempdir().unwrap();
        let media = dir.path().join("room.mp3");
        std::fs::write(&media, b"x").unwrap();
        let meeting = dir.path().join("meeting_2026-01-01_A_B.json");
        std::fs::write(&meeting, b"{}").unwrap();
        let prepared = dir.path().join("room.prepared.wav");
        std::fs::write(&prepared, b"x").unwrap();

        let found = find_leftovers(&[media], None);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn find_leftovers_scans_out_dir() {
        let dir = tempdir().unwrap();
        let media = dir.path().join("room.mp3");
        std::fs::write(&media, b"x").unwrap();
        let out = dir.path().join("out");
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("meeting.raw.md"), b"raw").unwrap();
        std::fs::write(out.join("meeting.ai.md"), b"ai").unwrap();

        let found = find_leftovers(&[media], None);
        assert_eq!(found.len(), 2, "{found:?}");
    }

    #[test]
    fn resolve_overwrite_flag_skips_prompt() {
        let dir = tempdir().unwrap();
        let media = dir.path().join("a.wav");
        std::fs::write(&media, b"x").unwrap();
        std::fs::write(dir.path().join("meeting.json"), b"{}").unwrap();
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        assert!(resolve_overwrite(
            &[media.clone()],
            None,
            true,
            false,
            false,
            &mut input,
            &mut output
        )
        .unwrap());
        assert!(!resolve_overwrite(
            &[media],
            None,
            false,
            true,
            false,
            &mut input,
            &mut output
        )
        .unwrap());
    }

    #[test]
    fn prompt_default_reuses() {
        let paths = vec![PathBuf::from("/tmp/meeting.json")];
        let mut input = Cursor::new(b"\n");
        let mut output = Vec::new();
        assert!(!prompt_overwrite(&paths, &mut input, &mut output).unwrap());
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("Overwrite"));
        assert!(printed.contains("reuse"));
    }

    #[test]
    fn prompt_one_overwrites() {
        let paths = vec![PathBuf::from("/tmp/meeting.json")];
        let mut input = Cursor::new(b"1\n");
        let mut output = Vec::new();
        assert!(prompt_overwrite(&paths, &mut input, &mut output).unwrap());
    }

    #[test]
    fn quiet_with_leftovers_errors() {
        let dir = tempdir().unwrap();
        let media = dir.path().join("a.wav");
        std::fs::write(&media, b"x").unwrap();
        std::fs::write(dir.path().join("meeting.json"), b"{}").unwrap();
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        let err = resolve_overwrite(
            &[media],
            None,
            false,
            false,
            true,
            &mut input,
            &mut output,
        )
        .unwrap_err();
        assert!(err.contains("--overwrite"), "{err}");
    }
}
