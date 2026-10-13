# vd-audio — Unified Local Entrypoint

CLI: [cli.md](cli.md).
Stack overview: [../README.md](../README.md) · [vd-pipeline](../vd-pipeline/) · [vd-meeting](../vd-meeting/) · [vd-srv](../../manage/vd-srv/).
Shared crates: [`vd-artifact`](../../../crates/vd-artifact/), [`vd-classify`](../../../crates/vd-classify/), [`vd-pipeline`](../vd-pipeline/) (`interactive` menu primitive only — not the Executor).
ADR: [0018](../../../../docs/adr/0018-vd-audio-unified-runtime-entrypoint.md).

**Status: implemented** (ADR 0018). Workspace member: `src/cli/process/vd-audio`.

## Core rule

```text
vd-audio is the unified local entrypoint.

It decides single-audio vs. meeting from the given inputs (asking when
genuinely ambiguous), builds the matching Runtime request, and submits
it to vd-srv.

It never runs a Job itself.
```

`vd-pipeline` and `vd-meeting` already build Jobs and hand them to an in-process `Executor` — locally, synchronously, invisible to `vd-srv`. `vd-audio` does not add a third way to build a Job; it is a client of the Runtime API `vd-srv` already exposes (`plan.audio` / `plan.meeting`, `execute: true`), the same API `vd-mcp`'s `process_audio` / `process_meeting` tools already call. One Runtime, three doors in (terminal, MCP, Desktop) — `vd-audio` is the terminal door.

## Why this exists

`vd-pipeline run` and `vd-meeting run` (ADR 0017) each got a real interactive CLI — filename classification, accept/edit/drop menu, context auto-detect — but a human still has to know up front which of the two to run, and neither is on `PATH`. Meanwhile both bypass `vd-srv` entirely: no `vdctl status` entry, no `job.events`, no artifact indexing, no cross-client visibility. `vd-audio` fixes both: one command, and it is the first local CLI in this workspace that actually goes through the Runtime.

## Architecture

```text
   inputs (paths, or none → scan cwd)
              │
              ▼
      classify (vd-classify) + count
              │
     ┌────────┼─────────────────┐
     ▼        ▼                 ▼
  1 file   N files, no flag   --meeting / --batch
     │        │                 │
     │   ask: meeting or        │
     │   batch?  (menu)         │
     │        │                 │
     ▼        ▼                 ▼
        plan.audio / plan.meeting  (execute: true)
                    │
                    ▼
                 vd-srv                  ← Runtime, real Job Store
                    │
                    ▼
             vd-pipeline Executor        ← same shared Executor
                    │
                    ▼
                Artifacts
```

| Layer | Role |
|-------|------|
| **`vd-audio`** | Classify inputs, decide single/meeting/batch, build the Runtime request, submit, poll, report |
| **`vd-srv`** | Runtime: Job Store, queue, worker pool — owns execution |
| **[`vd-pipeline` Executor](../vd-pipeline/)** | Runs the DAG `vd-srv` submits, same as every other Job source |
| **[`vd-meeting` planner](../vd-meeting/)** | Not called directly — `vd-srv`'s `plan.meeting` uses the same planning logic server-side |

`vd-audio` never links `vd-pipeline`/`vd-meeting` as libraries and never shells out to their binaries. It links `vd-srv` as a library (same pattern `vdctl`/`vd-mcp` already use) and speaks its JSON-RPC API.

## Input decision

There are exactly three outcomes, decided from what's given — no mode flags to memorize:

| Inputs | Outcome |
|--------|---------|
| One media file (explicit, or the only one found) | Single-audio Job (`plan.audio`) |
| No args | Scan cwd for media files, then apply the rules below |
| Multiple media files, `--meeting` given | Meeting Job (`plan.meeting`) — no prompt |
| Multiple media files, `--batch` given | N independent single-audio Jobs — no prompt |
| Multiple media files, neither flag | **Ask** — meeting or per-file batch — via the same terminal menu (`vd_pipeline::interactive::run`) `vd-meeting --interactive` already uses |

Classification (`vd-classify`) proposes roles/names once the meeting path is chosen — it never silently picks meeting-vs-batch on its own. Mix-token / participant-name heuristics have false positives; this decision is cheap to get wrong for the user and expensive to get wrong silently.

## Runtime dependency

`vd-audio` requires `vd-srv` running. It never starts or stops it — that is `vdctl`'s job per the Golden Rule (`vdctl/README.md`: *"Everything that modifies the platform goes through vdctl."*). If the Runtime endpoint is unreachable, `vd-audio` exits 4 with the underlying error and does not start a daemon. Start the Runtime with `vdctl ensure` or `vdctl up`.

In exchange for that dependency, every `vd-audio` run gets what a local `vd-pipeline`/`vd-meeting` run does not: a `vdctl status` entry, the ADR 0017 content-addressed cache (`$VD_HOME/cache/{key}/`, same resume semantics), `job.events` history, and visibility from any other Runtime client (Desktop, MCP) watching the same Job.

## `PATH`

`vd-audio` is linked onto `PATH` the same way `vdctl` is (`vdctl link` / `vdctl dev init`, generalized to a two-binary list: `vdctl` + `vd-audio`). `vd-pipeline` / `vd-meeting` stay off `PATH` by design — they remain reachable via `cargo run -p vd-pipeline --` / `cargo run -p vd-meeting --` for direct/local/debug use, but `vd-audio` is the only supported entrypoint for everyday use.

## Guarantees

`vd-audio` never:

- runs an `Executor` in-process, or links `vd-meeting` as a library
- links `vd-pipeline` for anything except `vd_pipeline::interactive::run` (the terminal menu)
- starts, stops, or otherwise manages the `vd-srv` process
- decides meeting-vs-batch for an ambiguous multi-file input without asking
- invents a fourth Job-building code path — it only ever calls `plan.audio` / `plan.meeting`, the same RPCs `vd-mcp` already calls

Full CLI surface, exit codes, request mapping: [cli.md](cli.md).
