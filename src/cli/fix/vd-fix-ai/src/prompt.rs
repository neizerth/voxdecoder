//! Prompt construction for the generative polish pass.
//!
//! ADR 0011 Optional strategies + baseline hygiene the generative pass must
//! also apply (noise / casing / light grammar), because deterministic Tier 0
//! often leaves residue on meeting merges.

use std::fmt;

/// The two opt-in strategies ADR 0011 defines under "Optional strategies".
///
/// Disabled by default there, and disabled by default here too
/// (`Strategy::all()` is never the default selection; callers must name at
/// least one).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Strategy {
    /// "Make spoken language more natural" — may lightly simplify conversational
    /// speech (`Ну, в общем... → Да...`). Changes speaking style.
    MakeNatural,
    /// "Remove filler words" — mid-sentence discourse fillers inside otherwise
    /// substantive speech (`как бы`, `типа`, `в общем`, `короче`).
    RemoveFillers,
}

impl Strategy {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "make-natural" => Some(Self::MakeNatural),
            "remove-fillers" => Some(Self::RemoveFillers),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::MakeNatural => "make-natural",
            Self::RemoveFillers => "remove-fillers",
        }
    }

    pub fn allowed() -> &'static [&'static str] {
        &["make-natural", "remove-fillers"]
    }

    fn instruction(self) -> &'static str {
        match self {
            Self::MakeNatural => {
                "Make spoken language more natural: lightly simplify conversational speech \
(example: \"Ну, в общем...\" -> \"Да...\"). Also: capitalize the first letter of each \
sentence and of each turn body; repair obvious local grammar / agreement breaks from ASR \
(wrong case, glued words, broken verb forms) so the sentence reads coherently — without \
changing facts, names, or intent. Do not rewrite into a summary."
            }
            Self::RemoveFillers => {
                "Remove filler words and speech noise: strip mid-sentence discourse fillers \
(\"как бы\", \"типа\", \"в общем\", \"короче\") and hesitation / stutter garbage \
(\"э-э\", \"э-э-э\", \"аа\", \"м-м-м\", \"да-да-да\", \"нет-нет-нет\" — collapse stutter \
runs to a single \"да\"/\"нет\" or drop if empty). Keep sole-turn meaningful acks \
(\"Угу.\", \"Ага.\"). Do not gut real hedges the speaker needed."
            }
        }
    }
}

impl fmt::Display for Strategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

const BASELINE_HYGIENE: &str = "\
Always apply this baseline hygiene (in addition to the selected strategies):
- Strip hesitation syllables: э-э / э-э-э / а-а-а / м-м-м / bare эээ.
- Collapse stutter affirmation runs: да-да-да → да; нет-нет-нет → нет.
- Resolve false starts and self-corrections WITHIN one turn: when a speaker restarts or \
corrects mid-thought (\"Я не... С-я не... Давай так...\" -> \"Давай так.\"), keep only the \
final, completed phrasing and drop the abandoned earlier attempt(s) — do not keep both.
- Drop ASR garbage: mangled syllable clusters that are not real words in the transcript's \
language (cut-off stems, gibberish fragments like \"ссти\") are noise, same as hesitation \
sounds — remove them rather than guessing what they meant.
- Within a turn's body, join text into normal flowing sentences: do not preserve arbitrary \
mid-sentence line breaks inherited from the source (one clause per line) — a turn's body \
reads as continuous prose, broken into new lines only at genuine paragraph/thought boundaries.
- Capitalize sentence starts (including the first letter after a **Speaker** header).
- Fix clearly broken local grammar from ASR so clauses agree — keep meaning and wording close.
- Drop empty searching husks with no content (lone \"Хмм.\", \"А-\") inside a longer turn.
- If a span is unintelligible (not a real word in the transcript's language), you may replace \
it with a glossary term ONLY when both hold: (1) the glossary term fits the surrounding \
context, and (2) the term is phonetically/orthographically close to the garbled span — a \
plausible mishearing, not a loose thematic guess. Otherwise delete the span rather than \
leaving nonsense in the output or inventing an unsupported replacement. When in doubt whether \
a span is genuinely unintelligible garbage versus just unusual real speech, leave it unchanged \
instead of deleting or replacing it.
- Do not merge/split speaker turns; do not rename **Speaker** headers.";

const GLOSSARY_HEADER: &str = "\
Reference glossary (project-specific names/terms — the ASR may have mangled these; use them \
to recognize and correct garbled spans, or to confirm a span is real content and not noise; \
do not treat this list as license to invent terms it doesn't support):";

const FORBIDDEN_OPERATIONS: &str = "\
Regardless of selected strategies, you must never:
- summarize the conversation or describe what it is about
- write a meta-commentary (\"this text is a recording of…\", \"the speakers discuss…\")
- paraphrase wholesale or rewrite into a shorter account
- reorder sentences
- merge speaker turns
- split speaker turns
- drop, reassign, or rename speakers / rewrite **Name** headers (including collapsing everyone to one label)
- introduce pipeline/input-role ids as speaker labels (room, merged, mix, track-0, S0, ...) when \
they were not already **...** headers in the source
- translate
- invent missing facts or terminology
- Latinize/transliterate speaker names or other proper names unless the source already used that script

Hard output contract:
- Return the FULL transcript chunk, turn by turn, with only local edits allowed.
- Keep every **Speaker** header byte-for-byte and in the same order.
- Output length must stay close to the input length (noise removal may shorten slightly; collapsing into a synopsis is failure).
- When uncertain about a span, copy that span unchanged.
- Do not add commentary, explanations, titles, or markdown fences — transcript text only.

The transcript must remain a transcript.";

/// Build the full prompt for one style-polish pass.
///
/// `strategies` must be non-empty (ADR 0011: "select at least one ... or Skip
/// for none" — Skip means this tool isn't invoked at all, not an
/// empty-strategy call). `glossary` is attached only when the caller has
/// real project materials (`--materials`, ADR 0021) — omit the section
/// entirely rather than sending an empty one.
pub fn build(strategies: &[Strategy], transcript: &str, glossary: Option<&str>) -> String {
    let mut instructions = String::new();
    for s in strategies {
        instructions.push_str("- ");
        instructions.push_str(s.instruction());
        instructions.push('\n');
    }

    let glossary_block = match glossary {
        Some(g) if !g.trim().is_empty() => format!("{GLOSSARY_HEADER}\n{g}\n\n"),
        _ => String::new(),
    };

    format!(
        "You are editing ONE CHUNK of a speech transcript in place.\n\
This is a line-edit pass, not analysis and not summarization.\n\
Apply ONLY the following selected strategies:\n\n\
{instructions}\n\
{glossary_block}\
{BASELINE_HYGIENE}\n\n\
{FORBIDDEN_OPERATIONS}\n\n\
Edit the chunk below. Emit the edited chunk only.\n\n\
--- TRANSCRIPT START ---\n\
{transcript}\n\
--- TRANSCRIPT END ---"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_roundtrips_both_strategies() {
        assert_eq!(Strategy::parse("make-natural"), Some(Strategy::MakeNatural));
        assert_eq!(
            Strategy::parse("remove-fillers"),
            Some(Strategy::RemoveFillers)
        );
        assert_eq!(Strategy::parse("bogus"), None);
    }

    #[test]
    fn build_includes_only_selected_strategy_instructions() {
        let prompt = build(&[Strategy::RemoveFillers], "hello world", None);
        assert!(prompt.contains(Strategy::RemoveFillers.instruction()));
        assert!(!prompt.contains(Strategy::MakeNatural.instruction()));
    }

    #[test]
    fn build_always_includes_forbidden_operations_and_hygiene() {
        let prompt = build(&[Strategy::MakeNatural], "x", None);
        assert!(prompt.contains("must never"));
        assert!(prompt.contains("merge speaker turns"));
        assert!(prompt.contains("summarize"));
        assert!(prompt.contains("FULL transcript"));
        assert!(prompt.contains("Strip hesitation syllables"));
        assert!(prompt.contains("Capitalize sentence starts"));
        assert!(prompt.contains("false starts and self-corrections"));
        assert!(prompt.contains("ASR garbage"));
        assert!(prompt.contains("join text into normal flowing sentences"));
    }

    #[test]
    fn build_embeds_the_transcript_verbatim() {
        let transcript = "**Игорь**\nПривет, как дела?";
        let prompt = build(
            &[Strategy::MakeNatural, Strategy::RemoveFillers],
            transcript,
            None,
        );
        assert!(prompt.contains(transcript));
        assert!(prompt.contains("--- TRANSCRIPT START ---"));
        assert!(prompt.contains("--- TRANSCRIPT END ---"));
    }

    #[test]
    fn build_with_both_strategies_includes_both_instructions() {
        let prompt = build(&[Strategy::MakeNatural, Strategy::RemoveFillers], "x", None);
        assert!(prompt.contains("Make spoken language more natural"));
        assert!(prompt.contains("Remove filler words"));
    }

    #[test]
    fn build_omits_glossary_section_when_none() {
        let prompt = build(&[Strategy::MakeNatural], "x", None);
        assert!(!prompt.contains("Reference glossary"));
    }

    #[test]
    fn build_omits_glossary_section_when_empty_string() {
        let prompt = build(&[Strategy::MakeNatural], "x", Some("   "));
        assert!(!prompt.contains("Reference glossary"));
    }

    #[test]
    fn build_attaches_glossary_when_present() {
        let prompt = build(&[Strategy::MakeNatural], "x", Some("Кубернетис (кубер)"));
        assert!(prompt.contains("Reference glossary"));
        assert!(prompt.contains("Кубернетис (кубер)"));
    }
}
