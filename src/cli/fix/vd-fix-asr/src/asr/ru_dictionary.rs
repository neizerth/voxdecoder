//! Hunspell-backed wordform validation (ADR 0020 Tier 0 #3). Validates whether a candidate
//! string is a known wordform, consumed via the pure-Rust `zspell` Hunspell-compatible checker
//! (no Python, no morphology engine).
//!
//! Dictionaries are external, user-supplied data — not compiled into the binary. They're loaded
//! at runtime from `.voxdecoder/dictionaries/{lang}.aff`/`.dic`, found by walking up from the
//! current directory (same discovery shape as `.git`), because these are large (~3.5MB per
//! language), third-party-licensed assets that don't belong tracked in this repo (see ADR 0021).
//! A missing dictionary is not an error: every check degrades to "unknown", so Stage 4's
//! dictionary-backed dedupe simply doesn't fire rather than the binary refusing to run.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use zspell::Dictionary;

const MAX_UPWARD_SEARCH: usize = 12;

fn find_dictionaries_dir() -> Option<PathBuf> {
    let mut dir = std::env::current_dir().ok()?;
    for _ in 0..MAX_UPWARD_SEARCH {
        let candidate = dir.join(".voxdecoder").join("dictionaries");
        if candidate.is_dir() {
            return Some(candidate);
        }
        if !dir.pop() {
            break;
        }
    }
    None
}

fn load_dictionary(lang: &str) -> Option<Dictionary> {
    let dir = find_dictionaries_dir()?;
    let aff = std::fs::read_to_string(dir.join(format!("{lang}.aff"))).ok()?;
    let dic = std::fs::read_to_string(dir.join(format!("{lang}.dic"))).ok()?;
    zspell::builder().config_str(&aff).dict_str(&dic).build().ok()
}

fn cache() -> &'static Mutex<HashMap<String, Option<&'static Dictionary>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Option<&'static Dictionary>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Load (and cache) the Hunspell dictionary for `lang` (e.g. `"ru_RU"`, `"en_US"`). Returns
/// `None` if `.voxdecoder/dictionaries/{lang}.{aff,dic}` isn't found or fails to parse — callers
/// must treat that as "cannot validate," never as "word is invalid."
fn dictionary_for(lang: &str) -> Option<&'static Dictionary> {
    let mut guard = cache().lock().expect("dictionary cache lock poisoned");
    if let Some(entry) = guard.get(lang) {
        return *entry;
    }
    let loaded = load_dictionary(lang).map(|d| &*Box::leak(Box::new(d)));
    guard.insert(lang.to_string(), loaded);
    loaded
}

/// Is `word` a known wordform in `lang`'s dictionary? `false` both for genuinely unknown words
/// and for a missing/unavailable dictionary — see module docs.
pub fn is_known_word_in(lang: &str, word: &str) -> bool {
    dictionary_for(lang).is_some_and(|d| d.check_word(word))
}

/// Is `word` a known Russian wordform? Convenience wrapper around [`is_known_word_in`].
pub fn is_known_word(word: &str) -> bool {
    is_known_word_in("ru_RU", word)
}

/// If `word` ends with its own trailing fragment duplicated once (`отличноно` = `отлично` +
/// `но`), and stripping that duplication yields a known dictionary word, return the stripped
/// form. Tries fragment lengths 1..=4 (covers syllable-length duplication, the ASR artifact
/// shape this exists to catch) and requires an exact character match on the fragment before
/// even checking the dictionary — this only fires on genuine repetition, never a fuzzy guess.
pub fn dedupe_trailing_repeat(word: &str) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    for k in 1..=4 {
        if n <= 2 * k {
            continue;
        }
        let tail: String = chars[n - k..].iter().collect();
        let candidate: String = chars[..n - k].iter().collect();
        if candidate.ends_with(tail.as_str()) && is_known_word(&candidate) {
            return Some(candidate);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    // These tests depend on `.voxdecoder/dictionaries/ru_RU.{aff,dic}` existing on disk
    // (gitignored, see ADR 0021) — they skip rather than fail when it's absent, since a
    // missing external dictionary is a valid, supported runtime state, not a bug.
    fn have_ru_dict() -> bool {
        dictionary_for("ru_RU").is_some()
    }

    #[test]
    fn known_words_resolve_true() {
        if !have_ru_dict() {
            return;
        }
        assert!(is_known_word("отлично"));
        assert!(is_known_word("привет"));
    }

    #[test]
    fn garbage_resolves_false() {
        if !have_ru_dict() {
            return;
        }
        assert!(!is_known_word("бгыджмнф"));
        assert!(!is_known_word("отличноно"));
    }

    #[test]
    fn dedupe_strips_duplicated_trailing_syllable() {
        if !have_ru_dict() {
            return;
        }
        assert_eq!(
            dedupe_trailing_repeat("отличноно"),
            Some("отлично".to_string())
        );
    }

    #[test]
    fn dedupe_none_for_already_correct_word() {
        if !have_ru_dict() {
            return;
        }
        assert_eq!(dedupe_trailing_repeat("отлично"), None);
    }

    #[test]
    fn dedupe_none_for_unrelated_garbage() {
        if !have_ru_dict() {
            return;
        }
        assert_eq!(dedupe_trailing_repeat("бгыджмнф"), None);
    }

    #[test]
    fn dedupe_does_not_over_trigger_on_real_repetitive_looking_words() {
        if !have_ru_dict() {
            return;
        }
        // "мама" ends in "ма" repeated, but stripping to "ма" isn't a standalone dictionary word.
        assert_eq!(dedupe_trailing_repeat("мама"), None);
    }

    #[test]
    fn dedupe_none_for_short_words() {
        // n <= 2*k guard fires regardless of dictionary availability — nothing to dedupe on
        // a 2-3 char word.
        assert_eq!(dedupe_trailing_repeat("но"), None);
        assert_eq!(dedupe_trailing_repeat("да"), None);
    }

    #[test]
    fn missing_language_resolves_unknown_not_panic() {
        assert!(!is_known_word_in("xx_XX", "anything"));
    }
}
