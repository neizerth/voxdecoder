# vd-audio

## Purpose

`vd-audio` is the unified local entrypoint. Status: implemented. It classifies inputs, chooses single-audio, meeting, or batch, builds the matching Runtime request, and submits it to `vd-srv`. It does not run a Job itself.

It links `vd-pipeline` only for `vd_pipeline::interactive::run`. It does not link `vd-meeting`. It does not run an Executor. It does not shell out.

When the Runtime is unreachable, the process exits `4`, prints the underlying error, and does not start a daemon. The user is told to run `vdctl ensure` or `vdctl up`. No exact error string is required.

Config is `$XDG_CONFIG_HOME/vd-audio/config.json` or `~/.config/vd-audio/config.json`. `output_dir` is applied when `-o` is omitted. `asr`, `progress`, and `transport` are stored and not applied.

Sources: `src/cli/process/vd-audio/cli.md`, `docs/adr/0018-vd-audio-unified-runtime-entrypoint.md`.

ADR 0017 is the Runtime cache and resume semantics a `vd-audio` Job receives by going through `vd-srv`. This spec does not re-specify ADR 0017.

## Requirements

### Requirement: Terminal door to the Runtime

`vd-audio` MUST be the default local entrypoint that classifies inputs, chooses single-audio, meeting, or batch, builds `AudioRequest` or `MeetingPlanRequest`, and submits only `plan.audio` or `plan.meeting` (the same RPCs as `vd-mcp`), without building the Job itself or replacing local `vd-pipeline` and `vd-meeting`.
#### Scenario: One command

- **WHEN** the user runs `vd-audio` with paths and no mode flag beyond what the decision table requires
- **THEN** the CLI classifies, decides, and submits to `vd-srv` instead of asking the user to pick `vd-pipeline` or `vd-meeting` first

#### Scenario: Server plans the Job

- **WHEN** a request is submitted
- **THEN** `plan.audio` or `plan.meeting` builds the Job server-side and `vd-audio` does not

### Requirement: No in-process execution

`vd-audio` MUST link `vd-pipeline` only for `vd_pipeline::interactive::run`, call `vd-srv` as a library the way `vdctl` and `vd-mcp` do, and neither link `vd-meeting`, run an Executor, nor shell out.
#### Scenario: Menu link only

- **WHEN** the CLI needs the meeting-or-batch menu or the meeting confirm menu
- **THEN** it may use `vd_pipeline::interactive::run` and still does not run the Executor

#### Scenario: No binary shell-out

- **WHEN** a Job is started
- **THEN** `vd-audio` does not spawn `vd-pipeline` or `vd-meeting`

### Requirement: Commands

The CLI MUST provide process-input invocation (`vd-audio` and `vd-audio <path…>` with no `run` subcommand), `cancel [id]`, `jobs`, `jobs prune`, and `config`.

#### Scenario: Positional shorthand

- **WHEN** the user runs `vd-audio` plus paths
- **THEN** there is no `run` subcommand; those paths are the inputs

#### Scenario: Jobs and cancel

- **WHEN** the user runs `vd-audio jobs` or `vd-audio cancel`
- **THEN** the CLI lists Runtime jobs or cancels one

### Requirement: Positional inputs

Each positional MUST become a canonical absolute `audio.path` for a file, the non-recursive media files inside a directory, or `audio.url` for an `http(s)` URL on single-audio or batch only (server-side resolve); no arguments scan cwd; a URL on the meeting path exits 2 with a clear error.
#### Scenario: One local file

- **WHEN** the argument is a local media file
- **THEN** the request uses its canonical absolute path as `audio.path`

#### Scenario: Directory

- **WHEN** the argument is a directory
- **THEN** media files directly inside it are inputs and subdirectories are not walked

#### Scenario: URL single or batch

- **WHEN** the argument is an `http` or `https` URL and the outcome is single-audio or batch
- **THEN** the request uses `audio.url` and `vd-audio` does not resolve the media locally

#### Scenario: URL cannot be a meeting

- **WHEN** meeting mode is selected and an input is a URL
- **THEN** the exit code is `2` and the error states why

#### Scenario: No arguments

- **WHEN** the user runs `vd-audio` with no paths
- **THEN** cwd is scanned for media files

### Requirement: Single meeting or batch decision

The choice MUST be `plan.audio` with no prompt for one file, URL, or a one-file cwd scan; otherwise prompt via `vd_pipeline::interactive::run` with "Обработать как одну встречу (объединить как участников) или как отдельные записи по одной?"; `--meeting`/`-M` forces `plan.meeting`; `--batch`/`-b` forces one `plan.audio` per input; non-TTY or piped stdin with no flag exits 2 with "ambiguous inputs — pass `--meeting` or `--batch`", and nothing guesses.
#### Scenario: Single file

- **WHEN** there is exactly one media file or URL
- **THEN** the CLI submits `plan.audio` and does not prompt

#### Scenario: Ambiguous files

- **WHEN** there are several media files and neither `--meeting` nor `--batch` is set
- **THEN** the CLI asks meeting versus batch with that prompt before doing anything else

#### Scenario: Forced meeting

- **WHEN** the user passes `--meeting` / `-M`
- **THEN** inputs are one meeting and the ambiguity prompt is skipped

#### Scenario: Forced batch

- **WHEN** the user passes `--batch` / `-b`
- **THEN** each file or URL is an independent `plan.audio` and the ambiguity prompt is skipped

#### Scenario: Non-interactive ambiguity

- **WHEN** stdin is not a TTY or is piped, several files exist, and no flag forces a choice
- **THEN** the exit code is `2` and the message tells the user to pass `--meeting` or `--batch`

### Requirement: Batch is sequential

Batch mode MUST submit N independent `plan.audio` Jobs one after another and print each file's progress and result, without requiring parallel submission.
#### Scenario: Several URLs or files

- **WHEN** `--batch` is set on multiple inputs
- **THEN** each input is its own `plan.audio` Job, submitted one after another

### Requirement: Engine, model, and device

`--asr`/`-a`, `--model`/`-m`, and `--device`/`-D` MUST set request `engine` (default `gigaam`), `model`, and `device` (`cpu`, `metal`, `cuda`, or `auto`).

#### Scenario: Engine default

- **WHEN** `--asr` is omitted
- **THEN** the request engine is `gigaam`

#### Scenario: Model and device passed through

- **WHEN** the user passes `--model` and `--device`
- **THEN** the request carries that `model` and a `device` of `cpu`, `metal`, `cuda`, or `auto`

### Requirement: Output and working directory

`--output-dir`/`-o` and `--working-dir`/`-w` MUST set `output_dir` (flag, then config `output_dir`, then omit so Runtime uses `out/` next to the input) and `working_dir` (default canonical cwd).

#### Scenario: Output dir precedence

- **WHEN** `-o` is omitted and config `output_dir` is set
- **THEN** that config path is `output_dir`; when config is also unset the request omits it and Runtime uses `out/` next to the input

### Requirement: Reprocess, AI, and raw flags

`--overwrite`/`-O`, `--reuse`/`-r`, `--no-ai`, and `--ignore-raw` MUST wipe and skip the leftovers prompt, keep intermediates and skip that prompt, set `options.ai_clean_enabled` false, and set `options.raw_copy_enabled` false, respectively.

#### Scenario: Overwrite and reuse

- **WHEN** the user passes `--overwrite` or `--reuse`
- **THEN** leftovers are not prompted; overwrite wipes and reprocesses, reuse keeps intermediates

#### Scenario: No AI and no raw

- **WHEN** the user passes `--no-ai` or `--ignore-raw`
- **THEN** `ai_clean_enabled` or `raw_copy_enabled` is false on the request

### Requirement: Dry-run, JSON, progress, and transport flags

`--dry-run`/`-n`, `--json`/`-j`, `--progress`, `--quiet`/`-q`, `--transport`, `--socket`, and `--tcp` MUST mean `execute: false`, JSON stdout, progress `text` or `json` (default `text`), no polling, transport `auto`|`tcp`|`socket` (default `auto`, env `VD_TRANSPORT`), socket from `VD_SOCKET` or the platform default, and TCP `127.0.0.1:7701` or `VD_TCP`.

#### Scenario: Transport defaults

- **WHEN** transport flags are omitted
- **THEN** transport is `auto`, TCP is `127.0.0.1:7701` unless `VD_TCP` is set, and the socket is the platform default unless `VD_SOCKET` is set

### Requirement: Mutually exclusive flags

`--meeting` together with `--batch`, and `--overwrite` together with `--reuse`, MUST exit `2`.

#### Scenario: Meeting and batch

- **WHEN** both `--meeting` and `--batch` are set
- **THEN** the exit code is `2`

#### Scenario: Overwrite and reuse

- **WHEN** both `--overwrite` and `--reuse` are set
- **THEN** the exit code is `2`

### Requirement: Materials autodiscovery

Docs MUST be `--docs`/`-d` (single-audio `docs` or meeting `role: context`) or, when that and `--context` are unset, only `<working_dir>/materials/` (never the working dir): auto-use up to 10 text, Office, or PDF files, prompt "Use as context? (default No)" when larger, and attach nothing if `materials/` is missing.

#### Scenario: Materials autodiscovery

- **WHEN** `--docs` and `--context` are unset and `<working_dir>/materials/` has ten or fewer text, Office, or PDF files
- **THEN** those files are used as docs and files in the working dir itself are not

#### Scenario: Large materials folder

- **WHEN** `materials/` has more than ten such files and the CLI is interactive
- **THEN** the user is asked "Use as context?" with default No

#### Scenario: Explicit docs flag

- **WHEN** the user passes `--docs`
- **THEN** single-audio sends those materials as `docs` and a meeting adds an input with `role: context`

### Requirement: Named context bundles

`--context`/`-c` MUST name a repeatable bundle from `vdctl context add`, layer on `--docs`, merge `terms.yml` last-wins into a staging dir, and skip the materials scan and picker; if unset, contexts in `<working_dir>/.voxdecoder/contexts/` ask "Use a context?" (Skip / Use default / Choose), and Skip or Use default still autodiscover `materials/`.

#### Scenario: Named context merge

- **WHEN** the user passes `--context` more than once
- **THEN** the bundles merge `terms.yml` with last-wins and the materials scan and context picker are skipped

#### Scenario: Context picker

- **WHEN** named contexts exist under `<working_dir>/.voxdecoder/contexts/` and `--context` is not set
- **THEN** the CLI asks "Use a context?" with Skip, Use default, or Choose, and Skip or Use default still autodiscover `materials/`

### Requirement: Quiet docs

With `--quiet` and no `--docs`, the CLI MUST NOT prompt for docs or take an implied docs choice.

#### Scenario: Quiet docs

- **WHEN** `--quiet` is set and `--docs` is omitted
- **THEN** the CLI does not prompt and does not attach `materials/` docs unless `--docs` was passed

### Requirement: Meeting classification menu

The meeting path MUST classify with `vd_classify::classify_inputs`, Accept/Edit/Drop each file's `role`, `name`, and `gender`, offer the other-participants prompt, and not let filename heuristics choose meeting versus batch.

#### Scenario: Classify then confirm

- **WHEN** the user chooses meeting or passes `--meeting` with local files
- **THEN** each file is classified and the user can accept, edit, or drop `role`, `name`, and `gender` before submit

### Requirement: Duration alignment prompt

When durations differ, the meeting path MUST show those durations and offer same start, different times, and Determine automatically (default), set `meeting.alignment.mode` from mix-match of head-at-0 versus late-join, skip the prompt when durations match, and error on non-interactive or EOF instead of keeping `longest` / `pad-start`.

#### Scenario: Duration prompt

- **WHEN** media durations differ and the session is interactive
- **THEN** the three choices are shown, automatic is the default, and the choice sets `meeting.alignment.mode`

#### Scenario: Duration EOF

- **WHEN** lengths differ and the duration prompt hits EOF or a non-interactive stdin
- **THEN** the CLI errors and does not silently keep `longest` / `pad-start`

#### Scenario: Matching durations

- **WHEN** the media durations already match
- **THEN** the duration prompt is skipped

### Requirement: Meeting submit contents

After confirmation, the meeting path MUST apply the leftovers rules and submit `plan.meeting` with the confirmed inputs, plus alignment and extra participants when those were set.

#### Scenario: Confirmed meeting submit

- **WHEN** classification, the duration choice, and leftovers are settled
- **THEN** `plan.meeting` is submitted with those confirmed inputs and any alignment or extra participants that were set

### Requirement: Prior-run leftovers

Leftovers MUST be scanned beside the media, in `out/`, `.voxdecoder/work/`, and `working_dir` (for example `*.prepared.*`, `*.fixed.txt`), prompt overwrite versus continue (default continue) when interactive, wipe for `--overwrite`, keep for `--reuse`, exit 2 listing the count for `--quiet` with neither flag, and use one decision for a whole batch.
#### Scenario: Interactive default

- **WHEN** leftovers exist and the session is interactive without `--overwrite` or `--reuse`
- **THEN** the user is asked, and continue is the default

#### Scenario: Quiet leftovers

- **WHEN** leftovers exist, `--quiet` is set, and neither `--overwrite` nor `--reuse` is set
- **THEN** the exit code is `2` and the message includes the count

#### Scenario: One batch decision

- **WHEN** batch mode finds leftovers
- **THEN** a single overwrite-or-reuse decision covers every file in the batch

### Requirement: Runtime submit and poll

Submit MUST use the same `VD_TRANSPORT` / `VD_SOCKET` / `VD_TCP` endpoint story as `vdctl` and `vd-mcp`, call `plan.audio` or `plan.meeting` with `execute` true unless dry-run, never manage `vd-srv`, poll `job.status` every 1s, print `artifact.list` paths on success, and on failure show the progress error plus the last 20 `job.events`; endpoint or connection failure exits 4 with the underlying error, no daemon, and `vdctl ensure` or `vdctl up`.
#### Scenario: Execute

- **WHEN** the user does not pass `--dry-run` and the endpoint accepts the call
- **THEN** `execute` is true and the CLI polls `job.status` every 1 second

#### Scenario: Success paths

- **WHEN** the Job reaches success
- **THEN** `artifact.list` runs and output paths are printed

#### Scenario: Job failure tail

- **WHEN** the Runtime reports Job failure
- **THEN** the CLI shows the progress error and the last 20 `job.events`

#### Scenario: Unreachable

- **WHEN** endpoint resolution or the RPC connection fails
- **THEN** the exit code is `4`, the underlying error is shown, no daemon is started, and the hint includes `vdctl ensure` or `vdctl up`

### Requirement: Dry-run and JSON stdout

`--dry-run` MUST call `plan.*` with `execute: false`, print the Job summary or submit response, exit 0, and not poll; `--json` prints the un-executed Job in the `vd-pipeline` / `vd-meeting` dry-run schema, success `--json` prints `artifact.list`, and `jobs`, `cancel`, and `jobs prune` with `--json` print the raw RPC response.
#### Scenario: Dry-run does not poll

- **WHEN** the user passes `--dry-run`
- **THEN** the plan RPC uses `execute: false`, the Job is printed, the exit code is `0`, and `job.status` is not polled

#### Scenario: JSON Job document

- **WHEN** the user passes `--dry-run --json`
- **THEN** stdout is that Job document

### Requirement: Progress rendering

Text progress MUST poll `job.status` every 1s with no push stream and show `current/total`, the Job Store phase label, percent from `processed/total` when present (not a remapped `progress`), segment or byte counters, and a sliding-window ETA; `--progress json` emits `vd-progress` events, and `--quiet`/`-q` disables polling output.
#### Scenario: Text line

- **WHEN** progress mode is `text` and a Job is running
- **THEN** stderr shows those fields and percent comes from `processed/total` when that pair is present

#### Scenario: Quiet polling

- **WHEN** the user passes `-q` or `--quiet`
- **THEN** progress polling output is disabled

### Requirement: Job management

`jobs` MUST table ID, STATUS, NAME, CREATED, and PROGRESS via `job.list`; `cancel` with no id targets the latest running or queued Job and confirms `[y/N]`, while `-y` skips confirm; `jobs prune` previews completed, failed, and cancelled jobs with `execute: false` unless `-y`, and `--older-than` (examples `7d`, `24h`) plus `--status` (example `completed,failed`) select jobs finished at least that long ago.
#### Scenario: Latest job cancel

- **WHEN** the user runs `vd-audio cancel` with no id
- **THEN** the latest running or queued Job is selected and the default confirm is No

#### Scenario: Prune preview

- **WHEN** the user runs `vd-audio jobs prune` without `-y`
- **THEN** completed, failed, and cancelled jobs are previewed and not deleted

#### Scenario: Confirmed prune

- **WHEN** the user passes `--older-than` and `-y`
- **THEN** listed jobs finished at least that long ago are deleted

### Requirement: Exit codes

The process MUST exit 0 for success or dry-run, 1 for a Runtime Job failure or other runtime error, 2 for bad flags, ambiguous non-interactive input, a validation or RPC error, or `--quiet` leftovers, 3 when no media is found or a path is missing, and 4 when the Runtime endpoint or RPC connection is unreachable.
#### Scenario: No media

- **WHEN** the scan or the given paths contain no media
- **THEN** the exit code is `3`

#### Scenario: Validation versus connection

- **WHEN** the Runtime returns a validation or RPC error and the connection itself succeeded
- **THEN** the exit code is `2`

#### Scenario: Connection lost

- **WHEN** the endpoint cannot be resolved or the connection is refused
- **THEN** the exit code is `4`

### Requirement: CLI config file

`vd-audio config` `list`/`get`/`set`/`path` MUST use `$XDG_CONFIG_HOME/vd-audio/config.json` or `~/.config/vd-audio/config.json`, store `asr`, `progress`, and `transport` without applying them at run time, apply `output_dir` when `-o` is omitted (else the Runtime default), and leave Runtime defaults such as diarization and fix-ai backend to `vd-srv` / `vdctl config`.
#### Scenario: Stored but unused

- **WHEN** the user sets config `asr`, `progress`, or `transport`
- **THEN** the value is stored and does not change the run; `--asr` still defaults to `gigaam` when the flag is omitted

#### Scenario: Output dir is used

- **WHEN** config `output_dir` is set and `-o` is omitted
- **THEN** that directory is sent as `output_dir`

### Requirement: Runtime visibility

A successful `vd-audio` submit MUST be a Runtime Job visible to `vdctl status`, `job.events`, `artifact.list`, and other clients, including the ADR 0017 cache at `$VD_HOME/cache/{key}/` with the same resume semantics, without this spec defining that cache.
#### Scenario: Other clients can see the Job

- **WHEN** a `vd-audio` submit succeeds
- **THEN** `vdctl status`, `job.events`, and `artifact.list` can see that Job

### Requirement: PATH link

`vdctl link` and `vdctl dev init` MUST put `vdctl` and `vd-audio` on `PATH`, leave `vd-pipeline` and `vd-meeting` off `PATH` (`cargo run -p …`), add no uninstall here, and require any future removal to cover both linked binaries.
#### Scenario: Two binaries linked

- **WHEN** the user runs `vdctl link` or `vdctl dev init`
- **THEN** `vdctl` and `vd-audio` are placed on `PATH` and `vd-pipeline` and `vd-meeting` are not

#### Scenario: Everyday entrypoint

- **WHEN** a user wants the supported everyday command
- **THEN** that command is `vd-audio`, not `vd-pipeline` or `vd-meeting`
