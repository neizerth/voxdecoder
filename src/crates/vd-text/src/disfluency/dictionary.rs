//! Disfluency dictionaries — fillers, orphan letters, false starts (language-specific).
//!
//! Extends LanguagePack with disfluency-specific patterns and confidence levels.

use crate::rule_engine::Confidence;
use std::collections::HashSet;

/// Filler word dictionary (language-specific).
#[derive(Debug, Clone)]
pub struct FillerDictionary {
    /// High-confidence fillers (remove immediately).
    pub certain: HashSet<String>,
    /// Medium-confidence fillers (remove in normal+ mode).
    pub likely: HashSet<String>,
}

impl FillerDictionary {
    /// Lookup filler confidence.
    pub fn confidence(&self, word: &str) -> Option<Confidence> {
        if self.certain.contains(word) {
            Some(Confidence::Certain)
        } else if self.likely.contains(word) {
            Some(Confidence::Likely)
        } else {
            None
        }
    }

    /// Check if word is a known filler.
    pub fn is_filler(&self, word: &str) -> bool {
        self.certain.contains(word) || self.likely.contains(word)
    }
}

/// Orphan letter dictionary (single letters used as hesitation).
#[derive(Debug, Clone)]
pub struct OrphanLetterDictionary {
    /// Letters that are almost always hesitations (я, э, м, н in Russian).
    pub certain: HashSet<String>,
    /// Letters that may be hesitations depending on context.
    pub likely: HashSet<String>,
}

impl OrphanLetterDictionary {
    /// Lookup orphan letter confidence.
    pub fn confidence(&self, letter: &str) -> Option<Confidence> {
        if self.certain.contains(letter) {
            Some(Confidence::Certain)
        } else if self.likely.contains(letter) {
            Some(Confidence::Likely)
        } else {
            None
        }
    }

    /// Check if single letter is an orphan letter.
    pub fn is_orphan(&self, letter: &str) -> bool {
        self.certain.contains(letter) || self.likely.contains(letter)
    }
}

/// Stutter pattern dictionary.
#[derive(Debug, Clone)]
pub struct StutterDictionary {
    /// Common repeated syllables (я-я, по-по, н-н).
    pub patterns: HashSet<String>,
}

impl StutterDictionary {
    /// Check if pattern is a known stutter.
    pub fn is_stutter(&self, pattern: &str) -> bool {
        self.patterns.contains(pattern)
    }
}

/// Language-specific disfluency dictionaries.
#[derive(Debug, Clone)]
pub struct DisfluencyDictionary {
    pub fillers: FillerDictionary,
    pub orphan_letters: OrphanLetterDictionary,
    pub stutters: StutterDictionary,
}

impl DisfluencyDictionary {
    /// Russian disfluency dictionary.
    pub fn russian() -> Self {
        Self {
            fillers: FillerDictionary {
                certain: vec!["эээ", "ммм", "эм", "мм", "ээ", "ага", "угу", "ахa"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
                likely: vec!["ну", "вот", "типа", "как бы", "ну вот", "так сказать"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
            },
            // "я" (pronoun "I"), "а" (conjunction "but/and"), "у" (preposition
            // "at/by") are real, extremely common standalone Russian words —
            // never orphan-hesitation letters, regardless of surrounding
            // punctuation. Excluding them is not a tuning choice, it's the
            // ADR's own Core Rule ("Preserve speech... never change wording
            // unless the removed fragment carries no semantic value") and its
            // own worked example (`я... э... думаю` -> `я думаю`, "я" kept).
            orphan_letters: OrphanLetterDictionary {
                certain: vec!["э", "м", "н"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
                likely: vec!["е"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
            },
            stutters: StutterDictionary {
                patterns: vec!["я-я", "по-по", "н-н", "и-и", "ш-ш", "с-с", "т-т"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
            },
        }
    }

    /// English disfluency dictionary.
    pub fn english() -> Self {
        Self {
            fillers: FillerDictionary {
                certain: vec!["uh", "um", "erm", "er", "uhh", "umm", "hmm"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
                likely: vec![
                    "like",
                    "you know",
                    "basically",
                    "actually",
                    "i mean",
                    "sort of",
                    "kind of",
                ]
                .into_iter()
                .map(std::string::ToString::to_string)
                .collect(),
            },
            // "a" (indefinite article) and "i" (pronoun "I") are real,
            // extremely common standalone English words — same rationale as
            // the Russian dictionary above.
            orphan_letters: OrphanLetterDictionary {
                certain: vec!["e", "o", "u"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
                likely: HashSet::new(),
            },
            stutters: StutterDictionary {
                patterns: vec!["t-t", "s-s", "d-d", "w-w", "b-b", "c-c", "p-p"]
                    .into_iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
            },
        }
    }

    /// Get dictionary by language name.
    pub fn for_language(lang: &str) -> Self {
        match lang {
            "en" | "english" => Self::english(),
            _ => Self::russian(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_filler_lookup() {
        let dict = DisfluencyDictionary::russian();
        assert_eq!(dict.fillers.confidence("эээ"), Some(Confidence::Certain));
        assert_eq!(dict.fillers.confidence("ну"), Some(Confidence::Likely));
        assert_eq!(dict.fillers.confidence("привет"), None);
    }

    #[test]
    fn test_orphan_letter_lookup() {
        let dict = DisfluencyDictionary::russian();
        assert_eq!(
            dict.orphan_letters.confidence("э"),
            Some(Confidence::Certain)
        );
        assert_eq!(
            dict.orphan_letters.confidence("е"),
            Some(Confidence::Likely)
        );
        assert_eq!(dict.orphan_letters.confidence("ы"), None);
    }

    #[test]
    fn test_orphan_letter_dictionary_never_flags_real_standalone_words() {
        // "я"/"а"/"у" are real, common, meaningful standalone Russian words
        // (pronoun / conjunction / preposition) — must never be classified as
        // a removable hesitation letter, regardless of confidence tier.
        let dict = DisfluencyDictionary::russian();
        for real_word in ["я", "а", "у"] {
            assert!(
                dict.orphan_letters.confidence(real_word).is_none(),
                "{real_word} must not be an orphan letter"
            );
        }
    }

    #[test]
    fn test_stutter_detection() {
        let dict = DisfluencyDictionary::russian();
        assert!(dict.stutters.is_stutter("я-я"));
        assert!(dict.stutters.is_stutter("по-по"));
        assert!(!dict.stutters.is_stutter("по-тому"));
    }

    #[test]
    fn test_english_dictionary() {
        let dict = DisfluencyDictionary::english();
        assert_eq!(dict.fillers.confidence("um"), Some(Confidence::Certain));
        assert_eq!(dict.fillers.confidence("like"), Some(Confidence::Likely));
        assert!(dict.orphan_letters.is_orphan("o"));
    }

    #[test]
    fn test_english_orphan_letter_dictionary_never_flags_real_standalone_words() {
        let dict = DisfluencyDictionary::english();
        for real_word in ["a", "i", "the"] {
            assert!(
                dict.orphan_letters.confidence(real_word).is_none(),
                "{real_word} must not be an orphan letter"
            );
        }
    }
}
