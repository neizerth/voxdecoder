//! Mix-driven turn covering (ADR 0016 follow-up).
//!
//! When a room mix and clean participant tracks both exist, ASR windows often
//! glue several dialogue exchanges into one `MeetingTurn` per speaker. The mix
//! text (especially with `—` dialogue markers) carries the true reply order.
//!
//! Algorithm:
//! 1. Atomize each mix turn (`—` / `–`, then `!`/`?` sentence cuts).
//! 2. Per mix window, build word queues from overlapping participant turns.
//! 3. Walk atoms in order; claim a prefix of the best-matching speaker queue
//!    (participant wording stays source of truth).
//! 4. Emit claimed sub-turns with times interpolated along the mix window.
//! 5. Flush leftover queue words as trailing turns.

use crate::meeting_artifact::MeetingTurn;

/// Minimum normalized alphanumeric chars for a mix atom to be considered.
const MIN_ATOM_CHARS: usize = 4;
/// Minimum word-level claim score to accept a speaker for an atom.
const MIN_CLAIM_SCORE: f64 = 0.45;
/// Minimum words claimed from a queue for a non-trivial atom.
const MIN_CLAIM_WORDS: usize = 1;

/// Split participant turns using mix dialogue order. No-op when mix is empty
/// or fewer than two participant speakers are present.
pub fn split_turns_by_mix(
    participants: &[MeetingTurn],
    mix: &[MeetingTurn],
) -> Vec<MeetingTurn> {
    let speakers: std::collections::BTreeSet<&str> =
        participants.iter().map(|t| t.speaker.as_str()).collect();
    if mix.is_empty() || speakers.len() < 2 {
        return participants.to_vec();
    }

    // Each participant turn belongs to exactly one mix window (greatest time
    // overlap). Without this, a straddling ASR chunk (e.g. Vladimir
    // 18–42s «Спасибо. Чтото мы увиделись?») is swallowed by the earlier
    // window and never available for the reply exchange that lives in the next.
    let assignment = assign_turns_to_mix_windows(participants, mix);

    let mut out: Vec<MeetingTurn> = Vec::new();
    let mut consumed: Vec<bool> = vec![false; participants.len()];

    for (mi, mix_turn) in mix.iter().enumerate() {
        let atoms = atomize_mix_text(&mix_turn.text);
        if atoms.is_empty() {
            continue;
        }

        let idxs: Vec<usize> = assignment
            .iter()
            .enumerate()
            .filter(|(pi, assigned)| {
                **assigned == Some(mi) && !consumed[*pi]
            })
            .map(|(pi, _)| pi)
            .collect();

        let mut queues = queues_from_indices(participants, &idxs);
        // Need ≥2 speakers in this window to interleave. Sole-speaker windows
        // leave turns unconsumed so they survive as original participant spans.
        if queues.len() < 2 {
            continue;
        }
        for &i in &idxs {
            consumed[i] = true;
        }

        let mix_len = mix_turn.text.chars().count().max(1);
        let mut search_from = 0usize;
        let mut last_speaker: Option<String> = None;
        for atom in &atoms {
            let atom_pos = find_atom_char_pos(&mix_turn.text, atom, search_from);
            search_from = atom_pos.saturating_add(atom.chars().count());
            let (t0, t1) = interpolate_time(mix_turn, atom_pos, atom.chars().count(), mix_len);

            let Some((qi, claim_words, score)) =
                best_claim(&queues, atom, last_speaker.as_deref())
            else {
                continue;
            };
            if score < MIN_CLAIM_SCORE || claim_words == 0 {
                continue;
            }

            let text = queues[qi].take_words(claim_words);
            if text.trim().is_empty() {
                continue;
            }
            // Same phrase on another track (bleed / shared ASR) — consume it too
            // so leftovers don't re-emit the echo (ADR 0016 / fix-overlap spirit).
            let claimed = tokenize_words(&text);
            for (qj, q) in queues.iter_mut().enumerate() {
                if qj == qi || q.remaining().is_empty() {
                    continue;
                }
                if let Some((n, score)) = claim_prefix(q.remaining(), &claimed) {
                    if score >= MIN_CLAIM_SCORE {
                        let _ = q.take_words(n);
                    }
                }
            }
            last_speaker = Some(queues[qi].speaker.clone());
            out.push(MeetingTurn {
                speaker: queues[qi].speaker.clone(),
                start_sec: t0,
                end_sec: t1.max(t0),
                text,
            });
        }

        // Leftovers in this window — keep original speaker wording + original span.
        for q in &mut queues {
            if let Some(turn) = q.flush_leftover() {
                out.push(turn);
            }
        }
    }

    // Participant turns that never entered a multi-speaker mix window stay as-is.
    for (i, turn) in participants.iter().enumerate() {
        if !consumed[i] {
            out.push(turn.clone());
        }
    }

    out
}

/// Map each participant turn → mix-window index with the greatest overlap, or
/// `None` if it overlaps no mix turn.
fn assign_turns_to_mix_windows(
    participants: &[MeetingTurn],
    mix: &[MeetingTurn],
) -> Vec<Option<usize>> {
    participants
        .iter()
        .map(|t| {
            let mut best: Option<(f64, usize)> = None;
            for (mi, m) in mix.iter().enumerate() {
                let o0 = t.start_sec.max(m.start_sec);
                let o1 = t.end_sec.min(m.end_sec);
                let dur = (o1 - o0).max(0.0);
                if dur <= 0.0 {
                    continue;
                }
                let better = match best {
                    None => true,
                    Some((d, _)) => dur > d + 1e-9,
                };
                if better {
                    best = Some((dur, mi));
                }
            }
            best.map(|(_, mi)| mi)
        })
        .collect()
}

#[derive(Debug)]
struct Word {
    orig: String,
    norm: String,
}

#[derive(Debug)]
struct SpeakerQueue {
    speaker: String,
    words: Vec<Word>,
    cursor: usize,
    /// Union of original participant spans feeding this queue (leftover timing).
    start_sec: f64,
    end_sec: f64,
}

impl SpeakerQueue {
    fn remaining(&self) -> &[Word] {
        &self.words[self.cursor..]
    }

    fn take_words(&mut self, n: usize) -> String {
        let end = (self.cursor + n).min(self.words.len());
        let slice = &self.words[self.cursor..end];
        self.cursor = end;
        join_orig(slice)
    }

    fn flush_leftover(&mut self) -> Option<MeetingTurn> {
        if self.cursor >= self.words.len() {
            return None;
        }
        let text = join_orig(self.remaining());
        let total = self.words.len().max(1);
        let rem = total - self.cursor;
        self.cursor = self.words.len();
        if text.trim().is_empty() {
            return None;
        }
        // Map leftover word fraction onto the original participant span — not a
        // 0.01s stub at the mix-window tail (that scrambled chronology).
        let span = (self.end_sec - self.start_sec).max(0.05);
        let frac = rem as f64 / total as f64;
        let t0 = self.end_sec - span * frac;
        let t1 = self.end_sec;
        Some(MeetingTurn {
            speaker: self.speaker.clone(),
            start_sec: t0.max(self.start_sec),
            end_sec: t1.max(t0 + 0.05),
            text,
        })
    }
}

fn queues_from_indices(participants: &[MeetingTurn], idxs: &[usize]) -> Vec<SpeakerQueue> {
    let mut by_speaker: std::collections::BTreeMap<String, Vec<usize>> =
        std::collections::BTreeMap::new();
    for &i in idxs {
        by_speaker
            .entry(participants[i].speaker.clone())
            .or_default()
            .push(i);
    }

    let mut queues = Vec::new();
    for (speaker, idxs) in by_speaker {
        let mut words = Vec::new();
        let mut start_sec = f64::MAX;
        let mut end_sec = f64::MIN;
        for &i in &idxs {
            let t = &participants[i];
            words.extend(tokenize_words(&t.text));
            start_sec = start_sec.min(t.start_sec);
            end_sec = end_sec.max(t.end_sec);
        }
        if words.is_empty() {
            continue;
        }
        if !start_sec.is_finite() || !end_sec.is_finite() || end_sec < start_sec {
            start_sec = 0.0;
            end_sec = 0.05;
        }
        queues.push(SpeakerQueue {
            speaker,
            words,
            cursor: 0,
            start_sec,
            end_sec,
        });
    }
    queues
}

fn best_claim(
    queues: &[SpeakerQueue],
    atom: &str,
    last_speaker: Option<&str>,
) -> Option<(usize, usize, f64)> {
    let atom_words = tokenize_words(atom);
    if atom_words.is_empty() {
        return None;
    }
    let mut best: Option<(usize, usize, f64)> = None;
    for (qi, q) in queues.iter().enumerate() {
        let rem = q.remaining();
        if rem.is_empty() {
            continue;
        }
        if let Some((n, score)) = claim_prefix(rem, &atom_words) {
            // Prefer speakers whose claim covers more of *their* remaining head —
            // short replies beat a long monologue that merely shares a prefix.
            let precision = n as f64 / rem.len().max(1) as f64;
            let mut combined = score + 0.25 * precision;
            // Light preference for turn-taking: after A spoke, prefer B when
            // scores are close (keeps «Спасибо» / «Что, спасибо?» alternating).
            if last_speaker.is_some_and(|s| s == q.speaker.as_str()) {
                combined -= 0.04;
            } else if last_speaker.is_some() {
                combined += 0.04;
            }
            // Short mix atoms (1–2 words) must not pull a long queue prefix.
            if atom_words.len() <= 2 {
                combined += 0.15 * precision;
            }
            let better = match best {
                None => true,
                Some((_, bn, bs)) => {
                    combined > bs + 0.02 || ((combined - bs).abs() <= 0.02 && n < bn)
                }
            };
            if better {
                best = Some((qi, n, combined));
            }
        }
    }
    best
}

/// Match atom against the head of `queue`. Returns (words_to_consume, score).
///
/// Allows the queue to start a few words before the atom match (skipped words
/// stay unconsumed — caller only takes the matched span from cursor via a
/// secondary path). For v1 we only consume a **prefix** of the queue: we find
/// the longest prefix of `queue` that aligns as an ordered coverage of `atom`
/// (or vice versa).
fn claim_prefix(queue: &[Word], atom: &[Word]) -> Option<(usize, f64)> {
    if queue.is_empty() || atom.is_empty() {
        return None;
    }

    // Try skipping up to 2 leading queue words (e.g. mix drops "Ну").
    let mut best: Option<(usize, f64, usize)> = None; // (consume_through, score, skip)
    for skip in 0..=2.min(queue.len().saturating_sub(1)) {
        let q = &queue[skip..];
        let (matched, score) = ordered_coverage(q, atom);
        if matched < MIN_CLAIM_WORDS {
            continue;
        }
        // Must consume the skip+matched prefix from queue head only when skip==0.
        // When skip>0, only accept if skipped words are short fillers OR we
        // require skip==0 for take_words simplicity.
        if skip > 0 {
            // Reject skip path for v1 take_words (prefix-only). Re-score with
            // atom matching queue including forcing start at 0 via fuzzy head.
            continue;
        }
        let consume = matched;
        let better = match best {
            None => true,
            Some((_, s, _)) => score > s,
        };
        if better {
            best = Some((consume, score, skip));
        }
    }

    // If head doesn't match, try: drop leading queue fillers ("ну","так","а") once.
    if best.as_ref().map(|(_, s, _)| *s < MIN_CLAIM_SCORE).unwrap_or(true)
        && queue.len() > 1
        && is_filler(&queue[0].norm)
    {
        let q = &queue[1..];
        let (matched, score) = ordered_coverage(q, atom);
        if matched >= MIN_CLAIM_WORDS && score >= MIN_CLAIM_SCORE {
            // Consume filler + matched.
            return Some((matched + 1, score));
        }
    }

    // Mix often embroiders («очень-очень хорошо») while the participant track
    // starts at the content word («хорошо»). Align queue head to the first
    // atom word it matches, then cover the atom suffix from there.
    if best.as_ref().map(|(_, s, _)| *s < MIN_CLAIM_SCORE).unwrap_or(true) {
        if let Some(ai) = atom
            .iter()
            .position(|a| words_close(&queue[0].norm, &a.norm))
        {
            let atom_tail = &atom[ai..];
            let (matched, score) = ordered_coverage(queue, atom_tail);
            // Require the match to be tight on the queue side so we don't pull
            // a long monologue for a short embroidered atom.
            if matched >= MIN_CLAIM_WORDS && score >= MIN_CLAIM_SCORE * 0.9 {
                let precision = matched as f64 / queue.len().max(1) as f64;
                let adjusted = score + 0.1 * precision;
                let better = match best {
                    None => true,
                    Some((_, s, _)) => adjusted > s,
                };
                if better {
                    best = Some((matched, adjusted, 0));
                }
            }
        }
    }

    best.map(|(n, s, _)| (n, s)).filter(|(_, s)| *s >= MIN_CLAIM_SCORE)
}

fn is_filler(norm: &str) -> bool {
    matches!(
        norm,
        "ну" | "так" | "а" | "и" | "э" | "эм" | "хм" | "ух" | "ага" | "угу" | "мм" | "hmm"
    )
}

/// How many leading `queue` words are covered by walking `atom` in order.
/// Caps consumption so a long monologue cannot swallow a short mix atom that
/// another speaker owns more tightly.
fn ordered_coverage(queue: &[Word], atom: &[Word]) -> (usize, f64) {
    let mut qi = 0usize;
    let mut matched_in_atom = 0usize;
    for aw in atom {
        if qi >= queue.len() {
            break;
        }
        // Track stutter after a match: "Что? Что мы…" vs mix "Что мы…"
        if qi > 0
            && qi < queue.len()
            && words_close(&queue[qi].norm, &queue[qi - 1].norm)
            && !words_close(&queue[qi].norm, &aw.norm)
        {
            qi += 1;
        }
        if qi < queue.len() && words_close(&queue[qi].norm, &aw.norm) {
            qi += 1;
            matched_in_atom += 1;
        }
    }
    if matched_in_atom == 0 {
        if words_close(&queue[0].norm, &atom[0].norm) {
            let score = if atom.len() == 1 || queue.len() == 1 {
                0.85
            } else {
                0.55
            };
            return (1, score);
        }
        return (0, 0.0);
    }
    let cap = atom.len() + 2; // +2 allows one stutter skip
    if qi > cap {
        qi = cap;
        matched_in_atom = matched_in_atom.min(cap);
    }
    let atom_cov = matched_in_atom as f64 / atom.len() as f64;
    let tightness = qi as f64 / queue.len().max(1) as f64;
    let score = 0.55 * atom_cov + 0.25 * (qi as f64 / qi.max(atom.len()) as f64) + 0.20 * tightness;
    (qi, score)
}

fn words_close(a: &str, b: &str) -> bool {
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b {
        return true;
    }
    // Prefix / short ASR drift (увиделись vs увиделись).
    if a.len() >= 4 && b.len() >= 4 && (a.starts_with(b) || b.starts_with(a)) {
        return true;
    }
    vd_text::similarity::similarity_ratio(a, b) >= 0.8
}

fn atomize_mix_text(text: &str) -> Vec<String> {
    let mut parts: Vec<String> = Vec::new();
    // Split on em-dash / en-dash dialogue markers.
    let dash_split = split_keeping_delim(text, &['—', '–']);
    for part in dash_split {
        for sentence in split_sentence_cuts(&part) {
            let t = sentence.trim();
            if normalize_len(t) >= MIN_ATOM_CHARS {
                parts.push(t.to_string());
            }
        }
    }
    parts
}

fn split_keeping_delim(text: &str, delims: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for ch in text.chars() {
        if delims.contains(&ch) {
            if !cur.trim().is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            cur.push(ch);
        } else {
            cur.push(ch);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

/// Cut after `!` / `?` / `.` when more dialogue follows (keeps the punct on the left).
/// Also splits glued ASR like `я?то` (no space after `?`).
fn split_sentence_cuts(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let ch = chars[i];
        cur.push(ch);
        let cut = match ch {
            '!' | '?' => true,
            '.' => {
                // Sentence end: next non-space is a letter (new clause / speaker).
                let mut j = i + 1;
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                j < chars.len() && chars[j].is_alphabetic()
            }
            _ => false,
        };
        if cut {
            let mut j = i + 1;
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if j < chars.len() && normalize_len(&cur) >= MIN_ATOM_CHARS {
                out.push(cur.trim().to_string());
                cur.clear();
                i = j;
                continue;
            }
        }
        i += 1;
    }
    let tail = cur.trim();
    if !tail.is_empty() {
        out.push(tail.to_string());
    }
    if out.is_empty() {
        vec![text.to_string()]
    } else {
        out
    }
}

fn find_atom_char_pos(hay: &str, atom: &str, from: usize) -> usize {
    let hay_chars: Vec<char> = hay.chars().collect();
    let atom_trim = atom.trim();
    if atom_trim.is_empty() || from >= hay_chars.len() {
        return from.min(hay_chars.len());
    }
    // Prefer search from `from` using normalized sliding — fall back to plain find.
    let hay_from: String = hay_chars[from..].iter().collect();
    if let Some(rel) = hay_from.find(atom_trim) {
        return from + hay_from[..rel].chars().count();
    }
    // Loose: first few words of atom.
    let tip: String = tokenize_words(atom_trim)
        .into_iter()
        .take(3)
        .map(|w| w.orig)
        .collect::<Vec<_>>()
        .join(" ");
    if tip.len() >= 3 {
        if let Some(rel) = hay_from.find(&tip) {
            return from + hay_from[..rel].chars().count();
        }
    }
    from
}

fn interpolate_time(
    mix: &MeetingTurn,
    char_pos: usize,
    atom_len: usize,
    mix_len: usize,
) -> (f64, f64) {
    let span = (mix.end_sec - mix.start_sec).max(0.0);
    let p0 = (char_pos as f64) / (mix_len as f64);
    let p1 = ((char_pos + atom_len).min(mix_len) as f64) / (mix_len as f64);
    let t0 = mix.start_sec + span * p0;
    let t1 = mix.start_sec + span * p1.max(p0);
    // Ensure a tiny positive duration for stable sorting.
    if t1 <= t0 {
        (t0, t0 + 0.05)
    } else {
        (t0, t1)
    }
}

fn tokenize_words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut cur_orig = String::new();
    let mut cur_norm = String::new();
    let flush = |orig: &mut String, norm: &mut String, out: &mut Vec<Word>| {
        if norm.is_empty() {
            orig.clear();
            return;
        }
        out.push(Word {
            orig: orig.trim().to_string(),
            norm: std::mem::take(norm),
        });
        orig.clear();
    };
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            cur_orig.push(ch);
            cur_norm.extend(ch.to_lowercase());
        } else if ch.is_whitespace() {
            flush(&mut cur_orig, &mut cur_norm, &mut out);
        } else {
            // Punctuation sticks to current word's orig, ignored in norm.
            if !cur_norm.is_empty() {
                cur_orig.push(ch);
            }
        }
    }
    flush(&mut cur_orig, &mut cur_norm, &mut out);
    out
}

fn join_orig(words: &[Word]) -> String {
    let mut s = String::new();
    for (i, w) in words.iter().enumerate() {
        if i > 0 {
            s.push(' ');
        }
        s.push_str(&w.orig);
    }
    s
}

fn normalize_len(text: &str) -> usize {
    text.chars().filter(|c| c.is_alphanumeric()).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn turn(speaker: &str, start: f64, end: f64, text: &str) -> MeetingTurn {
        MeetingTurn {
            speaker: speaker.into(),
            start_sec: start,
            end_sec: end,
            text: text.into(),
        }
    }

    #[test]
    fn atomize_splits_emdash_and_exclaim() {
        let atoms = atomize_mix_text(
            "— Очень-очень хорошо! Спасибо!— Что, спасибо? Ты знаешь о чём я?",
        );
        assert!(
            atoms.iter().any(|a| a.contains("Спасибо")),
            "expected Спасибо atom, got {atoms:?}"
        );
        assert!(
            atoms.iter().any(|a| a.contains("Что, спасибо") || a.contains("знаешь")),
            "expected Nikolai question atom, got {atoms:?}"
        );
    }

    #[test]
    fn straddling_vlad_turn_interleaves_spasibo_exchange() {
        // Real shape from coaching meeting: Vladimir's «Спасибо. Чтото мы
        // увиделись?» straddles two ~20s mix windows. It must attach to the
        // second window (greater overlap) so mix order can interleave:
        //   Николай: …хорошо!
        //   Владимир: Спасибо.
        //   Николай: Что, спасибо? Ты знаешь о чём я?
        //   Владимир: …увиделись
        //   Николай: Что мы увиделись. Отличная версия…
        let mix = vec![
            turn(
                "room",
                0.0,
                19.76,
                "Николай, привет! Привет, привет, привет! О, ты выздоровел. Видно меня? Да, видно.",
            ),
            turn(
                "room",
                19.92,
                39.96,
                "очень-очень хорошо! Спасибо. Что, спасибо? Ты знаешь о чём я?то мы увиделись. — Что мы увиделись. Отличная версия, да, и это тоже хорошо.",
            ),
        ];
        let participants = vec![
            turn(
                "Владимир",
                0.0,
                22.0,
                "Николай, привет! О, ты выздоровел! Привет, привет. Да, отлично.",
            ),
            turn("Владимир", 18.0, 42.0, "Спасибо. Чтото мы увиделись?"),
            turn(
                "Николай",
                0.0,
                18.16,
                "Привет, привет, привет. Тебя слышать и видеть. Видно меня? Да, видно. Ну, отлично. Так, очень-очень",
            ),
            turn(
                "Николай",
                18.52,
                38.72,
                "хорошо! Что, спасибо? Ты знаешь, о чём я? Что мы увиделись? Отличная версия, да, и это тоже хорошо.",
            ),
        ];
        let out = split_turns_by_mix(&participants, &mix);

        // Restrict to the exchange region (mix window 2 claims).
        let exchange: Vec<&MeetingTurn> = out
            .iter()
            .filter(|t| t.start_sec >= 19.0 || t.text.to_lowercase().contains("спасибо")
                || t.text.to_lowercase().contains("увиделись")
                || t.text.to_lowercase().contains("отличная")
                || t.text.to_lowercase().contains("хорошо"))
            .collect();

        let vlad_spasibo = out.iter().position(|t| {
            t.speaker == "Владимир"
                && t.text.to_lowercase().contains("спасибо")
                && !t.text.to_lowercase().contains("увиделись")
        });
        let nik_question = out.iter().position(|t| {
            t.speaker == "Николай" && t.text.to_lowercase().contains("знаешь")
        });
        let vlad_echo = out.iter().position(|t| {
            t.speaker == "Владимир" && t.text.to_lowercase().contains("увиделись")
        });
        let nik_confirm = out.iter().position(|t| {
            t.speaker == "Николай"
                && t.text.to_lowercase().contains("увиделись")
                && (t.text.to_lowercase().contains("отличная")
                    || t.text.to_lowercase().contains("что мы"))
        });

        let speakers: Vec<&str> = out.iter().map(|t| t.speaker.as_str()).collect();
        let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();
        assert!(
            vlad_spasibo.is_some(),
            "expected short Владимир «Спасибо»; exchange={exchange:?} all texts={texts:?}"
        );
        assert!(
            nik_question.is_some(),
            "expected Николай «знаешь»; texts={texts:?}"
        );
        assert!(
            vlad_echo.is_some(),
            "expected Владимир «увиделись»; texts={texts:?}"
        );
        let vs = vlad_spasibo.unwrap();
        let nq = nik_question.unwrap();
        assert!(
            vs < nq,
            "Владимир Спасибо before Николай знаешь; speakers={speakers:?} texts={texts:?}"
        );
        if let (Some(ve), Some(nc)) = (vlad_echo, nik_confirm) {
            assert!(
                nq < ve && ve < nc,
                "order: nik question < vlad echo < nik confirm; speakers={speakers:?} texts={texts:?}"
            );
        } else if let Some(ve) = vlad_echo {
            assert!(
                nq < ve,
                "nik question before vlad echo; speakers={speakers:?} texts={texts:?}"
            );
        }
        assert!(
            out[vs].text.chars().count() < 25,
            "«Спасибо» must stay short, got {:?}",
            out[vs].text
        );
    }

    #[test]
    fn atomize_splits_glued_question_clause() {
        let atoms = atomize_mix_text(
            "очень-очень хорошо! Спасибо. Что, спасибо? Ты знаешь о чём я?то мы увиделись. — Что мы увиделись.",
        );
        assert!(
            atoms.iter().any(|a| a.trim() == "Спасибо" || a.contains("Спасибо")),
            "atoms={atoms:?}"
        );
        assert!(
            atoms.iter().any(|a| a.to_lowercase().starts_with("то мы")
                || a.to_lowercase().contains("то мы увиделись")),
            "glued ?то must become its own atom; atoms={atoms:?}"
        );
    }

    #[test]
    fn covering_puts_vlad_spasibo_before_nik_question() {
        let mix = vec![turn(
            "room",
            20.0,
            40.0,
            "— Очень-очень хорошо! Спасибо!— Что, спасибо? Ты знаешь о чём я? — это,то мы увиделись. — Что мы увиделись? Отличная версия, да, и это тоже хорошо. Так, хмм угу. Сейчас мне надо твой",
        )];
        let participants = vec![
            turn("Владимир", 20.0, 40.0, "Спасибо. Что? Что мы увиделись"),
            turn(
                "Николай",
                20.0,
                40.0,
                "Ну что, спасибо? Ты знаешь, о чём я? Что мы увиделись? Отличная версия, да, и это тоже хорошо. Так, хмм угу. Сейчас мне надо твой плантчётик.",
            ),
        ];
        let out = split_turns_by_mix(&participants, &mix);
        let speakers: Vec<&str> = out.iter().map(|t| t.speaker.as_str()).collect();
        let texts: Vec<&str> = out.iter().map(|t| t.text.as_str()).collect();

        // First claimed Vladimir turn should be a short thanks, before Nikolai's question.
        let vlad_idx = out
            .iter()
            .position(|t| t.speaker == "Владимир" && t.text.to_lowercase().contains("спасибо"))
            .expect("vlad spasibo");
        let nik_idx = out
            .iter()
            .position(|t| {
                t.speaker == "Николай"
                    && (t.text.contains("знаешь") || t.text.contains("спасибо"))
            })
            .expect("nik question");
        assert!(
            vlad_idx < nik_idx,
            "Владимир thanks before Николай question; speakers={speakers:?} texts={texts:?}"
        );
        // Vladimir's first thanks should be short (not the whole glued blob).
        assert!(
            out[vlad_idx].text.chars().count() < 40,
            "expected short thanks, got {:?}",
            out[vlad_idx].text
        );
        // Echo / clarification should land mid-window, not only as a flush tail.
        let vlad_echo = out.iter().position(|t| {
            t.speaker == "Владимир" && t.text.to_lowercase().contains("увиделись")
        });
        let nik_version = out.iter().position(|t| {
            t.speaker == "Николай" && t.text.to_lowercase().contains("отличная")
        });
        if let (Some(ve), Some(nv)) = (vlad_echo, nik_version) {
            assert!(
                ve < nv,
                "vlad echo before nik 'отличная'; speakers={speakers:?} texts={texts:?}"
            );
        }
    }

    #[test]
    fn covering_dedupes_echo_from_other_queue() {
        let mix = vec![turn(
            "room",
            20.0,
            40.0,
            "Спасибо!— Что, спасибо? Ты знаешь о чём я? — Что мы увиделись? Отличная версия, да, и это тоже хорошо.",
        )];
        let participants = vec![
            turn("Владимир", 20.0, 40.0, "Спасибо. Что? Что мы увиделись"),
            turn(
                "Николай",
                20.0,
                40.0,
                "Ну что, спасибо? Ты знаешь, о чём я? Что мы увиделись? Отличная версия, да, и это тоже хорошо.",
            ),
        ];
        let out = split_turns_by_mix(&participants, &mix);
        // Pure echo leftovers (only the mirrored phrase, no new content) must
        // not survive — but Николай's confirmation «Что мы увиделись? Отличная…»
        // is real dialogue and must stay.
        for t in out.iter().filter(|t| t.speaker == "Николай") {
            let lower = t.text.to_lowercase();
            let only_echo = lower.contains("увиделись")
                && !lower.contains("отличная")
                && !lower.contains("знаешь")
                && t.text.chars().count() < 40;
            assert!(
                !only_echo,
                "nik pure echo leftover should be consumed: {:?}",
                t.text
            );
        }
    }

    #[test]
    fn turn_straddling_two_mix_windows_is_not_duplicated() {
        // Participant turn spans both mix windows (common: ~20s ASR chunks
        // don't align with room-mix segmentation). It must be distributed
        // once total, not re-tokenized fresh into each overlapping window.
        let mix = vec![
            turn("room", 0.0, 20.0, "— Первая часть разговора закончилась."),
            turn("room", 20.0, 40.0, "— Вторая часть разговора продолжается."),
        ];
        let participants = vec![
            turn(
                "Владимир",
                10.0,
                30.0,
                "Первая часть разговора закончилась. Вторая часть разговора продолжается.",
            ),
            turn("Николай", 0.0, 40.0, "угу угу угу угу"),
        ];
        let out = split_turns_by_mix(&participants, &mix);
        let occurrences = out
            .iter()
            .filter(|t| t.speaker == "Владимир")
            .filter(|t| t.text.to_lowercase().contains("первая часть"))
            .count();
        assert_eq!(
            occurrences, 1,
            "\"первая часть\" must appear exactly once, got turns={out:?}"
        );
    }

    #[test]
    fn sole_speaker_mix_window_keeps_participant_turns() {
        // Coach monologue window: only Николай overlaps. Must not mark his
        // turns consumed and drop them (quiet Владимир later got that text
        // via mix-residual fallback).
        let mix = vec![turn(
            "room",
            80.0,
            100.0,
            "Практика якорения. Ты пишешь заранее формировал состояние. Молодец, всё правильно.",
        )];
        let participants = vec![
            turn("Владимир", 0.0, 20.0, "Николай, привет! Окей. Спасибо."),
            turn(
                "Николай",
                80.0,
                100.0,
                "Практика якорения. Ты пишешь заранее формировал состояние. Молодец, всё правильно. Продолжай тренировать якорь.",
            ),
        ];
        let out = split_turns_by_mix(&participants, &mix);
        let nik_chars: usize = out
            .iter()
            .filter(|t| t.speaker == "Николай")
            .map(|t| t.text.chars().count())
            .sum();
        let vlad_coach = out.iter().any(|t| {
            t.speaker == "Владимир" && t.text.to_lowercase().contains("якорен")
        });
        assert!(
            nik_chars >= 40,
            "Николай monologue must survive sole-speaker window; out={out:?}"
        );
        assert!(
            !vlad_coach,
            "coach text must not land on Владимир; out={out:?}"
        );
    }

    #[test]
    fn noop_without_mix_or_single_speaker() {
        let parts = vec![turn("A", 0.0, 10.0, "hello")];
        let mix = vec![turn("room", 0.0, 10.0, "hello there")];
        assert_eq!(split_turns_by_mix(&parts, &mix), parts);
        assert_eq!(split_turns_by_mix(&parts, &[]), parts);
    }
}
