//! Backend-agnostic overlap derivation (ADR 0016 §3, success criterion 11).
//!
//! `nemo`/`pyannote` don't emit `overlaps[]` themselves — only the `stub`
//! backend does, for tests. Rather than wiring a dedicated overlapped-speech
//! model per backend, derive overlap regions directly from the segments every
//! backend already produces: wherever two different speakers' segments
//! intersect in time, that span is an overlap. This is exact (no model
//! uncertainty) and works identically regardless of which backend ran.

use crate::artifact::{Overlap, Segment};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Start,
    End,
}

/// Derive `overlaps[]` from `segments`.
///
/// Adjacent/overlapping regions across more than two simultaneously-active
/// speakers merge into one `Overlap` listing every speaker active anywhere
/// in that merged span.
pub fn derive_overlaps(segments: &[Segment]) -> Vec<Overlap> {
    if segments.len() < 2 {
        return Vec::new();
    }

    // Boundary sweep: at every segment start/end, track how many distinct
    // speakers are simultaneously active. A run where that count is >= 2 is
    // one overlap region.
    let mut events: Vec<(f64, Kind, usize)> = Vec::with_capacity(segments.len() * 2);
    for (i, seg) in segments.iter().enumerate() {
        if seg.end > seg.start {
            events.push((seg.start, Kind::Start, i));
            events.push((seg.end, Kind::End, i));
        }
    }
    // Ends before starts at the same instant, so a segment that ends exactly
    // when another begins doesn't count as overlapping.
    events.sort_by(|a, b| {
        a.0.partial_cmp(&b.0)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| (a.1 == Kind::Start).cmp(&(b.1 == Kind::Start)))
    });

    let mut active: Vec<usize> = Vec::new();
    let mut overlaps: Vec<Overlap> = Vec::new();
    let mut region_start: Option<f64> = None;

    for (t, kind, idx) in events {
        let was_overlapping = distinct_speaker_count(&active, segments) >= 2;
        match kind {
            Kind::Start => active.push(idx),
            Kind::End => active.retain(|&i| i != idx),
        }
        let is_overlapping = distinct_speaker_count(&active, segments) >= 2;

        if !was_overlapping && is_overlapping {
            region_start = Some(t);
        } else if was_overlapping && !is_overlapping {
            if let Some(start) = region_start.take() {
                if t > start {
                    let speakers = speakers_active_in(segments, start, t);
                    overlaps.push(Overlap {
                        start,
                        end: t,
                        speakers,
                    });
                }
            }
        }
    }

    overlaps
}

fn distinct_speaker_count(active: &[usize], segments: &[Segment]) -> usize {
    let mut speakers: Vec<&str> = active
        .iter()
        .map(|&i| segments[i].speaker.as_str())
        .collect();
    speakers.sort_unstable();
    speakers.dedup();
    speakers.len()
}

fn speakers_active_in(segments: &[Segment], start: f64, end: f64) -> Vec<String> {
    let mut speakers: Vec<String> = segments
        .iter()
        .filter(|s| s.start < end && s.end > start)
        .map(|s| s.speaker.clone())
        .collect();
    speakers.sort_unstable();
    speakers.dedup();
    speakers
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_eq_f64(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < f64::EPSILON);
    }

    fn seg(speaker: &str, start: f64, end: f64) -> Segment {
        Segment {
            speaker: speaker.to_string(),
            start,
            end,
            confidence: None,
        }
    }

    #[test]
    fn no_overlap_for_sequential_segments() {
        let segments = vec![seg("a", 0.0, 5.0), seg("b", 5.0, 10.0)];
        assert!(derive_overlaps(&segments).is_empty());
    }

    #[test]
    fn detects_simple_two_speaker_overlap() {
        let segments = vec![seg("a", 0.0, 5.0), seg("b", 3.0, 8.0)];
        let overlaps = derive_overlaps(&segments);
        assert_eq!(overlaps.len(), 1);
        assert_eq_f64(overlaps[0].start, 3.0);
        assert_eq_f64(overlaps[0].end, 5.0);
        assert_eq!(overlaps[0].speakers, vec!["a", "b"]);
    }

    #[test]
    fn single_speaker_alone_is_never_an_overlap() {
        let segments = vec![seg("a", 0.0, 5.0), seg("a", 3.0, 8.0)];
        assert!(derive_overlaps(&segments).is_empty());
    }

    #[test]
    fn three_way_overlap_merges_into_one_region_with_all_speakers() {
        let segments = vec![seg("a", 0.0, 10.0), seg("b", 2.0, 6.0), seg("c", 4.0, 8.0)];
        let overlaps = derive_overlaps(&segments);
        // a+b overlap [2,6), b+c overlap [4,8), a+c overlap [4,8) — the merged
        // span where >=2 speakers are active at once is [2, 8) continuously.
        assert_eq!(overlaps.len(), 1);
        assert_eq_f64(overlaps[0].start, 2.0);
        assert_eq_f64(overlaps[0].end, 8.0);
        assert_eq!(overlaps[0].speakers, vec!["a", "b", "c"]);
    }

    #[test]
    fn two_separate_overlap_regions_stay_separate() {
        let segments = vec![
            seg("a", 0.0, 5.0),
            seg("b", 3.0, 6.0),
            seg("a", 10.0, 15.0),
            seg("b", 13.0, 18.0),
        ];
        let overlaps = derive_overlaps(&segments);
        assert_eq!(overlaps.len(), 2);
        assert_eq_f64(overlaps[0].start, 3.0);
        assert_eq_f64(overlaps[0].end, 5.0);
        assert_eq_f64(overlaps[1].start, 13.0);
        assert_eq_f64(overlaps[1].end, 15.0);
    }

    #[test]
    fn touching_segments_do_not_count_as_overlap() {
        let segments = vec![seg("a", 0.0, 5.0), seg("b", 5.0, 10.0), seg("c", 5.0, 9.0)];
        // b and c DO overlap [5,9); a touches but doesn't overlap either.
        let overlaps = derive_overlaps(&segments);
        assert_eq!(overlaps.len(), 1);
        assert_eq_f64(overlaps[0].start, 5.0);
        assert_eq_f64(overlaps[0].end, 9.0);
        assert_eq!(overlaps[0].speakers, vec!["b", "c"]);
    }

    #[test]
    fn fewer_than_two_segments_is_empty() {
        assert!(derive_overlaps(&[]).is_empty());
        assert!(derive_overlaps(&[seg("a", 0.0, 5.0)]).is_empty());
    }

    #[test]
    fn zero_length_segment_is_ignored() {
        let segments = vec![seg("a", 0.0, 5.0), seg("b", 2.0, 2.0)];
        assert!(derive_overlaps(&segments).is_empty());
    }
}
