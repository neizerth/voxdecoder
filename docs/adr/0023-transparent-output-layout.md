# ADR 0023 — Transparent Output Layout: Everything Visible in `out/`

**Status:** Implemented. Default stage files go to `{input_parent}/out` via `vd_artifact::paths::out_dir_for_input`. `{stem}.raw.md` is on by default; `vd-audio --ignore-raw` turns that copy off. `-o` / `--output-dir`, then `vd-audio` config `output_dir`, then `out/` is the precedence. `out-2` is only when a non-directory file named `out` blocks the folder. `$VD_HOME/cache/{key}` remains the resume cache, not the user-visible stage folder. Cloud postprocess still uses `.voxdecoder/work/` as scratch and writes finals into `out/`. The "no code yet" note below is superseded.
**Type:** ADR
**Date:** 2026-08-08

**Related:**

- [ADR 0022 — Prompt-File-Driven Cloud Postprocess](0022-prompt-file-cloud-postprocess.md) (introduced `out/` — Decision 2/11 — scoped narrowly to "final `.md` only"; this ADR widens that scope)
- `vd_artifact::paths::out_dir_for_input()` / `work_dir_for_input()` (`src/crates/vd-artifact/src/paths.rs`) — the two functions this ADR's mechanism sits on top of
- `vd-audio jobs prune` (Runtime job-queue pruning — status/age filter, unrelated to file-level intermediates; see Decision 3's note on scope)

---

## Motivation

ADR 0022 introduced `out/` for exactly one file: the final transcript after cloud postprocess's chain runs. Follow-on ask, three parts:

1. **Pre-AI-clean result also belongs in `out/`.** Right now `out/` only gets a file when the ADR 0020 Tier 2 pass (or ADR 0022's chain) actually ran. Users want the deterministic pipeline's own final output (before Tier 2 AI-clean touches it) visible in `out/` too — so they can compare / fall back to the non-AI version without digging into `.voxdecoder/work/`. Opt out via a `vd-audio` flag, **off by default** (i.e. the pre-AI file lands in `out/` unless the user explicitly suppresses it).
2. **All intermediates move into `out/`, not `.voxdecoder/work/`.** Preprocessed audio, raw ASR output, each `fix-*` stage's `.fixed.*` — currently hidden inside the project's internal work directory — should be regular, visible files the user can see and manage directly. Consequence: the existing dry-run-walk-and-age-filter prune mechanism (`vd-audio jobs prune` is the *Runtime job-queue* pruner, a different thing — see Decision 3) built for cleaning up that hidden internal space stops being the right tool once intermediates are just ordinary files in a folder the user already sees and can delete themselves.
3. **Output directory must be overridable**, three ways, precedence highest to lowest: (a) explicit `vd-audio` CLI flag, (b) a configured default, (c) `out/` (or whatever ADR 0022's disambiguation logic picks if `out` is otherwise occupied). Where the configured default lives is an open implementation-layer question — SRP argues for reusing whichever config surface already owns "CLI behavior defaults" rather than inventing a third config file.

## Decisions

1. **Pre-AI-clean file in `out/`, on by default, opt-out flag.** The deterministic pipeline's own final artifact (end of `fix-layout`, before Tier 2/cloud touch anything) is copied into `out/` alongside the AI-touched final. **Naming: `{stem}.raw.md`** (pre-AI, deterministic) **and `{stem}.ai.md`** (post Tier 2 / cloud postprocess). Neither is the bare `{stem}.md` — both are explicitly labeled so it's never ambiguous which one a file is, even out of context. New `vd-audio` flag **`--ignore-raw`** suppresses writing the `.raw.md` copy; default is to include it.

2. **All intermediates land in `out/`, replacing `.voxdecoder/work/` for this purpose.** Every stage's output (`preprocess`, `transcribe`, each `fix-*`) writes into the same `out/` directory the final result uses, instead of the hidden `.voxdecoder/work/`. `.voxdecoder/` stays for what it already otherwise holds (project assets — Named Contexts, dictionaries, glossaries per ADR 0021/0020) — only the *job-run intermediates* piece of its job moves out.

3. **File-level prune work is fully dropped.** No dry-run-walk-and-age-filter mechanism for `.voxdecoder/work/` — once intermediates are ordinary visible files in `out/`, the user manages them directly (`rm -rf out/` or similar), no dedicated tooling needed. `vd-audio jobs prune` (Runtime job-queue pruner — job records/status history via `job.prune`) is unrelated and unaffected; it stays.

4. **Output directory override — reuses the existing `-o`/`--output-dir` flag**, confirmed to already be the right flag for this (already threaded through to `job.output.dir` in all three `vd-audio` call sites — `main.rs:173,239,285`). No new flag needed for the override itself. Precedence: explicit `-o`/`--output-dir` → configured default (Decision 5) → `out/` fallback (`vd_artifact::paths::out_dir_for_input()`, ADR 0022 Decision 2/11).

5. **Configured default lives in `vd-audio`'s existing CLI-defaults config** (`~/.config/vd-audio/config.json`, `vdctl config set`/`get`/`list`), **not** ADR 0022's `voxdecoder.config.json`. SRP: that file is scoped to cloud-provider registration/credentials (a different concern — external service config) from "what directory should this CLI default to," which is exactly the shape `vd-audio`'s own config already handles for other flags.

6. **Re-running the same input overwrites in place, no folder-name disambiguation.** Since `out/` now holds every run's own intermediates + finals (not just one final `.md`), a repeat run reuses the *same* `out/` and overwrites its files — governed by the pipeline's existing `--overwrite`/`--reuse` semantics, same as every other stage today. This means ADR 0022's `out-2`/`out-3` disambiguation (Decision 2/11 there) is now needed **only** for the narrow original case — a stray non-directory file literally named `out` blocking the folder — not for "already has content from a previous run," which is now the expected, normal state.

## Non-decisions (open, deferred to implementation)

- Superseded. The decisions above are in `vd_artifact::paths` and the pipeline output inference. This bullet described the ADR before that code landed.
