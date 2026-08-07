//! Interactive duration alignment for meeting tracks.
//!
//! When media durations differ, ask how to pad. Default choice is automatic
//! mix-match (participant head vs mix @0 / @late-join). Manual yes/no and
//! “who started earlier” remain available.

use std::io::{BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// Durations within this epsilon are treated as equal (matches meeting planner pad epsilon).
const DUR_EPSILON_SEC: f64 = 0.05;

/// Head window compared against the mix (seconds).
const MATCH_WINDOW_SEC: f64 = 8.0;
/// Downsample rate for coarse envelope matching.
const MATCH_RATE: u32 = 4_000;
/// Envelope hop (~40 ms at 4 kHz).
const ENVELOPE_HOP: usize = 160;
/// Minimum absolute Pearson score for a candidate.
const MIN_SCORE: f64 = 0.12;
/// Winner must beat the other hypothesis by at least this margin.
const MIN_MARGIN: f64 = 0.08;

/// Wire value for `meeting.alignment.mode`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlignmentModeChoice {
    /// Same recording start; shorter ended earlier → `pad-end`.
    End,
    /// Shorter began later (late join) → `pad-start`.
    Start,
}

impl AlignmentModeChoice {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::End => "end",
            Self::Start => "start",
        }
    }
}

#[derive(Debug, Clone)]
struct TrackDur {
    label: String,
    path: PathBuf,
    duration_sec: f64,
    is_room: bool,
}

#[derive(Debug, Clone)]
struct MixGuess {
    mode: AlignmentModeChoice,
    participant_label: String,
    score_same_start: f64,
    score_late_join: f64,
}

/// Probe accepted meeting inputs; if durations meaningfully differ, pick pad side.
///
/// Shows a three-way choice (same start / different times / **determine
/// automatically**). Auto is the default — mix-match when possible, else best
/// effort / same-start fallback.
/// Returns `Ok(None)` when ≤1 probed track or all durations match (planner needs no pad).
pub fn prompt_alignment_mode<R: BufRead, W: Write>(
    inputs: &[Value],
    input: &mut R,
    output: &mut W,
) -> Result<Option<AlignmentModeChoice>, String> {
    let tracks = probe_input_durations(inputs);
    if tracks.len() < 2 {
        return Ok(None);
    }
    let max = tracks
        .iter()
        .map(|t| t.duration_sec)
        .fold(0.0_f64, f64::max);
    let min = tracks
        .iter()
        .map(|t| t.duration_sec)
        .fold(f64::INFINITY, f64::min);
    if !max.is_finite() || !min.is_finite() || max - min <= DUR_EPSILON_SEC {
        return Ok(None);
    }

    writeln!(output, "Track durations differ:").ok();
    for t in &tracks {
        writeln!(
            output,
            "  {} — {}",
            t.label,
            format_duration(t.duration_sec)
        )
        .ok();
    }

    let choice = match vd_cli::choose(
        "Did recording start at the same time on every track?",
        &[
            "Yes — same start (shorter ended earlier)",
            "No — started at different times",
            "Determine automatically (match tracks to mix)",
        ],
        Some(2),
        input,
        output,
    ) {
        Ok(i) => i,
        // Default is auto — honor it on EOF/abort rather than failing the run.
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => 2,
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };

    match choice {
        0 => Ok(Some(AlignmentModeChoice::End)),
        1 => ask_who_started_earlier(&tracks, max, input, output),
        _ => Ok(Some(apply_automatic_alignment(&tracks, output))),
    }
}

fn apply_automatic_alignment(tracks: &[TrackDur], output: &mut impl Write) -> AlignmentModeChoice {
    if let Some(guess) = guess_alignment_from_mix(tracks) {
        print_guess(output, &guess, "Auto-selected");
        return guess.mode;
    }
    if let Some(guess) = guess_alignment_from_mix_best_effort(tracks) {
        print_guess(output, &guess, "Auto-selected (best effort)");
        return guess.mode;
    }
    writeln!(
        output,
        "Auto alignment inconclusive — using same start (pad-end)."
    )
    .ok();
    AlignmentModeChoice::End
}

fn print_guess(output: &mut impl Write, guess: &MixGuess, prefix: &str) {
    let mode_label = match guess.mode {
        AlignmentModeChoice::End => "same start → pad-end",
        AlignmentModeChoice::Start => "late join → pad-start",
    };
    writeln!(
        output,
        "{prefix} alignment ({mode_label}) via mix match on «{}»\n  same-start score={:.2}, late-join score={:.2}",
        guess.participant_label, guess.score_same_start, guess.score_late_join
    )
    .ok();
}

fn ask_who_started_earlier<R: BufRead, W: Write>(
    tracks: &[TrackDur],
    max: f64,
    input: &mut R,
    output: &mut W,
) -> Result<Option<AlignmentModeChoice>, String> {
    let labels: Vec<String> = tracks
        .iter()
        .map(|t| format!("{} ({})", t.label, format_duration(t.duration_sec)))
        .collect();
    let label_refs: Vec<&str> = labels.iter().map(|s| s.as_str()).collect();
    let idx = match vd_cli::choose(
        "Which track started earlier?",
        &label_refs,
        None,
        input,
        output,
    ) {
        Ok(i) => i,
        Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => {
            return Err(
                "duration alignment required when track lengths differ — re-run and answer"
                    .into(),
            )
        }
        Err(vd_cli::ChooseError::Invalid(s)) => return Err(format!("invalid choice: {s}")),
    };

    let earlier = &tracks[idx];
    // Longest (or near-longest) earlier → shorter joined late → pad-start.
    // Shorter earlier → content sits at the start of the longest timeline → pad-end.
    let mode = if (max - earlier.duration_sec) <= DUR_EPSILON_SEC {
        AlignmentModeChoice::Start
    } else {
        AlignmentModeChoice::End
    };
    Ok(Some(mode))
}

/// Match shorter participant heads into the mix at two candidate offsets.
///
/// Requires a room/merged track when present; otherwise uses the longest track
/// as the timeline reference. Returns `None` when ffmpeg is missing, scores are
/// weak, or the two hypotheses are too close.
fn guess_alignment_from_mix(tracks: &[TrackDur]) -> Option<MixGuess> {
    score_alignment_candidates(tracks, MIN_SCORE, MIN_MARGIN)
}

/// Looser auto: pick the stronger hypothesis even when below confidence thresholds,
/// as long as there is any positive margin.
fn guess_alignment_from_mix_best_effort(tracks: &[TrackDur]) -> Option<MixGuess> {
    score_alignment_candidates(tracks, 0.0, 1e-6)
}

fn score_alignment_candidates(
    tracks: &[TrackDur],
    min_score: f64,
    min_margin: f64,
) -> Option<MixGuess> {
    let mix = tracks
        .iter()
        .find(|t| t.is_room)
        .or_else(|| {
            tracks.iter().max_by(|a, b| {
                a.duration_sec
                    .partial_cmp(&b.duration_sec)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        })?;

    let mut best: Option<MixGuess> = None;
    for part in tracks {
        if part.path == mix.path {
            continue;
        }
        let pad = mix.duration_sec - part.duration_sec;
        if pad <= DUR_EPSILON_SEC {
            continue;
        }
        let window = MATCH_WINDOW_SEC
            .min(part.duration_sec * 0.5)
            .min(8.0)
            .max(1.0);
        if part.duration_sec < window + DUR_EPSILON_SEC {
            continue;
        }

        let Some(probe) = extract_pcm_envelope(&part.path, 0.0, window) else {
            continue;
        };
        let Some(at_start) = extract_pcm_envelope(&mix.path, 0.0, window) else {
            continue;
        };
        let late_off = pad;
        if late_off + window > mix.duration_sec + DUR_EPSILON_SEC {
            continue;
        }
        let Some(at_late) = extract_pcm_envelope(&mix.path, late_off, window) else {
            continue;
        };

        let score_same = pearson(&probe, &at_start);
        let score_late = pearson(&probe, &at_late);
        if !score_same.is_finite() || !score_late.is_finite() {
            continue;
        }

        let (mode, winner, loser) = if score_same >= score_late {
            (AlignmentModeChoice::End, score_same, score_late)
        } else {
            (AlignmentModeChoice::Start, score_late, score_same)
        };
        if winner < min_score || winner - loser < min_margin {
            continue;
        }

        let guess = MixGuess {
            mode,
            participant_label: part.label.clone(),
            score_same_start: score_same,
            score_late_join: score_late,
        };
        let better = match &best {
            None => true,
            Some(prev) => {
                let prev_w = prev.score_same_start.max(prev.score_late_join);
                winner > prev_w
            }
        };
        if better {
            best = Some(guess);
        }
    }
    best
}

fn extract_pcm_envelope(path: &Path, start_sec: f64, duration_sec: f64) -> Option<Vec<f64>> {
    let samples = extract_pcm_i16(path, start_sec, duration_sec, MATCH_RATE)?;
    if samples.len() < ENVELOPE_HOP * 4 {
        return None;
    }
    Some(amplitude_envelope(&samples, ENVELOPE_HOP))
}

fn extract_pcm_i16(path: &Path, start_sec: f64, duration_sec: f64, rate: u32) -> Option<Vec<i16>> {
    let bin = std::env::var_os("VD_FFMPEG")
        .map(PathBuf::from)
        .or_else(|| which_bin("ffmpeg"))
        .unwrap_or_else(|| PathBuf::from("ffmpeg"));
    let out = Command::new(&bin)
        .args([
            "-nostdin",
            "-v",
            "error",
            "-ss",
            &format!("{start_sec:.3}"),
            "-t",
            &format!("{duration_sec:.3}"),
            "-i",
        ])
        .arg(path)
        .args([
            "-ac",
            "1",
            "-ar",
            &rate.to_string(),
            "-f",
            "s16le",
            "-acodec",
            "pcm_s16le",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.len() < 4 {
        return None;
    }
    let mut samples = Vec::with_capacity(out.stdout.len() / 2);
    for chunk in out.stdout.chunks_exact(2) {
        samples.push(i16::from_le_bytes([chunk[0], chunk[1]]));
    }
    Some(samples)
}

fn amplitude_envelope(samples: &[i16], hop: usize) -> Vec<f64> {
    samples
        .chunks(hop)
        .map(|chunk| {
            let sum: f64 = chunk.iter().map(|&s| (s as f64).abs()).sum();
            sum / chunk.len() as f64
        })
        .collect()
}

fn pearson(a: &[f64], b: &[f64]) -> f64 {
    let n = a.len().min(b.len());
    if n < 4 {
        return 0.0;
    }
    let a = &a[..n];
    let b = &b[..n];
    let mean_a = a.iter().sum::<f64>() / n as f64;
    let mean_b = b.iter().sum::<f64>() / n as f64;
    let mut num = 0.0;
    let mut den_a = 0.0;
    let mut den_b = 0.0;
    for i in 0..n {
        let da = a[i] - mean_a;
        let db = b[i] - mean_b;
        num += da * db;
        den_a += da * da;
        den_b += db * db;
    }
    let den = (den_a * den_b).sqrt();
    if den < 1e-12 {
        return 0.0;
    }
    num / den
}

fn probe_input_durations(inputs: &[Value]) -> Vec<TrackDur> {
    let mut out = Vec::new();
    for item in inputs {
        let Some(path_str) = item.get("path").and_then(Value::as_str) else {
            continue;
        };
        let path = PathBuf::from(path_str);
        if !path.is_file() {
            continue;
        }
        let Some(dur) = probe_duration_sec(&path) else {
            continue;
        };
        if !dur.is_finite() || dur <= 0.0 {
            continue;
        }
        let role = item.get("role").and_then(Value::as_str).unwrap_or("");
        out.push(TrackDur {
            label: track_label(item, &path),
            path,
            duration_sec: dur,
            is_room: matches!(role, "room" | "merged"),
        });
    }
    out
}

fn track_label(item: &Value, path: &Path) -> String {
    let role = item.get("role").and_then(Value::as_str).unwrap_or("track");
    let name = item
        .get("participant")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty());
    let file = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("audio");
    match (role, name) {
        ("room" | "merged", _) => format!("Room / merged ({file})"),
        ("participant", Some(n)) => format!("{n} ({file})"),
        ("participant", None) => format!("Participant ({file})"),
        (other, Some(n)) => format!("{other}/{n} ({file})"),
        (other, None) => format!("{other} ({file})"),
    }
}

fn format_duration(sec: f64) -> String {
    if !sec.is_finite() || sec < 0.0 {
        return "?".into();
    }
    let total = sec.round() as u64;
    let h = total / 3600;
    let m = (total % 3600) / 60;
    let s = total % 60;
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

fn probe_duration_sec(path: &Path) -> Option<f64> {
    let bin = std::env::var_os("VD_FFPROBE")
        .map(PathBuf::from)
        .or_else(|| which_bin("ffprobe"))
        .unwrap_or_else(|| PathBuf::from("ffprobe"));
    let out = Command::new(&bin)
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout);
    s.trim().parse().ok()
}

fn which_bin(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        let candidate = dir.join(name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::Cursor;

    #[test]
    fn format_duration_minutes() {
        assert_eq!(format_duration(125.4), "2:05");
        assert_eq!(format_duration(3661.0), "1:01:01");
    }

    #[test]
    fn track_label_room_and_participant() {
        let room = json!({"role": "room", "path": "/tmp/Merged.mp3"});
        assert!(track_label(&room, Path::new("/tmp/Merged.mp3")).contains("Room"));
        let p = json!({"role": "participant", "path": "/tmp/a.mp3", "participant": "Николай"});
        assert!(track_label(&p, Path::new("/tmp/a.mp3")).starts_with("Николай"));
    }

    #[test]
    fn prompt_skips_when_fewer_than_two_inputs() {
        let inputs = vec![json!({"role": "room", "path": "/nope.wav"})];
        let mut input = Cursor::new(b"");
        let mut output = Vec::new();
        let got = prompt_alignment_mode(&inputs, &mut input, &mut output).unwrap();
        assert_eq!(got, None);
    }

    #[test]
    fn pearson_identical_is_one() {
        let a = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        assert!((pearson(&a, &a) - 1.0).abs() < 1e-9);
    }

    #[test]
    fn guess_same_start_when_short_is_mix_head() {
        let Some(dir) = write_mix_and_slice(/*late=*/ false) else {
            eprintln!("skip guess_same_start: ffmpeg unavailable");
            return;
        };
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let tracks = vec![
            TrackDur {
                label: "Room".into(),
                path: mix,
                duration_sec: probe_duration_sec(&dir.path().join("mix.wav")).unwrap(),
                is_room: true,
            },
            TrackDur {
                label: "A".into(),
                path: part,
                duration_sec: probe_duration_sec(&dir.path().join("part.wav")).unwrap(),
                is_room: false,
            },
        ];
        let guess = guess_alignment_from_mix(&tracks).expect("confident guess");
        assert_eq!(guess.mode, AlignmentModeChoice::End);
        assert!(guess.score_same_start > guess.score_late_join);
    }

    #[test]
    fn guess_late_join_when_short_is_mix_tail() {
        let Some(dir) = write_mix_and_slice(/*late=*/ true) else {
            eprintln!("skip guess_late_join: ffmpeg unavailable");
            return;
        };
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let tracks = vec![
            TrackDur {
                label: "Room".into(),
                path: mix,
                duration_sec: probe_duration_sec(&dir.path().join("mix.wav")).unwrap(),
                is_room: true,
            },
            TrackDur {
                label: "A".into(),
                path: part,
                duration_sec: probe_duration_sec(&dir.path().join("part.wav")).unwrap(),
                is_room: false,
            },
        ];
        let guess = guess_alignment_from_mix(&tracks).expect("confident guess");
        assert_eq!(guess.mode, AlignmentModeChoice::Start);
        assert!(guess.score_late_join > guess.score_same_start);
    }

    #[test]
    fn prompt_default_is_automatic() {
        let Some(dir) = write_mix_and_slice(false) else {
            eprintln!("skip prompt_default_is_automatic: ffmpeg unavailable");
            return;
        };
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let inputs = vec![
            json!({"role": "room", "path": mix.to_string_lossy()}),
            json!({"role": "participant", "path": part.to_string_lossy(), "participant": "A"}),
        ];
        // Blank line → default option 3 (Determine automatically)
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        let got = prompt_alignment_mode(&inputs, &mut input, &mut output).unwrap();
        assert_eq!(got, Some(AlignmentModeChoice::End));
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.contains("Determine automatically"), "{printed}");
        assert!(printed.contains("Auto-selected"), "{printed}");
    }

    #[test]
    fn prompt_yes_same_start_is_option_one() {
        let Some(dir) = write_unrelated_tones() else {
            eprintln!("skip prompt_yes_same_start: ffmpeg unavailable");
            return;
        };
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let inputs = vec![
            json!({"role": "room", "path": mix.to_string_lossy()}),
            json!({"role": "participant", "path": part.to_string_lossy(), "participant": "A"}),
        ];
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        let got = prompt_alignment_mode(&inputs, &mut input, &mut output).unwrap();
        assert_eq!(got, Some(AlignmentModeChoice::End));
    }

    #[test]
    fn prompt_no_then_room_earlier_is_start() {
        let Some(dir) = write_unrelated_tones() else {
            eprintln!("skip prompt_no_then_room_earlier: ffmpeg unavailable");
            return;
        };
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let inputs = vec![
            json!({"role": "room", "path": mix.to_string_lossy()}),
            json!({"role": "participant", "path": part.to_string_lossy(), "participant": "A"}),
        ];
        // 2 = No different times; 1 = room earlier → start
        let mut input = Cursor::new(b"2\n1\n".to_vec());
        let mut output = Vec::new();
        let got = prompt_alignment_mode(&inputs, &mut input, &mut output).unwrap();
        assert_eq!(got, Some(AlignmentModeChoice::Start));
    }

    /// Distinct segments so head≠tail: 0–10s = 220 Hz, 10–20s = 880 Hz.
    /// `late=false` → part = first 10s; `late=true` → part = last 10s.
    fn write_mix_and_slice(late: bool) -> Option<tempfile::TempDir> {
        which_bin("ffmpeg")?;
        let dir = tempfile::tempdir().ok()?;
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let head = dir.path().join("head.wav");
        let tail = dir.path().join("tail.wav");
        let mk = |freq: &str, dur: &str, out: &Path| {
            Command::new("ffmpeg")
                .args([
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={freq}:duration={dur}"),
                    "-ar",
                    "16000",
                    "-ac",
                    "1",
                ])
                .arg(out)
                .status()
                .ok()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if !mk("220", "10", &head) || !mk("880", "10", &tail) {
            return None;
        }
        let ok_mix = Command::new("ffmpeg")
            .args(["-y", "-i"])
            .arg(&head)
            .arg("-i")
            .arg(&tail)
            .args(["-filter_complex", "[0:a][1:a]concat=n=2:v=0:a=1", "-ar", "16000"])
            .arg(&mix)
            .status()
            .ok()?
            .success();
        if !ok_mix {
            return None;
        }
        let src = if late { &tail } else { &head };
        std::fs::copy(src, &part).ok()?;
        Some(dir)
    }

    /// Unrelated tones (different freqs, no shared segment) — auto match should fail.
    fn write_unrelated_tones() -> Option<tempfile::TempDir> {
        which_bin("ffmpeg")?;
        let dir = tempfile::tempdir().ok()?;
        let mix = dir.path().join("mix.wav");
        let part = dir.path().join("part.wav");
        let mk = |freq: &str, dur: &str, out: &Path| {
            Command::new("ffmpeg")
                .args([
                    "-y",
                    "-f",
                    "lavfi",
                    "-i",
                    &format!("sine=frequency={freq}:duration={dur}"),
                    "-ar",
                    "16000",
                    "-ac",
                    "1",
                ])
                .arg(out)
                .status()
                .ok()
                .map(|s| s.success())
                .unwrap_or(false)
        };
        if mk("120", "12", &mix) && mk("1500", "5", &part) {
            Some(dir)
        } else {
            None
        }
    }
}
