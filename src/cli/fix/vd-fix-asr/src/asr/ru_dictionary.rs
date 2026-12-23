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

/// Cache key is `(dict_dir, lang)`, not just `lang` — a Context's own `dictionaries/`
/// subdir (ADR 0021) is a *different* directory than the global upward-search result, so
/// caching by language alone would let whichever one loaded first silently win for the rest
/// of the process. Directory-keyed caching is also what makes this module safe to unit-test
/// in parallel (`cargo test` runs all tests in one process): each test's own tempdir is a
/// distinct key, never colliding with another test's.
type DictCache = HashMap<(PathBuf, String), Option<&'static Dictionary>>;

fn cache() -> &'static Mutex<DictCache> {
    static CACHE: OnceLock<Mutex<DictCache>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn dictionary_in_dir(dict_dir: &std::path::Path, lang: &str) -> Option<&'static Dictionary> {
    let key = (dict_dir.to_path_buf(), lang.to_string());
    let mut guard = cache()
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    if let Some(entry) = guard.get(&key) {
        return *entry;
    }
    let aff = std::fs::read_to_string(dict_dir.join(format!("{lang}.aff"))).ok();
    let dic = std::fs::read_to_string(dict_dir.join(format!("{lang}.dic"))).ok();
    let loaded = aff.zip(dic).and_then(|(aff, dic)| {
        zspell::builder()
            .config_str(&aff)
            .dict_str(&dic)
            .build()
            .ok()
            .map(|d| &*Box::leak(Box::new(d)))
    });
    guard.insert(key, loaded);
    loaded
}

/// Load (and cache) the Hunspell dictionary for `lang` (e.g. `"ru_RU"`, `"en_US"`) from the
/// global `.voxdecoder/dictionaries/` (found by upward search from cwd). Returns `None` if
/// not found or fails to parse — callers must treat that as "cannot validate," never as "word
/// is invalid."
fn dictionary_for(lang: &str) -> Option<&'static Dictionary> {
    let dir = find_dictionaries_dir()?;
    dictionary_in_dir(&dir, lang)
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

/// Like [`is_known_word`], but checks each Context directory's own `dictionaries/` subdir
/// (ADR 0021 — `.voxdecoder/contexts/<name>/dictionaries/{lang}.{aff,dic}`, populated by
/// `vdctl context add`) before falling back to the global upward-search dictionary. The
/// first Context (in `context_dirs` order) that actually has the dictionary wins; this
/// mirrors "closer/more specific wins" already used by `autodiscover_project_dirs`.
pub fn is_known_word_with_context(word: &str, context_dirs: &[PathBuf]) -> bool {
    for base in context_dirs {
        let dict_dir = base.join("dictionaries");
        if dict_dir.is_dir() {
            if let Some(dict) = dictionary_in_dir(&dict_dir, "ru_RU") {
                return dict.check_word(word);
            }
        }
    }
    is_known_word(word)
}

/// If `word` ends with its own trailing fragment duplicated once (`отличноно` = `отлично` +
/// `но`), and stripping that duplication yields a known dictionary word (checked via
/// [`is_known_word_with_context`] — Context `dictionaries/` win over the global one; pass an
/// empty slice for the plain global-only lookup), return the stripped form. Tries fragment
/// lengths 1..=4 (covers syllable-length duplication, the ASR artifact shape this exists to
/// catch) and requires an exact character match on the fragment before even checking the
/// dictionary — this only fires on genuine repetition, never a fuzzy guess.
pub fn dedupe_trailing_repeat_with_context(word: &str, context_dirs: &[PathBuf]) -> Option<String> {
    dedupe_trailing_repeat_with(word, |candidate| {
        is_known_word_with_context(candidate, context_dirs)
    })
}

fn dedupe_trailing_repeat_with(word: &str, known: impl Fn(&str) -> bool) -> Option<String> {
    let chars: Vec<char> = word.chars().collect();
    let n = chars.len();
    for k in 1..=4 {
        if n <= 2 * k {
            continue;
        }
        let tail: String = chars[n - k..].iter().collect();
        let candidate: String = chars[..n - k].iter().collect();
        if candidate.ends_with(tail.as_str()) && known(&candidate) {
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
            dedupe_trailing_repeat_with_context("отличноно", &[]),
            Some("отлично".to_string())
        );
    }

    #[test]
    fn dedupe_none_for_already_correct_word() {
        if !have_ru_dict() {
            return;
        }
        assert_eq!(dedupe_trailing_repeat_with_context("отлично", &[]), None);
    }

    #[test]
    fn dedupe_none_for_unrelated_garbage() {
        if !have_ru_dict() {
            return;
        }
        assert_eq!(dedupe_trailing_repeat_with_context("бгыджмнф", &[]), None);
    }

    #[test]
    fn dedupe_does_not_over_trigger_on_real_repetitive_looking_words() {
        if !have_ru_dict() {
            return;
        }
        // "мама" ends in "ма" repeated, but stripping to "ма" isn't a standalone dictionary word.
        assert_eq!(dedupe_trailing_repeat_with_context("мама", &[]), None);
    }

    #[test]
    fn dedupe_none_for_short_words() {
        // n <= 2*k guard fires regardless of dictionary availability — nothing to dedupe on
        // a 2-3 char word.
        assert_eq!(dedupe_trailing_repeat_with_context("но", &[]), None);
        assert_eq!(dedupe_trailing_repeat_with_context("да", &[]), None);
    }

    #[test]
    fn missing_language_resolves_unknown_not_panic() {
        assert!(!is_known_word_in("xx_XX", "anything"));
    }

    /// Minimal, self-contained Hunspell pair — doesn't depend on the real bundled
    /// `.voxdecoder/dictionaries/ru_RU.{aff,dic}` being present, so these tests always run.
    fn write_minimal_dict(dir: &std::path::Path, lang: &str, word: &str) {
        std::fs::write(dir.join(format!("{lang}.aff")), "SET UTF-8\n").unwrap();
        std::fs::write(dir.join(format!("{lang}.dic")), format!("1\n{word}\n")).unwrap();
    }

    #[test]
    fn context_dictionary_wins_over_global_when_present() {
        let dir = tempfile::tempdir().unwrap();
        let ctx_dict_dir = dir.path().join("dictionaries");
        std::fs::create_dir_all(&ctx_dict_dir).unwrap();
        write_minimal_dict(&ctx_dict_dir, "ru_RU", "плюшка");

        assert!(is_known_word_with_context(
            "плюшка",
            &[dir.path().to_path_buf()]
        ));
        assert!(!is_known_word_with_context(
            "совершеннослучайное",
            &[dir.path().to_path_buf()]
        ));
    }

    #[test]
    fn context_dictionary_falls_back_to_global_when_context_has_none() {
        let dir = tempfile::tempdir().unwrap();
        // No dictionaries/ subdir under `dir` at all.
        let word_known_globally = is_known_word("привет");
        assert_eq!(
            is_known_word_with_context("привет", &[dir.path().to_path_buf()]),
            word_known_globally,
            "with no per-context dict, behavior must match the plain global lookup"
        );
    }

    #[test]
    fn context_dedupe_strips_using_context_dictionary() {
        let dir = tempfile::tempdir().unwrap();
        let ctx_dict_dir = dir.path().join("dictionaries");
        std::fs::create_dir_all(&ctx_dict_dir).unwrap();
        write_minimal_dict(&ctx_dict_dir, "ru_RU", "плюшка");

        assert_eq!(
            dedupe_trailing_repeat_with_context("плюшкашка", &[dir.path().to_path_buf()]),
            Some("плюшка".to_string())
        );
    }

    #[test]
    fn multiple_context_dirs_first_match_wins() {
        let first = tempfile::tempdir().unwrap();
        let second = tempfile::tempdir().unwrap();
        let first_dict = first.path().join("dictionaries");
        let second_dict = second.path().join("dictionaries");
        std::fs::create_dir_all(&first_dict).unwrap();
        std::fs::create_dir_all(&second_dict).unwrap();
        write_minimal_dict(&first_dict, "ru_RU", "альфа");
        write_minimal_dict(&second_dict, "ru_RU", "бета");

        let dirs = vec![first.path().to_path_buf(), second.path().to_path_buf()];
        assert!(is_known_word_with_context("альфа", &dirs));
        // "бета" only exists in the second dir, which never gets consulted because the
        // first dir already had a usable ru_RU dictionary — first-match-wins, not merged.
        assert!(!is_known_word_with_context("бета", &dirs));
    }
}
