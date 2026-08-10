//! Prompt construction — ADR 0011 Optional strategies + baseline hygiene the
//! generative pass must also apply (noise / casing / light grammar), because
//! deterministic Tier 0 often leaves residue on meeting merges.

use std::fmt;

/// The two opt-in strategies ADR 0011 defines under "Optional strategies" —
/// disabled by default there, and disabled by default here too (`Strategy::all()`
/// is never the default selection; callers must name at least one).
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
- Capitalize sentence starts (including the first letter after a **Speaker** header).
- Fix clearly broken local grammar from ASR so clauses agree — keep meaning and wording close.
- Drop empty searching husks with no content (lone \"Хмм.\", \"А-\") inside a longer turn.
- Do not merge/split speaker turns; do not rename **Speaker** headers.";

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

/// Build the full prompt for one style-polish pass. `strategies` must be
/// non-empty (ADR 0011: "select at least one ... or Skip for none" — Skip means
/// this tool isn't invoked at all, not an empty-strategy call).
pub fn build(strategies: &[Strategy], transcript: &str) -> String {
    let mut instructions = String::new();
    for s in strategies {
        instructions.push_str("- ");
        instructions.push_str(s.instruction());
        instructions.push('\n');
    }

    format!(
        "You are editing ONE CHUNK of a speech transcript in place.\n\
This is a line-edit pass, not analysis and not summarization.\n\
Apply ONLY the following selected strategies:\n\n\
{instructions}\n\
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
        assert_eq!(Strategy::parse("remove-fillers"), Some(Strategy::RemoveFillers));
        assert_eq!(Strategy::parse("bogus"), None);
    }

    #[test]
    fn build_includes_only_selected_strategy_instructions() {
        let prompt = build(&[Strategy::RemoveFillers], "hello world");
        assert!(prompt.contains(Strategy::RemoveFillers.instruction()));
        assert!(!prompt.contains(Strategy::MakeNatural.instruction()));
    }

    #[test]
    fn build_always_includes_forbidden_operations_and_hygiene() {
        let prompt = build(&[Strategy::MakeNatural], "x");
        assert!(prompt.contains("must never"));
        assert!(prompt.contains("merge speaker turns"));
        assert!(prompt.contains("summarize"));
        assert!(prompt.contains("FULL transcript"));
        assert!(prompt.contains("Strip hesitation syllables"));
        assert!(prompt.contains("Capitalize sentence starts"));
    }

    #[test]
    fn build_embeds_the_transcript_verbatim() {
        let transcript = "**Игорь**\nПривет, как дела?";
        let prompt = build(&[Strategy::MakeNatural, Strategy::RemoveFillers], transcript);
        assert!(prompt.contains(transcript));
        assert!(prompt.contains("--- TRANSCRIPT START ---"));
        assert!(prompt.contains("--- TRANSCRIPT END ---"));
    }

    #[test]
    fn build_with_both_strategies_includes_both_instructions() {
        let prompt = build(&[Strategy::MakeNatural, Strategy::RemoveFillers], "x");
        assert!(prompt.contains("Make spoken language more natural"));
        assert!(prompt.contains("Remove filler words"));
    }
}
