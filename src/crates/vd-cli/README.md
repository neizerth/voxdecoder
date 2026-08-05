# vd-cli

Shared terminal UX primitives for VoxDecoder's CLI processes: fixed-choice menus and
tabular listings, so each CLI (`vd-audio`, `vd-meeting`, …) doesn't hand-roll its own.

## Public API

```rust
pub fn choose<R: BufRead, W: Write>(
    prompt: &str,
    options: &[&str],
    default: Option<usize>,
    input: &mut R,
    output: &mut W,
) -> Result<usize, ChooseError>

pub fn render_table(headers: &[&str], rows: &[Vec<String>]) -> String
```

## Choices: `choose`

Arrow-key select with a highlighted `❯` marker on a real interactive terminal; a numbered
`1)`/`2)`/… prompt (reads a line, blank accepts `default` if one was given) otherwise — piped
input, CI, or a caller's own unit tests. `default: None` means there's no sane default and the
user must answer explicitly (e.g. meeting vs. batch); `default: Some(i)` pre-highlights /
auto-accepts option `i`.

Dispatch is automatic — [`is_interactive_tty`] checks stdin *and* stdout are both a real TTY,
so this never triggers under `cargo test` (no controlling terminal) or a pipe. Callers that
need the real-terminal or fallback path explicitly can call [`select_on_terminal`] /
[`choose_numbered`] directly.

```rust
let options = ["Overwrite / reprocess from scratch", "Continue / reuse existing"];
match vd_cli::choose("Existing outputs found:", &options, Some(1), &mut stdin, &mut stdout) {
    Ok(0) => /* overwrite */,
    Ok(_) => /* reuse */,
    Err(vd_cli::ChooseError::Eof | vd_cli::ChooseError::Aborted) => /* no answer */,
    Err(vd_cli::ChooseError::Invalid(s)) => /* bad input */,
}
```

## Tables: `render_table`

Pure formatting — column widths are the max of the header and every cell in that column,
cells right-padded with spaces, columns joined with `|`. Returns a `String`; printing is the
caller's job.

```rust
let rows = vec![
    vec!["job-1".into(), "running".into(), "audio".into()],
    vec!["job-2".into(), "queued".into(), "meeting".into()],
];
println!("{}", vd_cli::render_table(&["ID", "STATUS", "KIND"], &rows));
```

## Design notes

- **Pure core, thin real-terminal adapter.** [`run_select`] drives the selection loop from an
  abstract `Key` iterator (`Up`/`Down`/`Enter`/`Escape`) and is fully unit-tested with a plain
  `Vec<Key>`. [`select_on_terminal`] is the only piece that touches a real terminal
  (`crossterm` raw mode + key events) and is deliberately *not* unit-tested — there's no TTY in
  CI to test it against. It reuses the same rendering helper as `run_select`, so the two paths
  can't visually drift apart.
- **Fallback keeps every existing caller's tests green.** `cargo test` has no controlling TTY,
  so [`choose`] always takes the [`choose_numbered`] path in test environments — callers that
  already had numbered-prompt tests (mocked `Cursor<Vec<u8>>` stdin) keep passing unchanged
  after switching to `choose`.
- **No unsafe code here.** Raw-mode terminal control is `crossterm`'s problem, not ours — the
  workspace forbids `unsafe_code` in its own crates; depending on a vetted external crate for
  the one place that genuinely needs it is the intended way out.

```bash
cargo test -p vd-cli
```
