# vd-audio CLI

Unified local entrypoint: classify inputs → single-audio or meeting Runtime request → `vd-srv`.

**Status: implemented** (ADR 0018 — crate `src/cli/process/vd-audio`).

Product notes: [README.md](README.md). Process overview: [../README.md](../README.md). Runtime API: [../../manage/vd-srv/](../../manage/vd-srv/).

---

## Architecture

```text
inputs (paths, URLs, or none → scan cwd)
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

There is **no** local execution path. `vd-audio` only classifies, decides, and submits — same RPCs as `vd-mcp`'s `process_audio` / `process_meeting`, from a terminal instead of MCP.

Links `vd-pipeline` only for `vd_pipeline::interactive::run` (meeting/batch menu). Does not run an in-process Executor.

---

## Overview

| Command | Description |
|---------|-------------|
| `vd-audio` / `vd-audio <path…>` | Classify inputs, decide single/meeting/batch, submit to `vd-srv` (or dry-run) |
| `vd-audio cancel [id]` | Cancel a Runtime job (`job.cancel`); omit `id` → latest running/queued |
| `vd-audio jobs` | List Runtime jobs as a table (`job.list`) |
| `vd-audio jobs prune` | Delete stale/completed jobs (`job.prune`) |
| `vd-audio config` | CLI defaults (persisted keys; see [Config](#config)) |

Shorthand: `vd-audio <path…>` — no explicit `run` subcommand.

---

## Process inputs

```bash
vd-audio recording.wav
vd-audio recording.wav -a gigaam -m v3_e2e_ctc
vd-audio https://youtu.be/…                     # URL → plan.audio (server-side resolve)
vd-audio ./meeting-tracks/                      # multiple files → asks: meeting or batch?
vd-audio ./meeting-tracks/ -M                   # force meeting, skip prompt
vd-audio a.wav b.wav c.wav -b                   # force batch, skip prompt
vd-audio                                        # no args → scan cwd
vd-audio recording.wav -n --json                # dry-run Job document
vd-audio recording.wav -d ./docs                # context materials
vd-audio recording.wav -O                       # overwrite prior intermediates (skip prompt)
```

### Positional inputs

| Input | Behavior |
|-------|----------|
| Local file | Canonicalized absolute path → `audio.path` |
| Directory | All media files inside (non-recursive) |
| `http(s)://…` URL | Passed through → `audio.url` (single-audio / batch only) |
| *(none)* | Scan cwd for media files |

**Meeting mode** requires local files (classification needs filenames). URL in meeting path → exit 2 with a clear error.

### Flags

| Argument | Short | Default | Description |
|----------|-------|---------|-------------|
| *(positional)* | — | scan cwd | One or more media paths or URLs |
| `--meeting` | `-M` | — | Force meeting; skip ambiguity prompt |
| `--batch` | `-b` | — | Force independent per-file jobs; skip prompt |
| `--asr` | `-a` | `gigaam` | Transcribe engine → request `engine` |
| `--model` | `-m` | — | → request `model` |
| `--device` | `-D` | — | → request `device` (`cpu`, `metal`, `cuda`, `auto`) |
| `--docs` | `-d` | — | Context materials → request `docs` (single-audio) / meeting input `role: context`. If unset, only `<working_dir>/materials/` is considered (never the working dir itself — job outputs like `meeting.json` / `*.clean.md` live there). ≤10 text/Office/PDF files → auto-use; larger folders prompt **Use as context? (default No)**. Missing `materials/` → no docs. |
| `--context` | `-c` | — | Named Context bundle from `vdctl context add` (ADR 0021), repeatable. Layers on top of `--docs`; multiple names merge `terms.yml` into a staging dir (last-wins). Skips cwd `materials/` scan and the interactive Context picker when set. |
| `--output-dir` | `-o` | — | → request `output_dir`. Precedence: flag → `vd-audio config set output_dir` → omit (Runtime uses `out/` next to input) |
| `--working-dir` | `-w` | cwd (canonicalized) | → request `working_dir` |
| `--overwrite` | `-O` | — | Reprocess from scratch; skip leftovers prompt |
| `--reuse` | `-r` | — | Reuse existing intermediates; skip leftovers prompt |
| `--no-ai` | — | off | Skip generative style-polish pass (ADR 0020 Tier 2) → `no_ai` / `options.ai_clean_enabled: false` |
| `--ignore-raw` | — | off | Skip writing `out/{stem}.raw.md` (ADR 0023) → `no_raw` / `options.raw_copy_enabled: false` |
| `--dry-run` | `-n` | — | `plan.audio` / `plan.meeting` with `execute: false` — print planned Job, submit nothing |
| `--json` | `-j` | — | JSON on stdout (dry-run Job, artifacts, `jobs`, `cancel`, `jobs prune`) |
| `--progress` | — | `text` | Poll-and-render progress on stderr: `text` \| `json` |
| `--quiet` | `-q` | — | Disable progress polling; non-interactive leftovers/docs need explicit `--overwrite` / `--reuse` / `--docs` |
| `--transport` | — | `auto` | Runtime transport (`auto`, `tcp`, `socket`) — env `VD_TRANSPORT` |
| `--socket` | — | platform default | UDS socket path — env `VD_SOCKET` |
| `--tcp` | — | `127.0.0.1:7701` | TCP endpoint — env `VD_TCP` |

Mutually exclusive (exit 2): `--meeting` + `--batch`, `--overwrite` + `--reuse`.

### Single vs. meeting vs. batch

| Inputs | Result |
|--------|--------|
| One media file / URL | Single-audio (`plan.audio`) — no prompt |
| No args, cwd has exactly one media file | Single-audio — no prompt |
| No args or multiple paths, several media files, no flag | **Prompt**: meeting or batch |
| `--meeting` | Meeting (`plan.meeting`) — no prompt |
| `--batch` | Batch — one `plan.audio` per file/URL — no prompt |

Prompt uses `vd_pipeline::interactive::run` (same primitive as `vd-meeting --interactive`). Non-TTY / piped stdin with no flag → exit 2 ("ambiguous inputs — pass `--meeting` or `--batch`"), never a silent guess.

---

## Context and docs

When `--context` is **not** set and named Contexts exist under `<working_dir>/.voxdecoder/contexts/`, an interactive **Use a context?** step runs (Skip / Use default / Choose…). Skip and Use default both mean no named Context — `materials/` autodiscovery still runs.

When `--context` **is** set (or chosen interactively), `resolve_context_docs` merges bundle(s) with optional `--docs`.

---

## Meeting path: classification + confirm

When meeting path is taken (`--meeting`, or chosen at prompt):

1. `vd_classify::classify_inputs` + Accept/Edit/Drop per file (`role` / `name` / `gender`).
2. Optional “other participants beyond recorded tracks?” prompt.
3. **Duration alignment** (when lengths differ): show durations → Choices: (1) same start (2) different times (3) **Determine automatically** (**default**). Auto = mix-match head @0 vs @late-join. Sets `meeting.alignment.mode`. Skipped when durations match.
4. Overwrite / leftovers prompt when prior artifacts exist (unless `--overwrite` / `--reuse` / `--quiet` rules above).
5. Submit `plan.meeting` with confirmed `inputs` (+ alignment / extra participants when set).

Non-interactive / EOF on the duration prompt errors out when lengths differ (do not silently keep planner default `longest`/`pad-start`).

---

## Prior-run leftovers

Scans next to media, `out/`, `.voxdecoder/work/`, and `working_dir` for prior-run artifacts (`*.prepared.*`, `*.fixed.txt`, etc.). When found:

- Interactive: overwrite vs continue prompt (default continue).
- `--overwrite` / `-O`: wipe and reprocess.
- `--reuse` / `-r`: keep intermediates.
- `--quiet` without either flag: exit 2 listing count — must pass `--overwrite` or `--reuse`.

Batch mode: one leftovers decision for the whole batch.

---

## Runtime submission

```text
1. resolve_runtime_endpoint(transport, socket, tcp)   — vd_srv::api, same as vd-mcp
2. build AudioRequest | MeetingPlanRequest             — from flags/inputs above
3. call("plan.audio" | "plan.meeting", { ...request, execute: !dry_run })
4. if dry_run: print returned job (or full response with --json), exit 0
5. else: poll job.status(id) until terminal, rendering --progress
6. on success: artifact.list(id) → print output paths
7. on failure: progress error + job.events tail (last 20)
```

`vd-audio` never starts `vd-srv`. Endpoint / RPC failure → exit 4 with the underlying error (e.g. connection refused). Start Runtime: `vdctl ensure` or `vdctl up`.

Poll interval: **1 s** fixed (`POLL_DELAY_MS`).

---

## `--dry-run` and `--json`

| Mode | stdout |
|------|--------|
| `--dry-run` | Planned Job summary (text) or submit response |
| `--dry-run --json` | Job document `plan.*` returns un-executed — same schema as `vd-pipeline` / `vd-meeting --dry-run --json` |
| success + `--json` | `artifact.list` JSON |
| `jobs` / `cancel` / `jobs prune` + `--json` | Raw RPC response |

---

## Progress

Polls `job.status` every 1 s (no push/streaming — matches `vdctl wait` polling model).

Text mode renders rich lines on stderr, e.g.:

```text
1/3 transcribing Room · 12% (segment 40/310) ~12m left
```

Fields: file index (`current/total` media branches), phase label (participant names from Job Store), percent from `processed/total` when present (not pipeline-remapped `progress`), segment/byte counters, sliding-window ETA.

`--progress json` emits `vd-progress` events. `--quiet` / `-q` disables polling output.

---

## Job management

```bash
vd-audio jobs                              # table: ID, STATUS, NAME, CREATED, PROGRESS
vd-audio jobs --json
vd-audio cancel                            # latest running/queued, confirm [y/N]
vd-audio cancel job-abc -y                 # skip confirm
vd-audio jobs prune                        # preview completed/failed/cancelled
vd-audio jobs prune --older-than 7d -y     # delete jobs finished ≥7d ago
vd-audio jobs prune --status completed,failed --older-than 24h
```

`jobs prune` always previews (`execute: false`) before delete unless `-y` confirms the listed jobs.

---

## Exit codes

| Code | Meaning |
|------|---------|
| 0 | Success or dry-run |
| 1 | Runtime-reported Job failure / other runtime error |
| 2 | Bad flags, ambiguous non-interactive input, validation/RPC error, leftovers in `--quiet` |
| 3 | No media files found / missing input path |
| 4 | Runtime unreachable (endpoint resolution or RPC connection) |

---

## Config

```bash
vd-audio config list
vd-audio config get asr
vd-audio config set asr gigaam
vd-audio config set output_dir ~/transcripts
vd-audio config set progress json
vd-audio config path
```

| Key | Default | Applied at run time |
|-----|---------|---------------------|
| `asr` | — | Stored only *(not yet read as CLI default)* |
| `progress` | — | Stored only *(not yet read; use `--progress`)* |
| `transport` | — | Stored only *(not yet read; use `--transport` / env)* |
| `output_dir` | — | **Yes** — used when `--output-dir` / `-o` omitted |

Config file: `$XDG_CONFIG_HOME/vd-audio/config.json` or `~/.config/vd-audio/config.json`. Priority for paths: CLI flag > `output_dir` config > Runtime default. Runtime-side defaults (diarization, fix-ai backend, …) live in `vd-srv` / `vdctl config`, not duplicated here.

---

## Public contract note

**Inputs → `AudioRequest` / `MeetingPlanRequest` → `vd-srv`** is the contract. `vd-audio` builds no Job document itself — `plan.audio` / `plan.meeting` do, server-side, the same code path `vd-mcp` exercises. Job/Executor schema: [`vd-pipeline`](../vd-pipeline/cli.md).
