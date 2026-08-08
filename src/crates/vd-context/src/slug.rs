//! Case-insensitive Context name normalization (ADR 0021): "IT Backend" and
//! "it-backend" must resolve to the same on-disk directory.

/// Lowercase, collapse any run of non-alphanumeric characters to a single
/// `-`, trim leading/trailing `-`. Idempotent: `slugify(slugify(x)) ==
/// slugify(x)`.
pub fn slugify(name: &str) -> String {
    let mut out = String::with_capacity(name.len());
    let mut pending_dash = false;
    for c in name.chars() {
        if c.is_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.extend(c.to_lowercase());
        } else if !out.is_empty() {
            pending_dash = true;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lowercases_and_dashes_spaces() {
        assert_eq!(slugify("IT Backend"), "it-backend");
    }

    #[test]
    fn already_slugified_is_unchanged() {
        assert_eq!(slugify("it-backend"), "it-backend");
    }

    #[test]
    fn is_idempotent() {
        let once = slugify("Coaching / Psychology (RU)");
        let twice = slugify(&once);
        assert_eq!(once, twice);
    }

    #[test]
    fn collapses_runs_of_punctuation() {
        assert_eq!(slugify("a   b--c__d"), "a-b-c-d");
    }

    #[test]
    fn trims_leading_and_trailing_punctuation() {
        assert_eq!(slugify("  --Frontend!! "), "frontend");
    }

    #[test]
    fn cyrillic_is_preserved_lowercased() {
        assert_eq!(slugify("Коучинг РУ"), "коучинг-ру");
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(slugify(""), "");
        assert_eq!(slugify("   "), "");
    }
}
