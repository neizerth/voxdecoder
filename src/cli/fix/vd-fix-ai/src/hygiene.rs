//! Deterministic post-LLM hygiene — catches noise the model often leaves
//! (`э-э`, `да-да-да`, lowercase sentence starts). Runs after each chunk.
//! Never touches `**Speaker**` header lines.

/// Apply mechanical cleanup that should always ride with an AI polish pass.
pub fn apply(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (endl, body) = strip_trailing_newline(line);
        if is_speaker_header(body) {
            out.push_str(body);
            if endl {
                out.push('\n');
            }
            continue;
        }
        let cleaned = tidy_spaces(&collapse_stutter_runs(&strip_hesitation_syllables(body)));
        out.push_str(&cleaned);
        if endl {
            out.push('\n');
        }
    }
    capitalize_sentences(&out)
}

fn strip_trailing_newline(line: &str) -> (bool, &str) {
    if let Some(b) = line.strip_suffix('\n') {
        (true, b.strip_suffix('\r').unwrap_or(b))
    } else {
        (false, line)
    }
}

fn is_speaker_header(line: &str) -> bool {
    let t = line.trim();
    t.len() >= 4 && t.starts_with("**") && t.ends_with("**") && !t[2..t.len() - 2].contains("**")
}

fn is_sentence_punct(c: char) -> bool {
    matches!(c, '.' | '!' | '?' | '…')
}

fn is_hesitation_base(c: char) -> bool {
    matches!(c.to_lowercase().next().unwrap_or('\0'), 'э' | 'е' | 'а' | 'м')
}

/// `э-э`, `э-э-э`, `Э-ээ`, `а-а-а`, `м-м-м`, bare `эээ` / `ммм`.
fn strip_hesitation_syllables(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        if let Some(end) = match_hesitation(&chars, i) {
            let left_alnum = out
                .chars()
                .last()
                .is_some_and(|c| c.is_alphanumeric() || c == '»' || c == ')');
            let mut j = end;
            while j < chars.len() && matches!(chars[j], ',' | ';' | ':') {
                j += 1;
            }
            while j < chars.len() && chars[j].is_whitespace() {
                j += 1;
            }
            if left_alnum && j < chars.len() && !is_sentence_punct(chars[j]) && chars[j] != ',' {
                out.push(' ');
            }
            i = j;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn match_hesitation(chars: &[char], i: usize) -> Option<usize> {
    if i > 0 && chars[i - 1].is_alphanumeric() {
        return None;
    }
    if !is_hesitation_base(chars[i]) {
        return None;
    }
    let base = chars[i].to_lowercase().next()?;

    // Hyphenated: э-э / э-э-э / а-аа / м-м-м
    if i + 2 < chars.len() && chars[i + 1] == '-' {
        let mut j = i + 1;
        let mut letters = 1usize;
        while j < chars.len() {
            if chars[j] == '-' {
                j += 1;
                continue;
            }
            let cj = chars[j].to_lowercase().next().unwrap_or('\0');
            if cj == base {
                letters += 1;
                j += 1;
                continue;
            }
            break;
        }
        if letters >= 2 && j > i + 2 {
            return Some(j);
        }
    }

    // Bare repeats: эээ / ммм. For «а» require ≥3 so conjunction «а» survives.
    let min_rep = if base == 'а' { 3 } else { 2 };
    let mut j = i;
    while j < chars.len() {
        let cj = chars[j].to_lowercase().next().unwrap_or('\0');
        if cj == base {
            j += 1;
        } else {
            break;
        }
    }
    if j - i >= min_rep && (j == chars.len() || !chars[j].is_alphanumeric()) {
        return Some(j);
    }
    None
}

/// `да-да-да` / `нет-нет-нет` → single token.
fn collapse_stutter_runs(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0usize;
    while i < chars.len() {
        if let Some((end, kept)) = match_stutter(&chars, i) {
            out.push_str(kept);
            i = end;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

fn match_stutter(chars: &[char], i: usize) -> Option<(usize, &'static str)> {
    if i > 0 && chars[i - 1].is_alphanumeric() {
        return None;
    }
    let lower: String = chars[i..].iter().flat_map(|c| c.to_lowercase()).collect();
    let patterns: &[(&str, &str, &str)] = &[
        ("да-да-да-да-да", "да", "Да"),
        ("да-да-да-да", "да", "Да"),
        ("да-да-да", "да", "Да"),
        ("да-да", "да", "Да"),
        ("нет-нет-нет-нет", "нет", "Нет"),
        ("нет-нет-нет", "нет", "Нет"),
        ("нет-нет", "нет", "Нет"),
        ("угу-угу-угу", "угу", "Угу"),
        ("угу-угу", "угу", "Угу"),
        ("ага-ага-ага", "ага", "Ага"),
        ("ага-ага", "ага", "Ага"),
    ];
    for (pat, low, up) in patterns {
        if lower.starts_with(pat) {
            let end = i + pat.chars().count();
            let kept = if chars[i].is_uppercase() { *up } else { *low };
            return Some((end, kept));
        }
    }
    None
}

fn tidy_spaces(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut prev_space = false;
    for c in text.chars() {
        if c.is_whitespace() && c != '\n' && c != '\r' {
            if !prev_space && !out.is_empty() {
                out.push(' ');
                prev_space = true;
            }
        } else {
            if matches!(c, ',' | '.' | '!' | '?' | ';' | ':') && out.ends_with(' ') {
                out.pop();
            }
            out.push(c);
            prev_space = false;
        }
    }
    out.trim_end_matches(|c: char| c == ' ' || c == '\t')
        .to_string()
}

fn capitalize_sentences(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut cap_next = true;
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            out.push_str("**");
            i += 2;
            while i < chars.len() {
                out.push(chars[i]);
                if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
                    out.push('*');
                    i += 2;
                    break;
                }
                i += 1;
            }
            cap_next = true;
            continue;
        }
        if c == '\n' {
            out.push(c);
            cap_next = true;
            i += 1;
            continue;
        }
        if cap_next && c.is_alphabetic() {
            for u in c.to_uppercase() {
                out.push(u);
            }
            cap_next = false;
            i += 1;
            continue;
        }
        out.push(c);
        if is_sentence_punct(c) {
            cap_next = true;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strips_hee_and_collapses_da_da() {
        let in_ = "**Николай**\nТы пишешь, э-э-э, заранее. Да-да-да. Всё ок.\n";
        let out = apply(in_);
        assert!(!out.to_lowercase().contains("э-э"), "{out}");
        assert!(!out.to_lowercase().contains("да-да"), "{out}");
        assert!(out.contains("Да."), "{out}");
        assert!(out.contains("**Николай**"), "{out}");
        assert!(out.contains("Ты пишешь, заранее."), "{out}");
    }

    #[test]
    fn capitalizes_after_punct_and_header() {
        let in_ = "**Владимир**\nмы увиделись? всё хорошо.\n";
        let out = apply(in_);
        assert!(out.contains("Мы увиделись?"), "{out}");
        assert!(out.contains("Всё хорошо."), "{out}");
    }

    #[test]
    fn strips_bare_eee() {
        let out = apply("Ну давай эээ вот так.");
        assert!(!out.contains("эээ"), "{out}");
        assert!(out.to_lowercase().contains("ну давай"), "{out}");
    }

    #[test]
    fn keeps_conjunction_a() {
        let out = apply("Было тепло, а вечером холодно.");
        assert!(out.contains(" а вечером "), "{out}");
    }
}
