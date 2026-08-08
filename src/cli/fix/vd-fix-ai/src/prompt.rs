//! Prompt construction — ADR 0011's Optional-strategy text, scoped down to the
//! two strategies this tier actually automates. Single source of truth with ADR
//! 0011: this file quotes that document's own wording, not a re-authored version.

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
                "Make spoken language more natural: you may lightly simplify conversational \
speech (example: \"Ну, в общем...\" -> \"Да...\"). This changes speaking style, which is why \
it requires explicit selection."
            }
            Self::RemoveFillers => {
                "Remove filler words: strip mid-sentence discourse fillers inside otherwise \
substantive speech (examples: \"как бы\", \"типа\", \"в общем\", \"короче\"). These may be \
meaningful in conversational analysis, which is why this requires explicit selection. Only \
mid-sentence fillers inside real speech — not standalone backchannel turns."
            }
        }
    }
}

impl fmt::Display for Strategy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Forbidden-operations list, quoted verbatim from ADR 0011 ("Forbidden
/// operations" + "Conservative rule") — applies regardless of which strategies
/// are selected.
const FORBIDDEN_OPERATIONS: &str = "\
Regardless of selected strategies, you must never:
- summarize
- paraphrase
- rewrite
- improve style (except under \"Make spoken language more natural\", when selected)
- reorder sentences
- merge speaker turns
- split speaker turns
- reassign or rename speakers / rewrite **Name** headers (including collapsing everyone to one label)
- introduce pipeline/input-role ids as speaker labels (room, merged, mix, track-0, S0, ...) when \
they were not already **...** headers in the source
- translate
- infer missing information
- remove meaningful repetitions that are not noise/stutter under a selected strategy
- invent terminology
- Latinize/transliterate speaker names or other proper names unless the source already used that script

The transcript must remain a transcript. When uncertain, preserve the original wording of that \
span unchanged rather than guessing.";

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
        "You are performing a narrowly-scoped style-polish pass on a speech transcript. \
Apply ONLY the following selected strategies:\n\n\
{instructions}\n\
{FORBIDDEN_OPERATIONS}\n\n\
Output the full transcript with only the selected strategies applied. Do not add commentary, \
explanations, or markdown fences around the output — output the transcript text only.\n\n\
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
        // The forbidden-operations boilerplate legitimately mentions "Make
        // spoken language more natural" by name (it's the carve-out for style
        // changes) even when that strategy isn't selected — so check the
        // strategy's actual *instruction* text, not the bare name.
        let prompt = build(&[Strategy::RemoveFillers], "hello world");
        assert!(prompt.contains(Strategy::RemoveFillers.instruction()));
        assert!(!prompt.contains(Strategy::MakeNatural.instruction()));
    }

    #[test]
    fn build_always_includes_forbidden_operations() {
        let prompt = build(&[Strategy::MakeNatural], "x");
        assert!(prompt.contains("must never"));
        assert!(prompt.contains("merge speaker turns"));
        assert!(prompt.contains("**Name**") || prompt.contains("Name headers"));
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
