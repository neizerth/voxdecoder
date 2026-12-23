//! Split long transcripts into speaker-turn packs.
//!
//! The model never sees a whole meeting at once (that reliably collapses
//! into a meta-summary).

/// Soft budget per Ollama request.
///
/// Sized for a typical local 4k-context Ollama serve (`-c 4096`): prompt +
/// chunk + rewrite must fit without context-shift thrashing. Bigger packs
/// make the model summarize and/or crawl for hours.
pub const DEFAULT_MAX_CHARS: usize = 1_400;

/// Reject model output shorter than this fraction of the chunk — filler
/// removal may shrink text, wholesale summary must not pass.
pub const MIN_LENGTH_RATIO: f64 = 0.55;

/// One speaker turn: optional `**Name**` header line + body (may be empty).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub text: String,
}

/// Split on lines that are sole `**Speaker**` headers (meeting markdown).
pub fn split_turns(transcript: &str) -> Vec<Turn> {
    let mut turns: Vec<Turn> = Vec::new();
    let mut cur = String::new();

    for line in transcript.split_inclusive('\n') {
        if is_speaker_header_line(line.trim_end_matches(['\r', '\n'])) && !cur.is_empty() {
            turns.push(Turn {
                text: std::mem::take(&mut cur),
            });
        }
        cur.push_str(line);
    }
    if !cur.is_empty() {
        turns.push(Turn { text: cur });
    }
    if turns.is_empty() {
        turns.push(Turn {
            text: transcript.to_string(),
        });
    }
    turns
}

/// Pack consecutive turns into chunks under `max_chars` (at least one piece).
/// Oversized single turns are further split on blank-line paragraph boundaries
/// so one monologue cannot blow the budget.
pub fn pack_chunks(turns: &[Turn], max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(1);
    let mut chunks: Vec<String> = Vec::new();
    let mut buf = String::new();

    for turn in turns {
        for piece in split_oversized(&turn.text, max_chars) {
            let next_len = buf.chars().count() + piece.chars().count();
            if !buf.is_empty() && next_len > max_chars {
                chunks.push(std::mem::take(&mut buf));
            }
            buf.push_str(&piece);
        }
    }
    if !buf.is_empty() {
        chunks.push(buf);
    }
    chunks
}

pub fn chunk_transcript(transcript: &str, max_chars: usize) -> Vec<String> {
    pack_chunks(&split_turns(transcript), max_chars)
}

/// If `text` fits, return as-is. Else split on `\n\n` paragraphs; if a single
/// paragraph still overflows, split on sentence boundaries (never mid-word,
/// never mid-sentence — ADR 0011 conservative rule extends to chunking
/// itself: a cut inside a sentence hands the model a fragment it can only
/// "fix" by inventing what came before/after it).
fn split_oversized(text: &str, max_chars: usize) -> Vec<String> {
    if text.chars().count() <= max_chars {
        return vec![text.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut buf = String::new();
    for para in text.split_inclusive("\n\n") {
        let para_len = para.chars().count();
        if para_len > max_chars {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
            out.extend(pack_sentences(&split_into_sentences(para), max_chars));
            continue;
        }
        let next = buf.chars().count() + para_len;
        if !buf.is_empty() && next > max_chars {
            out.push(std::mem::take(&mut buf));
        }
        buf.push_str(para);
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

/// Split `text` into sentences: cuts after `.`/`!`/`?`/`…` (with an optional
/// closing quote) followed by whitespace, so the punctuation stays attached
/// to the sentence it ends. Not linguistically perfect (abbreviations like
/// "т.д." will over-split) — a false sentence break is harmless here (the
/// pieces get re-packed by [`pack_sentences`] anyway), unlike a mid-word cut.
fn split_into_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let chars: Vec<char> = text.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        cur.push(chars[i]);
        if matches!(chars[i], '.' | '!' | '?' | '…') {
            let mut j = i + 1;
            if j < chars.len() && matches!(chars[j], '"' | '»' | '\'') {
                cur.push(chars[j]);
                j += 1;
            }
            if j >= chars.len() || chars[j].is_whitespace() {
                out.push(std::mem::take(&mut cur));
                i = j;
                continue;
            }
        }
        i += 1;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        vec![text.to_string()]
    } else {
        out
    }
}

/// Greedily pack whole sentences under `max_chars`. A single sentence that
/// alone exceeds the budget (rare — a long run-on utterance) falls back to a
/// word-boundary split — still never mid-word, just no punctuation to anchor on.
fn pack_sentences(sentences: &[String], max_chars: usize) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut buf = String::new();
    for sentence in sentences {
        let s_len = sentence.chars().count();
        if s_len > max_chars {
            if !buf.is_empty() {
                out.push(std::mem::take(&mut buf));
            }
            out.extend(word_split(sentence, max_chars));
            continue;
        }
        let next = buf.chars().count() + s_len;
        if !buf.is_empty() && next > max_chars {
            out.push(std::mem::take(&mut buf));
        }
        buf.push_str(sentence);
    }
    if !buf.is_empty() {
        out.push(buf);
    }
    out
}

/// Last-resort split on whitespace boundaries — used only when a single
/// sentence alone exceeds `max_chars`. Never cuts inside a word.
fn word_split(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for word in text.split_inclusive(char::is_whitespace) {
        let next = cur.chars().count() + word.chars().count();
        if !cur.is_empty() && next > max_chars {
            out.push(std::mem::take(&mut cur));
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    if out.is_empty() {
        vec![text.to_string()]
    } else {
        out
    }
}

fn is_speaker_header_line(line: &str) -> bool {
    let t = line.trim();
    if t.len() < 4 || !t.starts_with("**") || !t.ends_with("**") {
        return false;
    }
    let inner = &t[2..t.len() - 2];
    !inner.is_empty() && !inner.contains("**") && !inner.contains('\n')
}

/// Ordered list of `**Name**` headers (inner names), for structure checks.
pub fn speaker_headers(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let t = line.trim();
            if is_speaker_header_line(t) {
                Some(t[2..t.len() - 2].to_string())
            } else {
                None
            }
        })
        .collect()
}

/// Strip common model wrappers (fences / leading "Here is…" junk).
pub fn normalize_model_output(raw: &str) -> String {
    let mut s = raw.trim().to_string();
    if s.starts_with("```") {
        // Drop opening fence line, then closing fence if present.
        if let Some(rest) = s.strip_prefix("```") {
            let rest = rest.trim_start_matches(|c: char| c != '\n').trim_start();
            s = rest
                .strip_suffix("```")
                .map(|x| x.trim_end().to_string())
                .unwrap_or_else(|| rest.to_string());
        }
    }
    s.trim().to_string()
}

/// True when the model response is safe to keep for this chunk.
pub fn accept_chunk(input: &str, output: &str) -> bool {
    let out = normalize_model_output(output);
    if out.is_empty() {
        return false;
    }

    let in_len = input.chars().count().max(1);
    let out_len = out.chars().count();
    if (out_len as f64) < (in_len as f64) * MIN_LENGTH_RATIO {
        return false;
    }

    let in_headers = speaker_headers(input);
    let out_headers = speaker_headers(&out);
    if !in_headers.is_empty() {
        if out_headers != in_headers {
            return false;
        }
    } else if !out_headers.is_empty() {
        // Continuation piece (no header) must not invent new speakers.
        return false;
    }

    // A model can satisfy the header-sequence check above by keeping the
    // right *count* of headers while redistributing one speaker's words
    // into a neighboring turn of theirs, leaving a bare "**Name**" with no
    // body — e.g. "**Николай**\n**Владимир**\n" back to back. That's not a
    // faithful rewrite; reject it like any other structural violation.
    if !in_headers.is_empty() && has_empty_turn_body(&out) {
        return false;
    }

    if looks_like_meta_summary(&out) {
        return false;
    }

    true
}

/// True if any `**Name**` header in `text` is immediately followed (only
/// blank lines in between) by another header or by the end of the text —
/// i.e. some speaker's turn has no words at all.
fn has_empty_turn_body(text: &str) -> bool {
    let lines: Vec<&str> = text.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        if !is_speaker_header_line(line.trim()) {
            continue;
        }
        let mut j = i + 1;
        while j < lines.len() && lines[j].trim().is_empty() {
            j += 1;
        }
        if j >= lines.len() || is_speaker_header_line(lines[j].trim()) {
            return true;
        }
    }
    false
}

fn looks_like_meta_summary(text: &str) -> bool {
    const SMELLS: &[&str] = &[
        "данный текст представляет",
        "этот текст представляет",
        "аудиозапись разговора",
        "ниже приведён краткий",
        "краткое содержание",
        "summary of the conversation",
        "this transcript is a",
        "не содержит элементов, которые требовали бы",
        "исправления и улучшения",
        "внесённые изменения",
        "список изменений",
    ];
    let lower = text.to_lowercase();
    if SMELLS.iter().any(|s| lower.contains(s)) {
        return true;
    }
    // A markdown bullet list (`- item`) never occurs in a real transcript
    // turn — the model appending a change-log/summary block after the edit
    // ("Исправления и улучшения:\n- ...") is the same failure as prose
    // meta-commentary, just formatted as a list instead of a paragraph.
    text.lines().any(|l| l.trim_start().starts_with("- "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_into_sentences_keeps_punctuation_attached() {
        let text = "Привет. Как дела? Отлично!";
        let s = split_into_sentences(text);
        assert_eq!(s, vec!["Привет.", " Как дела?", " Отлично!"]);
        assert_eq!(s.concat(), text);
    }

    #[test]
    fn oversized_paragraph_never_cuts_mid_word() {
        // One long sentence-free run: a single turn body that overflows the
        // budget must still never produce a piece ending mid-word.
        let long = "слово ".repeat(500); // no punctuation at all
        let turn = format!("**Николай**\n{long}\n");
        let turns = split_turns(&turn);
        let chunks = pack_chunks(&turns, 100);
        for c in &chunks {
            // Every piece boundary falls on whitespace, not inside "слово".
            assert!(
                !c.trim_end().ends_with("сло") && !c.trim_end().ends_with("сл"),
                "chunk ends mid-word: {c:?}"
            );
        }
        assert_eq!(chunks.concat(), turn);
    }

    #[test]
    fn oversized_paragraph_splits_on_sentence_boundaries() {
        let long_sentence_run =
            "Это предложение номер один. ".repeat(10) + &"Это предложение номер два. ".repeat(10);
        let turn = format!("**Николай**\n{long_sentence_run}\n");
        let turns = split_turns(&turn);
        let chunks = pack_chunks(&turns, 200);
        assert!(
            chunks.len() > 1,
            "expected multiple chunks for oversized turn"
        );
        for c in &chunks {
            let trimmed = c.trim();
            if trimmed.is_empty() {
                continue;
            }
            // Each piece (after stripping any header line) ends at a sentence
            // boundary, never mid-sentence.
            let body = trimmed
                .strip_prefix("**Николай**")
                .unwrap_or(trimmed)
                .trim();
            if !body.is_empty() {
                assert!(
                    body.ends_with('.') || body.ends_with('!') || body.ends_with('?'),
                    "chunk does not end at a sentence boundary: {body:?}"
                );
            }
        }
        assert_eq!(chunks.concat(), turn);
    }

    #[test]
    fn split_preserves_speaker_sequence() {
        let t = "**А**\nпривет\n\n**Б**\nпока\n";
        let turns = split_turns(t);
        assert_eq!(turns.len(), 2);
        assert!(turns[0].text.starts_with("**А**"));
        assert!(turns[1].text.starts_with("**Б**"));
        assert_eq!(turns.iter().map(|x| x.text.as_str()).collect::<String>(), t);
    }

    #[test]
    fn pack_respects_budget() {
        let turns = split_turns("**А**\naaaa\n\n**Б**\nbbbb\n\n**В**\ncccc\n");
        let chunks = pack_chunks(&turns, 20);
        assert!(chunks.len() >= 2);
        assert_eq!(
            chunks.concat(),
            turns.iter().map(|t| t.text.as_str()).collect::<String>()
        );
    }

    #[test]
    fn reject_summary_collapse() {
        let input = "**Николай**\nПривет, привет.\n\n**Владимир**\nНиколай, привет!\n";
        let summary = "Данный текст представляет собой аудиозапись разговора между двумя людьми.";
        assert!(!accept_chunk(input, summary));
    }

    #[test]
    fn accept_near_faithful_rewrite() {
        let input = "**Николай**\nНу, типа, привет.\n\n**Владимир**\nПривет!\n";
        let out = "**Николай**\nПривет.\n\n**Владимир**\nПривет!\n";
        assert!(accept_chunk(input, out));
    }

    #[test]
    fn reject_dropped_speaker() {
        let input = "**Николай**\nРаз.\n\n**Владимир**\nДва.\n";
        let out = "**Николай**\nРаз.\nДва.\n";
        assert!(!accept_chunk(input, out));
    }

    #[test]
    fn reject_empty_turn_body_between_headers() {
        // Right header count/sequence, but one turn's body collapsed to
        // nothing — the real bug observed 2026-08-08.
        let input = "**Николай**\nПервая реплика подлиннее для бюджета длины.\n\n**Владимир**\nОтвет.\n\n**Николай**\nВторая реплика подлиннее для бюджета длины.\n";
        let out = "**Николай**\nПервая и вторая реплика объединены тут целиком.\n\n**Владимир**\nОтвет.\n\n**Николай**\n";
        assert!(!accept_chunk(input, out));
    }

    #[test]
    fn reject_appended_change_log_bullet_list() {
        // Real bug observed 2026-08-11: model appends a well-formed edit but
        // then tacks on a "Исправления и улучшения:" bullet-list changelog
        // after it — a different shape of meta-commentary than a prose
        // summary, same failure.
        let input = "**Николай**\nНу, типа, привет.\n\n**Владимир**\nПривет!\n";
        let out = "**Николай**\nПривет.\n\n**Владимир**\nПривет!\n\nИсправления и улучшения:\n\n- Устранены слова-паразиты («типа»).\n- Упрощена конструкция предложений.\n";
        assert!(!accept_chunk(input, out));
    }

    #[test]
    fn has_empty_turn_body_detects_trailing_bare_header() {
        assert!(has_empty_turn_body("**А**\nтекст\n\n**Б**\n"));
        assert!(has_empty_turn_body("**А**\n\n**Б**\nтекст\n"));
        assert!(!has_empty_turn_body("**А**\nтекст\n\n**Б**\nтекст\n"));
    }
}
