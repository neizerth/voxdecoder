# ADR 0018 — `vd-audio`: Unified Local Entrypoint Submitting to the Runtime

**Status:** Implemented — `vd-audio` crate shipped (CLI, interactive wizard, `--docs`, meeting/batch modes)
**Type:** ADR
**Date:** 2026-08-05

**Related:** [`vd-pipeline`](../../src/cli/process/vd-pipeline/) · [`vd-meeting`](../../src/cli/process/vd-meeting/) · [`vd-srv`](../../src/cli/manage/vd-srv/) (Runtime API: [`api/dispatch.rs`](../../src/cli/manage/vd-srv/src/api/dispatch.rs), client: [`api/client.rs`](../../src/cli/manage/vd-srv/src/api/client.rs)) · [`vd-classify`](../../src/crates/vd-classify/) · [`vdctl`](../../src/cli/manage/vdctl/) (Golden Rule, `link.rs`) · [ADR 0008](0008-input-resolution-layer.md) · [ADR 0017](0017-job-scoped-workspaces-and-interactive-local-run.md)

---

## Motivation

ADR 0017 gave `vd-pipeline run` and `vd-meeting run` real interactive CLIs — filename classification, an accept/edit/drop menu, context auto-detect. But a human at a terminal still has to know, up front, which of the two binaries to invoke, and neither binary is on `PATH` by default (only `vdctl` is, via `vdctl link`). There is no single command that means "process this" regardless of whether "this" is one audio file, a folder of per-speaker tracks, or a meeting mix.

Separately: `vd-pipeline run` / `vd-meeting run` build a `Job` and hand it straight to an in-process `Executor` (`vd-meeting`'s `planner::submit_job` name is misleading — it never talks to `vd-srv`; confirmed by reading `src/cli/process/vd-meeting/src/planner/submit.rs`). This bypasses `vd-srv`'s Job Store entirely: no entry in `vdctl status`, no `job.events` progress, no artifact indexing, and it directly contradicts `vdctl`'s documented Golden Rule (`vdctl/README.md`): *"Everything that processes user data goes through the Runtime."* Today, nothing does — the two processing CLIs run locally instead.

## Problem

1. **No unified entrypoint.** A user (or a script) must already know "single file → `vd-pipeline`, multiple files that might be a meeting → `vd-meeting`" and construct the right flags for each.
2. **Local execution bypasses the Runtime.** `vd-pipeline`/`vd-meeting` CLI runs are invisible to `vd-srv` — no `vdctl status` entry, no `job.events`, no `artifact.list`, no cross-client visibility (e.g. Desktop watching the same job). Only Runtime-submitted Jobs (via `vd-srv`'s `job.submit` / `plan.audio` / `plan.meeting` RPCs) get that.
3. **`PATH` linking is `vdctl`-only.** `link_vdctl()` (`src/cli/manage/vdctl/src/link.rs:43`) hardcodes the binary name `vdctl` end to end (`resolve_source` looks only for a `target/{profile}/vdctl[.exe]`, `link_vdctl` writes only `~/.cargo/bin/vdctl`). No other CLI in this workspace is ever placed on `PATH`.
4. **No removal path exists yet to keep in sync.** `vdctl uninstall` and `Command_::Reset` are both `Err(Error::NotImplemented(...))` stubs today (`update/mod.rs:20-25`, `cli/mod.rs:390`) — there is no working "remove from PATH" flow for *anything*, `vdctl` included. Any new linked binary must not be forgotten once removal is eventually implemented.

## Goal

A new `vd-audio` CLI (crate: `src/cli/process/vd-audio`) that:

- Is the default local entrypoint: `vd-audio <path...>` with no other flags handles the common case.
- Decides single-audio vs. meeting from the inputs, asking the user when it's genuinely ambiguous rather than guessing.
- Submits real Runtime Jobs via `vd-srv` (`plan.audio` / `plan.meeting` with `execute: true`) — the first local CLI in this workspace to actually honor the Golden Rule — instead of running an `Executor` in-process.
- Reports progress and final artifact paths back to the terminal by polling the same Runtime API `vdctl`/`vd-mcp` already use.
- Gets placed on `PATH` by the same mechanism as `vdctl`, generalized to cover `vdctl` + `vd-audio` (`vd-pipeline`/`vd-meeting` stay off `PATH`, unchanged).

`vd-pipeline` and `vd-meeting` are not replaced — they remain the direct, local, Runtime-independent CLIs (useful for debugging, CI, or environments without `vd-srv` running). `vd-audio` is the new default path on top of the Runtime.

---

## Decision

### A. Location and shape

New crate at `src/cli/process/vd-audio` (workspace member, binary `vd-audio`), alongside `vd-pipeline`/`vd-meeting` — not under `cli/manage`. `vd-audio` processes user data (it just does so via a Runtime API call instead of an in-process `Executor`); `cli/manage` is reserved for platform-lifecycle tools per `vdctl`'s documented philosophy (`vdctl never performs media processing`). Confirmed with the user before drafting this ADR.

### B. Input classification: single vs. batch vs. meeting

- **No args**: scan the current directory (same media-extension filter `vd-meeting`'s wizard already uses — reuse `is_media_file`, move it to `vd-classify` or a shared spot rather than duplicating).
- **One media file** (explicit path, or the only one found): submit as a single-audio Job (`plan.audio`), same as `vd-pipeline run -i`.
- **Multiple media files, no `--meeting`/`--batch` flag**: **always ask** — "Обработать как одну встречу (объединить как участников) или как отдельные записи по одной?" via the same terminal menu primitive (`vd_pipeline::interactive::run`) `vd-meeting`'s wizard already uses. Confirmed with the user: classification heuristics alone (mix-token + participant-name detection) are not trusted to decide this silently — false positives on ambiguous filenames would silently pick the wrong pipeline.
- **Explicit `--meeting`**: skip the prompt, always treat inputs as one meeting.
- **Explicit `--batch`**: skip the prompt, submit N independent single-audio Jobs (see Decision F).

### C. Dispatch mechanism: Runtime API, not local `Executor`, not subprocess shelling

`vd-audio` depends on `vd-srv` as a library (same pattern `vdctl`/`vd-mcp` already use — see `vd-mcp/src/client/mod.rs`) and does not shell out to `vd-pipeline` or `vd-meeting`.

Shipped correction: the crate also depends on `vd-pipeline`, and only for `vd_pipeline::interactive::run`. It does not link `vd-meeting` and does not call the Executor. The earlier “never links `vd-pipeline`” sentence is superseded by that interactive-only dependency.

Flow:
1. Resolve the Runtime endpoint via `vd_srv::api::resolve_endpoint` (same `VD_TRANSPORT` / `VD_SOCKET` / `VD_TCP` env vars and config precedence `vdctl`/`vd-mcp` already honor — one endpoint-resolution story workspace-wide, not a fourth reimplementation).
2. Build `AudioRequest` (single file) or `MeetingPlanRequest` (meeting) — these already mirror `vd-pipeline::cli::RunArgs` / `vd-meeting::cli::RunArgs` field-for-field (`src/cli/manage/vd-srv/src/plan/*.rs`), so CLI-flag-to-request-struct mapping is direct, no new plumbing.
3. For the meeting path, run classification (`vd_classify::classify_inputs`) and the same accept/edit/drop confirm loop `vd-meeting --interactive` uses, then translate `ClassifiedInput` → `MeetingInput` (shapes already align: `role`/`path`/`participant`).
4. Call `plan.audio` / `plan.meeting` with `params.execute = true` via `vd_srv::api::call(&endpoint, method, params)`.
5. Poll `job.status` (simple interval poll — matches what `vdctl status`/`wait` already do; no need to invent a second progress-streaming mechanism for a first cut) until terminal state.
6. On success, call `artifact.list` and print output paths; on failure, print the Job's last error / `job.events` tail.

### D. Runtime lifecycle: `vd-audio` never starts or stops `vd-srv`

Per the Golden Rule ("Everything that modifies the platform → `vdctl`"), `vd-audio` must not spawn or manage the `vd-srv` process itself. If `resolve_endpoint`/the first RPC call fails to connect, `vd-audio` prints a clear, actionable error and exits — e.g. `Runtime not reachable. Start it: vdctl up` — rather than silently launching a daemon behind the user's back.

### E. `--dry-run` / `--json` parity

Both existing CLIs support `--dry-run` (print the planned Job, don't execute) and `--json`. `vd-audio` keeps the same flags, mapped to `execute: false` on `plan.audio`/`plan.meeting` for dry-run, and the same `--json` output contract `vdctl`'s "thin CLI" philosophy already establishes workspace-wide.

### F. Batch mode (`--batch`, multiple non-meeting files)

Out of scope for the first cut beyond "submit N independent `plan.audio` Jobs sequentially, print per-file progress/result." Parallel batch submission (respecting `queue.status`/worker capacity) is a natural follow-up but not required for `vd-audio` to ship — flag for a later ADR amendment rather than blocking this one.

### G. `PATH` linking: generalize `vdctl link` for `vdctl` + `vd-audio` only

Generalize `src/cli/manage/vdctl/src/link.rs`:
- `resolve_source(workspace, prefer, bin_name)` — parameterize the binary name instead of hardcoding `"vdctl"`.
- `link_binary(source, dest_name)` (rename of `link_vdctl`) — parameterize the destination link name.
- `link_cmd()` in `cli/mod.rs` iterates a fixed list: **`vdctl`, `vd-audio`** only.

`vd-pipeline` / `vd-meeting` are **not** linked onto `PATH`. They stay reachable via `cargo run -p vd-pipeline --` / `cargo run -p vd-meeting --` for direct/local/debug use, same as today — `vd-audio` is the only supported unified entrypoint on `PATH`. Confirmed with the user: the earlier draft's four-binary list was reconsidered down to two once `vd-audio` existed as the real public front door.

`vdctl dev init` / `vdctl link` then put both on `PATH` in one pass, same shape as today's single-binary flow.

### H. Removal parity (forward-looking only)

`vdctl uninstall` / `Command_::Reset` are `NotImplemented` stubs today — nothing currently removes any symlink, `vdctl`'s own included. No removal code is being added in this ADR. Noted here so that whoever implements real `uninstall`/`unlink` later does it once, generically, over the same `vdctl` + `vd-audio` list from Decision G — not `vdctl`-only with `vd-audio` forgotten.

---

## Consequences

- **New operational dependency for the default path.** `vd-audio <file>` requires `vd-srv` running (`vdctl up`/`ensure`) — a real behavior change from `vd-pipeline run -i file` today, which needs nothing but the binary itself. This must be documented prominently (`vd-audio --help`, README) so it doesn't read as a mysterious new failure mode.
- **Real payoff for that dependency:** every `vd-audio` run gets Job Store tracking (`vdctl status`), the ADR 0017 cache (`$VD_HOME/cache/{key}/`, same resume semantics), `job.events` history, and cross-client visibility (Desktop, MCP) — none of which `vd-pipeline run`/`vd-meeting run` give you today.
- `vd-pipeline`/`vd-meeting` keep their existing local, Runtime-independent behavior unchanged — this ADR adds a layer on top, it does not modify either existing CLI's execution model.
- One more workspace crate, one more `PATH` entry to keep documented (README, `vdctl doctor`'s notion of "expected binaries" if it has one — check `doctor/mod.rs` when implementing).

## Success criteria

- [ ] `vd-audio path/to/one-file.wav` submits a real Runtime Job (visible in `vdctl status`) and prints output artifact paths on completion.
- [ ] `vd-audio path/to/folder-with-many-files/` (no flag) prompts once ("meeting or batch?") before doing anything, using the existing terminal menu primitive — never guesses silently.
- [ ] `vd-audio --meeting a.wav b.wav c.wav` skips the prompt and submits a meeting Job with `vd-classify`-based per-file roles, confirmable via the same accept/edit/drop loop `vd-meeting --interactive` already has.
- [ ] `vd-audio` with `vd-srv` not running fails fast with an actionable message (`vdctl up`), never silently starts a daemon.
- [ ] `vdctl dev init` / `vdctl link` place `vdctl` and `vd-audio` on `PATH` in one pass; `resolve_source`/`link_binary` are generic over binary name, not `vdctl`-hardcoded. `vd-pipeline`/`vd-meeting` are deliberately not linked.
- [ ] `vd-audio --dry-run` / `--json` match the output-contract conventions `vdctl`'s thin-CLI philosophy already establishes.

## Implementation tasks (I1–I9)

Every task's definition of done includes unit tests for its new logic — a task is not complete on `cargo build` alone. This project has already shipped a completely broken function once on compile-only verification (`prune.rs`'s `parse_duration()` in ADR 0017 — see that ADR's Implementation status section). Do not commit — leave changes in the working tree. Do not batch tasks; finish one, move to the next. **I9 (review) runs only after I1–I8 are all done**, over the whole diff at once, not per-task.

**I1 — Crate scaffold + workspace registration**
Add `"src/cli/process/vd-audio"` to root `Cargo.toml` `members` (and `default-members`, matching how `vd-pipeline`/`vd-meeting` are listed). New `Cargo.toml`: binary `vd-audio`, deps `vd-srv` (path, for `api::{resolve_endpoint, call}`), `vd-classify`, `vd-pipeline` (path — **only** for `vd_pipeline::interactive::{run, MenuItem, MenuOutcome}**, never its `Executor`/`exec` module), `clap`, `serde`, `serde_json`, `atty`. `src/lib.rs` + `src/main.rs` + `src/cli/mod.rs` skeleton with `clap`-derived `RunArgs`/`ConfigArgs`, positional inputs, `--meeting`/`--batch` as mutually exclusive.
Tests required: CLI parsing (mirror `vd-pipeline`'s `tests/unit/cli.rs` shape) — shorthand positional-inserts-run, `--meeting`+`--batch` conflict → exit 2, `--dry-run`+`--json` combination.

**I2 — Input collection + single/meeting/batch decision**
Implement the decision table from `cli.md` (`# Single vs. meeting vs. batch`). Move `is_media_file`/media-extension list out of `vd-meeting/src/interactive/mod.rs` into a shared location (`vd-classify`, since both `vd-meeting` and `vd-audio` need it) — update `vd-meeting` to use the shared version instead of its private copy, don't duplicate the extension list a third time.
Tests required: every row of the decision table (0 args/cwd scan, 1 file, N files + `--meeting`, N files + `--batch`, N files + neither), shared `is_media_file` still passes `vd-meeting`'s existing tests after the move.

**I3 — Ambiguity prompt**
When inputs are ambiguous (N files, no flag, nothing forces a choice): show a two-option terminal prompt via `vd_pipeline::interactive::run` — meeting vs. batch. Non-TTY / EOF stdin with no flag set must **exit 2** with a message telling the user to pass `--meeting` or `--batch` explicitly — never guess.
Tests required: mocked-stdin happy path for both choices (`Cursor`, mirroring `vd_pipeline::interactive::run`'s own test pattern), EOF-aborts-with-exit-2.

**I4 — Runtime client + request builders**
`resolve_endpoint` wrapper matching `vdctl`/`vd-mcp`'s precedence (`--transport`/`--socket`/`--tcp` flags > `VD_TRANSPORT`/`VD_SOCKET`/`VD_TCP` env > config > `auto`) — read `vd-mcp/src/client/mod.rs::resolve` as the reference, don't reinvent the precedence order. `build_audio_request(path, &RunArgs) -> AudioRequest` and `build_meeting_request(&[ClassifiedInput], &RunArgs) -> MeetingPlanRequest` (field shapes: `vd-srv/src/plan/*.rs` — `AudioRequest`, `MeetingPlanRequest`, `MeetingInput`; `ClassifiedInput` → `MeetingInput` mapping is direct, both have `role`/`path`/`participant`-shaped fields already).
Tests required: request-builder field mapping from representative `RunArgs` (including optional fields left `None` when unset), endpoint precedence ordering (flag beats env beats config beats default — table-driven test over all four sources).

**I5 — Classification + confirm menu for the meeting path**
Reuse the classify → `MenuItem` → `vd_pipeline::interactive::run` → edit-string-parsing flow `vd-meeting/src/interactive/mod.rs` already implements — **do not** re-derive it from scratch by reading only `cli.md`'s summary. Since `vd-audio` must not link `vd-meeting` as a library (ADR Decision C), either (a) extract the classify+menu+edit-parsing logic shared between the two into a small new module in `vd-classify` (preferred — keeps both callers in sync) or (b) accept the duplication explicitly and say why in a comment. Flag which you chose in the final review.
Tests required: same coverage `vd-meeting/src/interactive/mod.rs`'s existing test module has (edit-string parsing valid/invalid, `ClassifiedInput`→state→`MeetingInput` conversion) — don't skip because "already tested elsewhere" if the logic got duplicated rather than shared.

**I6 — Submit, poll, report**
`plan.audio`/`plan.meeting` via `vd_srv::api::call(&endpoint, method, params)` with `execute: !dry_run`. On `--dry-run`: print the returned `job` field, exit 0, **no polling**. On real submit: poll `job.status(id)` at a fixed interval until a terminal state, rendering `--progress` output from the Job Store's step reports; on success call `artifact.list(id)` and print paths; on failure print `job.events(id)`'s tail. Endpoint unreachable on the *first* call → exit 4 with exactly `Runtime not reachable. Start it: vdctl up` (matches Success Criteria wording — don't paraphrase it differently in code vs. docs).
Tests required: need an injectable RPC layer to test this without a real `vd-srv` running — define a small trait (mirror how `vd_pipeline::exec::Binder` makes the Executor testable with a stub) so poll-loop terminal-state detection, dry-run-never-polls, and the exact unreachable-endpoint message are all unit-testable. Do not skip this task's tests because "needs a live server" — that's exactly why the trait indirection exists.

**I7 — Config subcommand**
`vd-audio config list/get/set/path` — keys `asr` (default `gigaam`), `progress` (default `text`), `transport` (default `auto`). Mirror `vd-pipeline`/`vd-meeting`'s existing `config` command implementation and tests, don't design a new shape.
Tests required: same coverage pattern as `vd-pipeline`'s/`vd-meeting`'s existing config tests (get/set roundtrip, default when unset, `$VD_AUDIO_CONFIG` override).

**I8 — Generalize `vdctl link`**
`src/cli/manage/vdctl/src/link.rs`: `resolve_source(workspace, prefer, bin_name: &str)` and rename `link_vdctl` → `link_binary(source, dest_name: &str)`, both parameterized instead of hardcoding `"vdctl"`. `link_cmd()` in `cli/mod.rs` iterates exactly `["vdctl", "vd-audio"]` — not `vd-pipeline`/`vd-meeting` (ADR Decision G, revised down from the original four-binary draft). Preserve today's error message shape (`"{bin} binary not found at {path}\nBuild first: cargo build -p {bin}"`) per binary, not just for `vdctl`.
Tests required: existing `link.rs` tests (`path_membership_detects_existing_entry`, etc.) still pass with the parameterized signatures; add a test that `link_cmd`'s two-binary list is exactly `["vdctl", "vd-audio"]` (regression guard against silently re-adding `vd-pipeline`/`vd-meeting` later).

**I9 — Review (after I1–I8, once, over the whole diff)**
Full read-through against this ADR's Decisions A–H and Success Criteria — not just "does it compile." Specifically check: (a) I5's shared-vs-duplicated classify/menu logic decision was actually followed through and both call sites still pass their tests; (b) I6's unreachable-endpoint message matches the ADR's exact wording; (c) I8's linked-binary list is exactly two, not reverted to include `vd-pipeline`/`vd-meeting`; (d) no task's tests were deleted or swapped out to make a failure go away instead of the underlying code being fixed — this has happened before in this project (see `[[haiku-delegation-risk]]`) and is the single most important thing to check for. Report findings; do not silently fix-and-move-on without flagging what was wrong.
