//! Fixed-choice menu: arrow-key select with highlight on a real terminal, numbered-prompt
//! fallback (reads a line: a number, or blank for the default) otherwise — piped input, CI,
//! and any caller's own unit tests (no real TTY attached to `cargo test`, so [`choose`]
//! transparently degrades to the fallback in that environment).

use std::io::{self, BufRead, Write};

/// Abstract key input for the pure selection core — decoupled from any real terminal library
/// so [`run_select`] is unit-testable with a plain `Vec<Key>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    Escape,
}

/// Result of a selection attempt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectOutcome {
    Selected(usize),
    Aborted,
}

/// Why [`choose`] / [`choose_numbered`] didn't produce a selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChooseError {
    /// stdin closed (EOF), or a blank line with no `default` to fall back to.
    Eof,
    /// User explicitly cancelled (arrow-mode Esc/q/Ctrl-C).
    Aborted,
    /// A line was read but didn't match any option.
    Invalid(String),
}

/// Pure, testable selection loop.
///
/// Renders `options` with the current index highlighted (starting at `default`, or the first
/// option if `None`), applies each `Key` in turn, and returns as soon as `Enter` or `Escape`
/// is seen. Running out of keys without either counts as [`SelectOutcome::Aborted`] (mirrors
/// EOF on a real terminal).
pub fn run_select<W: Write>(
    options: &[&str],
    default: Option<usize>,
    keys: impl IntoIterator<Item = Key>,
    output: &mut W,
) -> io::Result<SelectOutcome> {
    let mut current = default.unwrap_or(0).min(options.len().saturating_sub(1));
    render(options, current, output, false)?;

    for key in keys {
        match key {
            Key::Up => {
                current = if current == 0 {
                    options.len() - 1
                } else {
                    current - 1
                };
                render(options, current, output, true)?;
            }
            Key::Down => {
                current = (current + 1) % options.len();
                render(options, current, output, true)?;
            }
            Key::Enter => return Ok(SelectOutcome::Selected(current)),
            Key::Escape => return Ok(SelectOutcome::Aborted),
        }
    }
    Ok(SelectOutcome::Aborted)
}

/// Render the option list, highlighting `current`. When `redraw` is true, first move the
/// cursor back up over the previous render — real-terminal only trick; harmless (just extra
/// bytes) when captured by a test into a `Vec<u8>`.
///
/// Raw terminal mode disables the usual `\n` → `\r\n` translation (no ONLCR), so a bare `\n`
/// (what `writeln!` emits) moves down a line *without* returning to column 0 — each redraw then
/// drifts one render further right, producing exactly the smeared "❯ No   No  ❯ No" garbage a
/// real terminal shows if you don't emit `\r` yourself. Every line here writes `\r` (return to
/// column 0) + `\x1b[K` (clear to end of line) before its content, and ends with an explicit
/// `\r\n` — never bare `writeln!`.
fn render<W: Write>(
    options: &[&str],
    current: usize,
    output: &mut W,
    redraw: bool,
) -> io::Result<()> {
    if redraw {
        write!(output, "\x1b[{}A", options.len())?;
    }
    for (i, opt) in options.iter().enumerate() {
        write!(output, "\r\x1b[K")?;
        if i == current {
            write!(output, "\x1b[36m❯ {opt}\x1b[0m\r\n")?;
        } else {
            write!(output, "  {opt}\r\n")?;
        }
    }
    output.flush()
}

/// Whether both stdin and stdout are a real interactive terminal.
///
/// This is the precondition for arrow-key selection. Returns `false` under a pipe, a redirect,
/// or `cargo test` (no controlling TTY).
pub fn is_interactive_tty() -> bool {
    atty::is(atty::Stream::Stdin) && atty::is(atty::Stream::Stdout)
}

/// Numbered-prompt fallback.
///
/// Prints `prompt`, then each option as `N) label`, marking `default` (if any) with
/// `(default)`. A blank line accepts the default when there is one, otherwise it's
/// [`ChooseError::Eof`] — some choices (e.g. meeting vs. batch) have no sane default and
/// must be answered explicitly.
pub fn choose_numbered<R: BufRead, W: Write>(
    prompt: &str,
    options: &[&str],
    default: Option<usize>,
    input: &mut R,
    output: &mut W,
) -> Result<usize, ChooseError> {
    writeln!(output, "{prompt}").ok();
    for (i, opt) in options.iter().enumerate() {
        let marker = if default == Some(i) { " (default)" } else { "" };
        writeln!(output, "  {}) {}{}", i + 1, opt, marker).ok();
    }
    write!(output, "Choice (1-{}): ", options.len()).ok();
    let _ = output.flush();

    let mut line = String::new();
    match input.read_line(&mut line) {
        Ok(0) => return Err(ChooseError::Eof),
        Err(e) => return Err(ChooseError::Invalid(format!("read stdin: {e}"))),
        _ => {}
    }

    let trimmed = line.trim();
    if trimmed.is_empty() {
        return default.ok_or(ChooseError::Eof);
    }
    match trimmed.parse::<usize>() {
        Ok(n) if n >= 1 && n <= options.len() => Ok(n - 1),
        _ => Err(ChooseError::Invalid(trimmed.to_string())),
    }
}

/// Real-terminal arrow-key select.
///
/// Enables raw mode, reads key events, and redraws the highlighted list in place. Not
/// unit-tested (needs an actual TTY) — [`choose`] only calls this when [`is_interactive_tty`]
/// is true, so headless/CI/test runs never touch it.
pub fn select_on_terminal(
    prompt: &str,
    options: &[&str],
    default: Option<usize>,
) -> io::Result<SelectOutcome> {
    use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    let mut stdout = io::stdout();
    writeln!(stdout, "{prompt}")?;
    enable_raw_mode()?;

    let mut current = default.unwrap_or(0).min(options.len().saturating_sub(1));
    let result = (|| -> io::Result<SelectOutcome> {
        render(options, current, &mut stdout, false)?;
        loop {
            let Event::Key(key) = event::read()? else {
                continue;
            };
            if key.kind != KeyEventKind::Press {
                continue;
            }
            match key.code {
                KeyCode::Up | KeyCode::Char('k') => {
                    current = if current == 0 {
                        options.len() - 1
                    } else {
                        current - 1
                    };
                    render(options, current, &mut stdout, true)?;
                }
                KeyCode::Down | KeyCode::Char('j') => {
                    current = (current + 1) % options.len();
                    render(options, current, &mut stdout, true)?;
                }
                KeyCode::Enter => {
                    collapse_to_choice(options, Some(current), &mut stdout)?;
                    return Ok(SelectOutcome::Selected(current));
                }
                KeyCode::Esc | KeyCode::Char('q') => {
                    collapse_to_choice(options, None, &mut stdout)?;
                    return Ok(SelectOutcome::Aborted);
                }
                KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                    collapse_to_choice(options, None, &mut stdout)?;
                    return Ok(SelectOutcome::Aborted);
                }
                _ => {}
            }
        }
    })();

    disable_raw_mode()?;
    result
}

/// Erase the rendered option list and leave, at most, a single line behind: the chosen
/// option (`Some(i)`) or nothing at all (`None`, on abort). Without this the terminal fills
/// up with every already-decided item's full `❯ Accept / Edit / Drop` menu, one block per
/// input, instead of a clean one-line-per-decision scrollback.
fn collapse_to_choice<W: Write>(
    options: &[&str],
    chosen: Option<usize>,
    output: &mut W,
) -> io::Result<()> {
    write!(output, "\x1b[{}A\x1b[J", options.len())?;
    if let Some(i) = chosen {
        write!(output, "\x1b[32m✓ {}\x1b[0m\r\n", options[i])?;
    }
    output.flush()
}

/// Present a fixed-choice menu, dispatching automatically.
///
/// Uses arrow-key select with highlight on a real interactive terminal
/// ([`select_on_terminal`]), numbered fallback ([`choose_numbered`]) otherwise. If the
/// terminal path itself errors (raw mode unsupported, etc.), degrades to the numbered
/// fallback rather than failing outright. `default` is `None` when there's no sane default
/// and the user must answer explicitly (e.g. meeting vs. batch).
pub fn choose<R: BufRead, W: Write>(
    prompt: &str,
    options: &[&str],
    default: Option<usize>,
    input: &mut R,
    output: &mut W,
) -> Result<usize, ChooseError> {
    if is_interactive_tty() {
        match select_on_terminal(prompt, options, default) {
            Ok(SelectOutcome::Selected(i)) => return Ok(i),
            Ok(SelectOutcome::Aborted) => return Err(ChooseError::Aborted),
            Err(_) => {} // fall through to the numbered prompt below
        }
    }
    choose_numbered(prompt, options, default, input, output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn run_select_enter_immediately_picks_default() {
        let mut output = Vec::new();
        let outcome = run_select(&["A", "B"], Some(0), [Key::Enter], &mut output).unwrap();
        assert_eq!(outcome, SelectOutcome::Selected(0));
    }

    #[test]
    fn run_select_no_default_starts_at_first() {
        let mut output = Vec::new();
        let outcome = run_select(&["A", "B"], None, [Key::Enter], &mut output).unwrap();
        assert_eq!(outcome, SelectOutcome::Selected(0));
    }

    #[test]
    fn run_select_down_then_enter_picks_next() {
        let mut output = Vec::new();
        let outcome = run_select(
            &["A", "B", "C"],
            Some(0),
            [Key::Down, Key::Enter],
            &mut output,
        )
        .unwrap();
        assert_eq!(outcome, SelectOutcome::Selected(1));
    }

    #[test]
    fn run_select_up_wraps_to_last() {
        let mut output = Vec::new();
        let outcome = run_select(
            &["A", "B", "C"],
            Some(0),
            [Key::Up, Key::Enter],
            &mut output,
        )
        .unwrap();
        assert_eq!(outcome, SelectOutcome::Selected(2));
    }

    #[test]
    fn run_select_down_wraps_to_first() {
        let mut output = Vec::new();
        let outcome = run_select(
            &["A", "B", "C"],
            Some(2),
            [Key::Down, Key::Enter],
            &mut output,
        )
        .unwrap();
        assert_eq!(outcome, SelectOutcome::Selected(0));
    }

    #[test]
    fn run_select_escape_aborts() {
        let mut output = Vec::new();
        let outcome =
            run_select(&["A", "B"], Some(0), [Key::Down, Key::Escape], &mut output).unwrap();
        assert_eq!(outcome, SelectOutcome::Aborted);
    }

    #[test]
    fn run_select_exhausted_keys_aborts() {
        let mut output = Vec::new();
        let outcome = run_select(&["A", "B"], Some(0), [Key::Down], &mut output).unwrap();
        assert_eq!(outcome, SelectOutcome::Aborted);
    }

    #[test]
    fn render_never_emits_bare_newline() {
        // Regression: raw terminal mode has no ONLCR translation, so a bare `\n` (what
        // `writeln!` emits) moves down a line without returning to column 0 — every redraw
        // then drifts one render further right, producing exactly the smeared
        // "❯ No   No  ❯ No" garbage a real terminal showed before this was `\r\n`-everywhere.
        let mut output = Vec::new();
        run_select(
            &["No", "Yes"],
            Some(0),
            [Key::Down, Key::Up, Key::Enter],
            &mut output,
        )
        .unwrap();
        let printed = String::from_utf8(output).unwrap();
        for line in printed.split("\r\n") {
            assert!(
                !line.contains('\n'),
                "bare \\n found outside \\r\\n: {printed:?}"
            );
        }
    }

    #[test]
    fn collapse_to_choice_leaves_only_the_chosen_line() {
        // Regression: after picking an option on a real terminal, the other options (and the
        // now-stale highlight) used to stay on screen forever — every already-decided input
        // left its full menu behind, filling the scrollback with dead "❯ Accept/Edit/Drop"
        // blocks. Collapsing to one confirmation line keeps that history readable.
        let mut output = Vec::new();
        super::collapse_to_choice(&["Accept", "Edit", "Drop"], Some(0), &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(printed.starts_with("\x1b[3A\x1b[J"), "{printed:?}");
        assert!(printed.contains("✓ Accept"), "{printed:?}");
        assert!(printed.ends_with("\r\n"), "{printed:?}");
        assert!(!printed.contains("Edit"), "{printed:?}");
        assert!(!printed.contains("Drop"), "{printed:?}");
    }

    #[test]
    fn collapse_to_choice_none_leaves_no_confirmation_line() {
        let mut output = Vec::new();
        super::collapse_to_choice(&["Accept", "Edit", "Drop"], None, &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert_eq!(printed, "\x1b[3A\x1b[J");
    }

    #[test]
    fn run_select_highlights_current_with_marker() {
        let mut output = Vec::new();
        run_select(&["Overwrite", "Reuse"], Some(1), [Key::Enter], &mut output).unwrap();
        let printed = String::from_utf8(output).unwrap();
        // The highlighted (default) line carries the "❯ " marker; the other doesn't.
        assert!(printed.contains("❯ Reuse"), "{printed}");
        assert!(printed.contains("  Overwrite"), "{printed}");
        assert!(!printed.contains("❯ Overwrite"), "{printed}");
    }

    #[test]
    fn choose_numbered_blank_picks_default() {
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Ok(1));
    }

    #[test]
    fn choose_numbered_blank_without_default_errors() {
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], None, &mut input, &mut output);
        assert_eq!(result, Err(ChooseError::Eof));
    }

    #[test]
    fn choose_numbered_explicit_number() {
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Ok(0));
    }

    #[test]
    fn choose_numbered_eof_errors() {
        let mut input = Cursor::new(Vec::new());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Err(ChooseError::Eof));
    }

    #[test]
    fn choose_numbered_out_of_range_is_invalid() {
        let mut input = Cursor::new(b"9\n".to_vec());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Err(ChooseError::Invalid("9".to_string())));
    }

    #[test]
    fn choose_numbered_non_numeric_is_invalid() {
        let mut input = Cursor::new(b"bogus\n".to_vec());
        let mut output = Vec::new();
        let result = choose_numbered("Pick one:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Err(ChooseError::Invalid("bogus".to_string())));
    }

    #[test]
    fn choose_numbered_renders_default_marker() {
        let mut input = Cursor::new(b"\n".to_vec());
        let mut output = Vec::new();
        choose_numbered(
            "Existing outputs:",
            &[
                "Overwrite / reprocess from scratch",
                "Continue / reuse existing",
            ],
            Some(1),
            &mut input,
            &mut output,
        )
        .unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(
            printed.contains("2) Continue / reuse existing (default)"),
            "{printed}"
        );
        assert!(
            printed.contains("1) Overwrite / reprocess from scratch"),
            "{printed}"
        );
    }

    #[test]
    fn choose_numbered_no_default_has_no_marker() {
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        choose_numbered(
            "Pick:",
            &["Meeting", "Batch"],
            None,
            &mut input,
            &mut output,
        )
        .unwrap();
        let printed = String::from_utf8(output).unwrap();
        assert!(!printed.contains("(default)"), "{printed}");
    }

    #[test]
    fn choose_falls_back_to_numbered_without_tty() {
        // cargo test has no controlling TTY, so choose() always takes this path here —
        // exercises the actual dispatcher, not just choose_numbered directly.
        let mut input = Cursor::new(b"1\n".to_vec());
        let mut output = Vec::new();
        let result = choose("Pick:", &["A", "B"], Some(1), &mut input, &mut output);
        assert_eq!(result, Ok(0));
    }
}
