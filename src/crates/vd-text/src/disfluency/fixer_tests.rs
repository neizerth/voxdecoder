use super::*;

#[test]
fn test_mode_allows() {
    assert!(!Mode::Off.allows(Confidence::Certain));
    assert!(Mode::Light.allows(Confidence::Certain));
    assert!(!Mode::Light.allows(Confidence::Likely));
    assert!(Mode::Normal.allows(Confidence::Likely));
    assert!(Mode::Aggressive.allows(Confidence::Unsafe));
}

#[test]
fn glued_onset_fixed_in_light_mode() {
    let fixer = DisfluencyFixer::new("ru", Mode::Light);
    let (out, hits) = fixer.fix_text("Ччисто никаких ошибок");
    assert!(hits.iter().any(|h| h.rule_id == "glued_onset"));
    assert!(out.starts_with("Чисто "), "got: {out}");
}

#[test]
fn ddavay_collapsed() {
    let fixer = DisfluencyFixer::new("ru", Mode::Light);
    let (out, _) = fixer.fix_text("Ддавай попробуем");
    assert_eq!(out, "Давай попробуем");
}
