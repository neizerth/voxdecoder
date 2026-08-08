# vd-audio CLI

Unified local entrypoint: inputs → single-audio or meeting Runtime request → `vd-srv`.

**Status: proposed** (ADR 0018 — design only, not implemented).

Product notes: [README.md](README.md). Process overview: [../README.md](../README.md). Runtime API: [../../manage/vd-srv/](../../manage/vd-srv/).

---

## Architecture

```text
inputs (paths, or none → scan cwd)
              ↓
   classify (vd-classify) + count
              ↓
  1 file │ N files (ask, or --meeting / --batch)
              ↓
   plan.audio / plan.meeting   (execute: true, via vd-srv RPC)
              ↓
            vd-srv                 ← Runtime, Job Store
              ↓
       vd-pipeline Executor        ← shared
              ↓
          Artifacts
```

There is **no** local execution path. `vd-audio` only classifies, decides, and submits — same as `vd-mcp`'s `process_audio` / `process_meeting` tools, just from a terminal instead of MCP.

---

## Overview

| Command | Description |
|---------|-------------|
| `vd-audio run` | Classify inputs, decide single/meeting/batch, submit to `vd-srv` (or dry-run) |
| `vd-audio config` | CLI defaults (transport, ASR, progress) |

Shorthand: `vd-audio <path...>` ≡ `vd-audio run <path...>`.

---

## CLI → Runtime request

```bash
vd-audio recording.wav
vd-audio recording.wav --asr gigaam -m v3_e2e_ctc
vd-audio ./meeting-tracks/                     # multiple files → asks: meeting or batch?
vd-audio ./meeting-tracks/ --meeting           # skip the prompt
vd-audio a.wav b.wav c.wav --batch             # skip the prompt, 3 independent Jobs
vd-audio                                        # no args → scan cwd
vd-audio recording.wav --dry-run --json
vd-audio recording.wav --docs ./docs
```

| Argument | Short | Default | Description |
|----------|-------|---------|-------------|
| *(positional)* | — | scan cwd | One or more media paths |
| `--meeting` | — | — | Force meeting interpretation; skip the ambiguity prompt |
| `--batch` | — | — | Force independent per-file interpretation; skip the ambiguity prompt |
| `--asr` | — | `gigaam` | Transcribe engine → request `engine` |
| `--model` | `-m` | — | → request `model` |
| `--device` | — | — | → request `device` |
| `--docs` | — | — | Context materials → request `docs` (single-audio) / `role: context` input (meeting). If unset, `<working_dir>/materials/` is considered (never the working dir itself — job outputs like `meeting.json`/`*.clean.md` live there and must never be swept in as glossary material) when it has ≤10 text/Office/PDF files. Larger folders prompt **Use as context? (default No)**. Missing/absent `materials/` → no docs. |
| `--context` | — | — | Named Context bundle from `vdctl context add` (ADR 0021), repeatable. Layers on top of `--docs`; more than one source merges `terms.yml` into a staging dir (last-wins). Skips the cwd-scan / large-folder prompt entirely when set. |
| `--output-dir` | `-d` | — | → request `output_dir` |
| `--working-dir` | — | cwd | → request `working_dir` |
| `--dry-run` | — | — | `plan.audio`/`plan.meeting` with `execute: false` — print the planned Job, submit nothing |
| `--json` | — | — | With `--dry-run`: Job document on stdout |
| `--progress` | — | `text` | Poll-and-render progress on stderr: `text` \| `json` |
| `--quiet` | `-q` | — | Disable progress polling output |
| `--transport` / `--socket` / `--tcp` | — | `auto` / platform default | Runtime endpoint override — same resolution `vdctl`/`vd-mcp` use (`VD_TRANSPORT` / `VD_SOCKET` / `VD_TCP`) |

`--meeting` and `--batch` are mutually exclusive (exit 2).

### Single vs. meeting vs. batch

| Inputs | Result |
|--------|--------|
| One media file | Single-audio (`plan.audio`) — no prompt |
| No args, cwd has exactly one media file | Single-audio — no prompt |
| No args or multiple paths, several media files, no flag | **Prompt**: meeting (merge as participants) or batch (independent, one Job each) |
| `--meeting` set | Meeting (`plan.meeting`) — no prompt, regardless of count |
| `--batch` set | Batch — no prompt, regardless of count |

The prompt uses the same terminal menu (`vd_pipeline::interactive::run`) as `vd-meeting --interactive`; non-TTY / piped stdin with no flag set is treated as an aborted run (exit 2: "ambiguous inputs — pass `--meeting` or `--batch`"), never a silent guess.

---

## Meeting path: classification + confirm

When the meeting path is taken (explicit `--meeting`, or chosen at the prompt), inputs go through:

1. `vd_classify::classify_inputs` + Accept/Edit/Drop per file (`role` / `name` / `gender`).
2. Optional “other participants beyond recorded tracks?” prompt.
3. **Duration alignment** (when lengths differ): show durations → Choices: (1) same start (2) different times (3) **Determine automatically** (**default**). Auto = mix-match head @0 vs @late-join. Sets `meeting.alignment.mode`. Skipped when durations match.
4. Overwrite / leftovers prompt when prior artifacts exist.
5. Submit `plan.meeting` with confirmed `inputs` (+ alignment / extra participants when set).

Non-interactive / EOF on the duration prompt errors out when lengths differ (do not silently keep planner default `longest`/`pad-start`).

---

## Runtime submission

```text
1. resolve_endpoint(transport, socket, tcp)     — vd_srv::api, same as vdctl/vd-mcp
2. build AudioRequest | MeetingPlanRequest       — from resolved flags/inputs above
3. call("plan.audio" | "plan.meeting", { ...request, execute: !dry_run })
4. if dry_run: print returned `job`, exit 0
5. else: poll job.status(id) until terminal state, rendering --progress
6. on success: artifact.list(id) → print output paths
7. on failure: print job.events(id) tail (or the terminal status's error)
```

`vd-audio` never starts `vd-srv`. Endpoint unreachable at step 1 → exit with:

```text
Runtime not reachable. Start it: vdctl up
```

---

## `--dry-run`

Text: summarized request (single file, or the confirmed meeting input list) + which RPC would be called.
`--dry-run --json`: the `job` field `plan.audio`/`plan.meeting` returns un-executed — same Job document schema `vd-pipeline`/`vd-meeting`'s own `--dry-run --json` already produce.

---

## Progress

Polls `job.status` at a fixed interval (no push/streaming for a first cut — matches `vdctl wait`'s existing polling model). Rendered fields mirror `vd-progress`'s existing contract (`step`, `id`, `name`, `path`), sourced from the Job Store's step reports instead of a local `vd-progress::Progress` instance.

---

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success or dry-run |
| 1 | Runtime-reported Job failure |
| 2 | Bad flags (`--meeting` + `--batch`), ambiguous non-interactive input, RPC/validation error |
| 3 | No media files found / missing input path |
| 4 | Runtime unreachable |

---

## Config

```bash
vd-audio config list
vd-audio config get asr
vd-audio config set asr gigaam
vd-audio config set progress json
vd-audio config path
```

| Key | Default | Description |
|-----|---------|-------------|
| `asr` | `gigaam` | Default transcribe engine |
| `progress` | `text` | Progress mode |
| `transport` | `auto` | Runtime transport override |

`$VD_AUDIO_CONFIG` or platform config dir. Priority: CLI > config > default. Runtime-side defaults (e.g. diarization policy) are `vd-srv`'s, not duplicated here.

---

## Public contract note

**Inputs → `AudioRequest` / `MeetingPlanRequest` → `vd-srv`** is the contract. `vd-audio` builds no Job document itself — `plan.audio` / `plan.meeting` do, server-side, the same code path `vd-mcp` already exercises. Job/Executor schema itself is [`vd-pipeline`](../vd-pipeline/cli.md)'s contract, unchanged by this CLI's existence.
