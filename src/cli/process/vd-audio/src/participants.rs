//! Unrecorded meeting participants: "were there others besides the tracks we have?"
//!
//! Two separate signals, collected in one small prompt sequence:
//! - **Count** (`meeting.participants.expected`) — the only one of these that can plausibly
//!   improve diarization itself: real backends (pyannote/NeMo) accept a speaker-count hint
//!   directly in their clustering step. Not wired to `vd-diarize` yet (still a stub), but the
//!   data model already carries it end to end.
//! - **Named extras** (`meeting.participants.known[]`, `optional: true`) with gender/child
//!   markers — these do **not** feed the diarization algorithm (pyannote/NeMo cluster on voice
//!   embeddings, not demographics). Their value is downstream: once a cluster is matched to a
//!   person, gender/child gives the meeting document the right name and pronoun. Say so in the
//!   prompt — don't oversell it as a diarization-quality knob.

use std::io::{BufRead, Write};

/// Expected total participant count, beyond flat "just process what we have".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CountHint {
    pub min: u32,
    pub max: Option<u32>,
}

/// Parse `4` (exact), `5-7` (range), or `8+` (open-ended lower bound).
pub fn parse_count_hint(s: &str) -> Result<CountHint, String> {
    let s = s.trim();
    if s.is_empty() {
        return Err("empty count — expected e.g. 4, 5-7, or 8+".into());
    }
    if let Some(prefix) = s.strip_suffix('+') {
        let n: u32 = prefix
            .trim()
            .parse()
            .map_err(|_| format!("invalid count: {s:?}"))?;
        return Ok(CountHint { min: n, max: None });
    }
    if let Some((lo, hi)) = s.split_once('-') {
        let lo: u32 = lo
            .trim()
            .parse()
            .map_err(|_| format!("invalid range: {s:?}"))?;
        let hi: u32 = hi
            .trim()
            .parse()
            .map_err(|_| format!("invalid range: {s:?}"))?;
        if lo > hi {
            return Err(format!("invalid range (min > max): {s:?}"));
        }
        return Ok(CountHint {
            min: lo,
            max: Some(hi),
        });
    }
    let n: u32 = s.parse().map_err(|_| format!("invalid count: {s:?}"))?;
    Ok(CountHint {
        min: n,
        max: Some(n),
    })
}

/// A named participant with no recorded track — gender/child are advisory metadata for
/// meeting-document labeling, not diarization inputs (see module docs).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExtraParticipant {
    pub name: String,
    pub gender: Option<&'static str>,
    pub is_child: bool,
}

/// Parse `Name[:tag]` entries separated by commas. Tag chars (any order): `m` male, `f`
/// female, `c` child. No tag = both unknown. Example: `"Ivan:m, Maria:fc, Alex"`.
pub fn parse_extra_participants(s: &str) -> Result<Vec<ExtraParticipant>, String> {
    let mut out = Vec::new();
    for entry in s.split(',') {
        let entry = entry.trim();
        if entry.is_empty() {
            continue;
        }
        let (name, tag) = match entry.rsplit_once(':') {
            Some((n, t)) => (n.trim(), Some(t.trim())),
            None => (entry, None),
        };
        if name.is_empty() {
            return Err(format!("empty name in entry: {entry:?}"));
        }
        let mut gender = None;
        let mut is_child = false;
        if let Some(tag) = tag {
            for c in tag.chars() {
                match c.to_ascii_lowercase() {
                    'm' => gender = Some("male"),
                    'f' => gender = Some("female"),
                    'c' => is_child = true,
                    other => {
                        return Err(format!(
                            "unknown marker {other:?} in {entry:?} — use m/f/c"
                        ))
                    }
                }
            }
        }
        out.push(ExtraParticipant {
            name: name.to_string(),
            gender,
            is_child,
        });
    }
    Ok(out)
}

/// Result of the "were there others?" prompt sequence — `None` means no, nothing to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdditionalParticipants {
    pub count: CountHint,
    pub named: Vec<ExtraParticipant>,
}

/// Ask whether the meeting had participants beyond the confirmed/recorded tracks, and if so,
/// how many and (optionally) their names + gender/child. Returns `Ok(None)` when the user says
/// no — the common case, kept to one short question.
pub fn prompt_additional_participants<R: BufRead, W: Write>(
    input: &mut R,
    output: &mut W,
) -> Result<Option<AdditionalParticipants>, String> {
    let options = ["No", "Yes"];
    let has_more = match vd_cli::choose(
        "Were there other participants in the conversation besides the ones above?",
        &options,
        Some(0),
        input,
        output,
    ) {
        Ok(1) => true,
        Ok(_) => false,
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => false,
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };
    if !has_more {
        return Ok(None);
    }

    writeln!(output, "How many more (roughly)? e.g. 4, 5-7, 8+").ok();
    write!(output, "> ").ok();
    let _ = output.flush();
    let mut count_line = String::new();
    input
        .read_line(&mut count_line)
        .map_err(|e| format!("read stdin: {e}"))?;
    let count = parse_count_hint(&count_line)?;

    writeln!(output).ok();
    writeln!(
        output,
        "Optional: name any of them, comma-separated. Format: Name[:tag] — tag letters:"
    )
    .ok();
    writeln!(output, "  m = male, f = female, c = child (combine freely, e.g. fc)").ok();
    writeln!(
        output,
        "This won't change diarization itself — it only labels the transcript once a voice \
         is matched to a person. Press Enter to skip."
    )
    .ok();
    writeln!(output, "Example: Ivan:m, Maria:fc, Alex").ok();
    write!(output, "> ").ok();
    let _ = output.flush();
    let mut names_line = String::new();
    input
        .read_line(&mut names_line)
        .map_err(|e| format!("read stdin: {e}"))?;
    let named = if names_line.trim().is_empty() {
        Vec::new()
    } else {
        parse_extra_participants(&names_line)?
    };

    Ok(Some(AdditionalParticipants { count, named }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn parse_count_exact() {
        assert_eq!(
            parse_count_hint("4"),
            Ok(CountHint {
                min: 4,
                max: Some(4)
            })
        );
    }

    #[test]
    fn parse_count_range() {
        assert_eq!(
            parse_count_hint("5-7"),
            Ok(CountHint {
                min: 5,
                max: Some(7)
            })
        );
    }

    #[test]
    fn parse_count_open_ended() {
        assert_eq!(
            parse_count_hint("8+"),
            Ok(CountHint { min: 8, max: None })
        );
    }

    #[test]
    fn parse_count_trims_whitespace() {
        assert_eq!(
            parse_count_hint("  4  "),
            Ok(CountHint {
                min: 4,
                max: Some(4)
            })
        );
        assert_eq!(
            parse_count_hint(" 5 - 7 "),
            Ok(CountHint {
                min: 5,
                max: Some(7)
            })
        );
    }

    #[test]
    fn parse_count_rejects_inverted_range() {
        assert!(parse_count_hint("7-5").is_err());
    }

    #[test]
    fn parse_count_rejects_empty() {
        assert!(parse_count_hint("").is_err());
        assert!(parse_count_hint("   ").is_err());
    }

    #[test]
    fn parse_count_rejects_non_numeric() {
        assert!(parse_count_hint("many").is_err());
    }

    #[test]
    fn parse_extra_participants_plain_names() {
        let result = parse_extra_participants("Ivan, Alex").unwrap();
        assert_eq!(result.len(), 2);
        assert_eq!(result[0].name, "Ivan");
        assert_eq!(result[0].gender, None);
        assert!(!result[0].is_child);
    }

    #[test]
    fn parse_extra_participants_with_gender() {
        let result = parse_extra_participants("Ivan:m, Maria:f").unwrap();
        assert_eq!(result[0].gender, Some("male"));
        assert_eq!(result[1].gender, Some("female"));
    }

    #[test]
    fn parse_extra_participants_with_child_marker() {
        let result = parse_extra_participants("Timmy:mc").unwrap();
        assert_eq!(result[0].gender, Some("male"));
        assert!(result[0].is_child);
    }

    #[test]
    fn parse_extra_participants_child_alone() {
        let result = parse_extra_participants("Kiddo:c").unwrap();
        assert_eq!(result[0].gender, None);
        assert!(result[0].is_child);
    }

    #[test]
    fn parse_extra_participants_marker_order_independent() {
        assert_eq!(
            parse_extra_participants("A:cf").unwrap()[0],
            parse_extra_participants("A:fc").unwrap()[0]
        );
    }

    #[test]
    fn parse_extra_participants_rejects_unknown_marker() {
        assert!(parse_extra_participants("Ivan:x").is_err());
    }

    #[test]
    fn parse_extra_participants_rejects_empty_name() {
        assert!(parse_extra_participants(":m").is_err());
    }

    #[test]
    fn parse_extra_participants_skips_blank_entries() {
        let result = parse_extra_participants("Ivan,, Alex,").unwrap();
        assert_eq!(result.len(), 2);
    }

    #[test]
    fn parse_extra_participants_empty_string_is_empty_list() {
        assert_eq!(parse_extra_participants("").unwrap(), Vec::new());
    }

    #[test]
    fn prompt_no_returns_none() {
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_additional_participants(&mut input, &mut output).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn prompt_default_is_no() {
        // Blank line accepts the default, which is "No" (index 0).
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_additional_participants(&mut input, &mut output).unwrap();
        assert_eq!(result, None);
    }

    #[test]
    fn prompt_yes_then_count_only() {
        let mut input = Cursor::new(b"2\n5-7\n\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_additional_participants(&mut input, &mut output)
            .unwrap()
            .unwrap();
        assert_eq!(
            result.count,
            CountHint {
                min: 5,
                max: Some(7)
            }
        );
        assert!(result.named.is_empty());
    }

    #[test]
    fn prompt_yes_with_names() {
        let mut input = Cursor::new(b"2\n3\nIvan:m, Maria:fc\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_additional_participants(&mut input, &mut output)
            .unwrap()
            .unwrap();
        assert_eq!(
            result.count,
            CountHint {
                min: 3,
                max: Some(3)
            }
        );
        assert_eq!(result.named.len(), 2);
        assert_eq!(result.named[1].name, "Maria");
        assert!(result.named[1].is_child);
    }

    #[test]
    fn prompt_explains_gender_is_not_for_diarization() {
        let mut input = Cursor::new(b"2\n3\n\n".to_vec());
        let mut output = Vec::new();
        prompt_additional_participants(&mut input, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("won't change diarization"), "{printed}");
    }

    #[test]
    fn prompt_invalid_count_errors() {
        let mut input = Cursor::new(b"2\nbogus\n".to_vec());
        let mut output = Vec::new();
        let result = prompt_additional_participants(&mut input, &mut output);
        assert!(result.is_err());
    }
}
