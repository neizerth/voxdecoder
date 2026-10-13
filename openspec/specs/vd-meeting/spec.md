# vd-meeting

## Purpose

`vd-meeting` is the Meeting Planner. Status: implemented. It validates a Meeting Model, normalizes inputs, plans a Job DAG (`transcribe`, `fix-*`, `diarize`, `meeting-merge`), and submits that Job to the shared Executor. It does not execute steps and there is no meeting-specific runtime.

A room with participant tracks defaults to purposes `transcript` and `timeline` (the room is transcribed and diarized). A room alone with diarization `auto` or `true` defaults to `transcript` and `timeline`. A room alone with diarization off defaults to `transcript` only.

`fix-overlap` runs after `meeting-merge` when there are at least two text branches, including when diarization is off.

`alignment.reference` is current: `auto`, `mix`, `timeline`, `none`. `alignment.mode` is current (`longest` / `pad-start`). A child hint is `age.max` 12. `language` is later and is not a current field.

Sources: `src/cli/process/vd-meeting/cli.md`, `docs/adr/0016-participant-grounded-meeting-assembly.md`, `docs/adr/0019-unrecorded-participant-hints.md`.

ADR 0017 is not re-specified. These files do not state its workspace or cache behavior.

## Requirements

### Requirement: Planner submits a Job

`vd-meeting` (MeetingPlanner; nickname Job Builder) MUST validate the Meeting Model, normalize inputs, plan a Job, and submit it to the shared Executor (`vd-pipeline`, `vd-srv`, future MCP), without executing steps, embedding ASR, diarize, or fix engines, or adding a meeting runtime.
#### Scenario: Plan then submit

- **WHEN** the user runs a meeting without dry-run
- **THEN** the planner emits a Job DAG and the shared Executor runs it

#### Scenario: No second runtime

- **WHEN** a meeting is processed
- **THEN** meeting knowledge stays in the planner and execution stays on the one shared Executor

### Requirement: Layer boundaries

CLI and MCP MUST see the document and flags but not Executor internals; MeetingPlanner sees the model, roles, and Job shape but not GigaAM or pyannote; the Executor sees the DAG but not what a meeting is; capabilities see their domain but not MeetingRequest.
#### Scenario: Planner does not own engines

- **WHEN** the planner builds a Job
- **THEN** engine internals stay inside the scheduled capabilities

### Requirement: Commands and shorthand

The CLI MUST provide `run` (plan, then submit or dry-run), `plan` as `run --dry-run`, and `config`, and insert `run` when meeting arguments have no subcommand.
#### Scenario: Plan alias

- **WHEN** the user invokes `vd-meeting plan`
- **THEN** it behaves as `run --dry-run`

#### Scenario: Shorthand inserts run

- **WHEN** meeting arguments are given without a subcommand
- **THEN** the CLI inserts `run`

### Requirement: MeetingRequest flags

MeetingRequest flags MUST be repeatable `--input` (`role`, `path`, optional `participant`, `purposes` of `transcript` and/or `timeline` separated by `|`), `--meeting`/`-f` or a positional document, `--context` adding `role: context`, `--output-dir`/`-d` for merge output, and `--working-dir` as the relative path base.
#### Scenario: Repeatable input

- **WHEN** the user passes `--input` more than once
- **THEN** each value is a separate role-bearing source

#### Scenario: Positional document

- **WHEN** the user runs `vd-meeting run meeting.yaml`
- **THEN** that file is the meeting document

#### Scenario: Context sugar

- **WHEN** the user passes `--context ./docs`
- **THEN** a `role: context` input is added for that path

### Requirement: BuildOptions stay out of the model

`--asr`/`-m` (Job `transcribe` options), `--overwrite` (transcribe, fix, and merge), `--max-parallel` (Job `max_parallel`), `--continue-on-error`, and `--progress`/`-q` MUST be BuildOptions and not fields under `meeting:`.
#### Scenario: ASR is not a meeting field

- **WHEN** the user passes `--asr` / `-m`
- **THEN** the value becomes transcribe BuildOptions and is not stored as a Meeting Model field

#### Scenario: Parallelism is executor config

- **WHEN** the user passes `--max-parallel`
- **THEN** the Job `max_parallel` is set from BuildOptions

### Requirement: No mode flags

The Job graph MUST follow from the inputs and the Meeting Model, with no mode flag.
#### Scenario: Inputs decide the graph

- **WHEN** two meetings differ only by which roles and purposes are present
- **THEN** the planner changes the DAG from those inputs and does not require a mode flag

### Requirement: Meeting document

A document MUST require `version: 1` and `inputs`, allow optional `working_dir`, `meeting`, and `output`, and on each input require `role` (`room`, alias `merged`, `participant`, or `context`) and `path`, with optional `participant` (known id or name) and `purposes` (`transcript` and/or `timeline`; empty means defaults) and optional `output.dir`.
#### Scenario: Version and inputs required

- **WHEN** `version` is not `1` or `inputs` is missing
- **THEN** the document is invalid

#### Scenario: Room alias

- **WHEN** an input role is `merged`
- **THEN** it is accepted as `room`

#### Scenario: Optional meeting block

- **WHEN** `meeting` is omitted
- **THEN** the document is still structurally valid and model defaults apply

### Requirement: Default purposes

Omitted purposes MUST default to `transcript` for a participant, `transcript` and `timeline` for a room that has participant tracks or for a room alone when diarization is `auto` or `true`, `transcript` only for a room alone when diarization is `false`, and none for `context`, while explicit purposes replace defaults and a room limited to `timeline` gets no ASR.
#### Scenario: Participant track

- **WHEN** a participant input omits `purposes`
- **THEN** its purpose is `transcript`

#### Scenario: Room plus tracks

- **WHEN** a room input omits `purposes` and at least one participant track exists
- **THEN** the room purposes are `transcript` and `timeline`

#### Scenario: Room alone with diarization

- **WHEN** the only audio input is a room and diarization is `auto` or `true`
- **THEN** the room purposes are `transcript` and `timeline`

#### Scenario: Room alone without diarization

- **WHEN** the only audio input is a room and diarization is `false`
- **THEN** the room purpose is `transcript` only

#### Scenario: Context has no audio purpose

- **WHEN** a context input omits `purposes`
- **THEN** it is project material and has no transcript or timeline purpose

#### Scenario: Explicit timeline only

- **WHEN** a room input sets `purposes: [timeline]`
- **THEN** that mix does not get ASR

### Requirement: Participants model

`participants.known` MUST allow optional generated `id`, `name`, typed `constraints` (`gender` and `age` only; `language` is not a current field; not a free-form map), and `optional` (absent from the recording allowed); `expected` bounds speakers outside `known`; global `constraints` carry `min`, `max`, and `genders`; and `meeting-merge`, not `vd-diarize`, maps `S*` to labels.
#### Scenario: Generated id

- **WHEN** a known person has a name and no `id`
- **THEN** the planner generates an id

#### Scenario: Expected unknowns

- **WHEN** `expected.min` and `expected.max` are set
- **THEN** they bound speakers who are not listed in `known`

#### Scenario: Gender mix

- **WHEN** `constraints.genders` sets male or female min and max
- **THEN** those global gender bounds are part of the Meeting Model

#### Scenario: Soft presence

- **WHEN** a known person has `optional: true`
- **THEN** that person may be absent from the recording

#### Scenario: Count only

- **WHEN** the model sets only `constraints.min` and `constraints.max`
- **THEN** that count-only roster is valid

#### Scenario: Language is later

- **WHEN** a known participant is stored
- **THEN** `constraints` may carry `gender` and `age`, and `language` is not a current field

### Requirement: Diarization policy

`meeting.diarization.enabled` MUST be `auto` (default: add `diarize` when some input has purpose `timeline`), `true` (prefer or require `diarize` when a timeline source exists), or `false` (never attach `diarize`), always as its own branch, omitted for tracks-only or `false`, while a room-only meeting still feeds merge.
#### Scenario: Auto

- **WHEN** diarization is `auto` and an input has purpose `timeline`
- **THEN** the Job includes a `diarize` branch

#### Scenario: True with a timeline source

- **WHEN** diarization is `true` and a timeline source exists
- **THEN** the planner prefers or requires `diarize`

#### Scenario: False

- **WHEN** diarization is `false`
- **THEN** the Job does not attach `diarize`

#### Scenario: Tracks only

- **WHEN** only participant tracks exist, or diarization is `false`
- **THEN** the diarize branch is omitted

#### Scenario: Room alone still feeds merge

- **WHEN** the only audio input is a room
- **THEN** its transcript and, when policy adds it, its diarize output still feed `meeting-merge`

### Requirement: Alignment mode

`meeting.alignment.mode` MUST default to `longest`, treat `longest` and `start` as leading `pad-start` and `end` as trailing `pad-end` so shorter tracks match the longest duration (late joiners, shared end), inject that pad before `normalize` with provider `ffmpeg` and before ASR/diarize, copy `mode` onto `meeting-merge`, and leave acoustic force-align as future work.
#### Scenario: Longest and start

- **WHEN** mode is `longest` or `start`
- **THEN** shorter tracks receive leading silence so each file matches the longest duration

#### Scenario: End

- **WHEN** mode is `end`
- **THEN** shorter tracks receive trailing silence

#### Scenario: Pad before ASR

- **WHEN** a meeting Job is planned with a pad mode
- **THEN** `pad-start` or `pad-end` is in preprocess before ASR and diarize, ahead of `normalize`

### Requirement: Alignment reference

`meeting.alignment.reference` MUST accept `auto` (timeline if diarize ran, else mix if a room exists, else none), `mix` (room audio into `meeting-merge` without requiring diarize), `timeline` (require the diarize timeline), and `none` (tracks only), including prepared room audio as a timing reference when tracks exist, diarization is `false`, and reference is `mix` or `auto`.
#### Scenario: Mix without diarization

- **WHEN** participant tracks exist, diarization is `false`, and reference is `mix` or `auto`
- **THEN** merge receives prepared room audio as a timing reference and does not require a diarize branch

#### Scenario: None ignores the mix

- **WHEN** reference is `none`
- **THEN** the mix is ignored and merge uses tracks only

### Requirement: No trim-silence

Meeting preprocess MUST omit `trim-silence`, because the current TimeMap is uniform-only and silenceremove would stretch speech and break subtract and speaker clocks; piecewise silence maps stay future work.
#### Scenario: Meeting Job preprocess

- **WHEN** the planner builds preprocess for a meeting Job
- **THEN** the chain includes the alignment pad and does not include `trim-silence`

### Requirement: Transcript branches

Each `transcript` source MUST be a sibling branch `transcribe` → `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout` (translate, summarize, and llm-review come later), with context as `prepare-context`, independent branches parallelizable, and `meeting-merge` taking those transcripts, any timeline, and alignment plus participant options.
#### Scenario: Participant branch

- **WHEN** a participant track has purpose `transcript`
- **THEN** the Job contains that six-step chain and not a diarize step inside it

#### Scenario: Context branch

- **WHEN** an input has `role: context`
- **THEN** the Job includes `prepare-context` for that material

#### Scenario: Merge joins branches

- **WHEN** transcript artifacts and any timeline are ready
- **THEN** `meeting-merge` consumes them with the Meeting Model options

### Requirement: Subtract and overlap assembly

Assembly MUST keep participant turns as the words for those speakers, form mix residual by removing spans that overlap a participant turn in time and lexical similarity, contribute only uncovered mix speech, skip audio echo cancel, expose `overlaps[]` from segment intersections even if the backend emits none, and on near-duplicate participant turns prefer the timeline-active speaker and drop or trim the bleed, collapsing same-window bleed to one speaker.
#### Scenario: Residual is uncovered speech

- **WHEN** room ASR overlaps a participant turn with high lexical similarity
- **THEN** that span is removed from the mix residual and the participant turn is kept

#### Scenario: Prefer the active speaker

- **WHEN** two participant turns are near-duplicates and the timeline marks one speaker active
- **THEN** the active speaker's turn is kept and the bleed copy is dropped or trimmed

### Requirement: Residual labels and failed tracks

Mix residual labels MUST be participant names (diarize correlation or a fallback), never the branch id `room`, and when one participant ASR is near-empty while another has real content, prefer that failed track over diarize correlation.
#### Scenario: Never label room

- **WHEN** mix residual is assigned a speaker
- **THEN** the label is a participant name and not `room`

#### Scenario: Failed track preferred

- **WHEN** one participant track is near-empty and another has real ASR content
- **THEN** residual attribution prefers the failed track rather than letting a sparse timeline steal mix speech onto the strong track

### Requirement: TimeMap is not applied twice

`meeting-merge` MUST NOT re-apply TimeMap to transcript sidecars the Job Executor has already remapped. A second remap stretches clocks by `(original/processed)²` and breaks subtract.

#### Scenario: Sidecar already remapped

- **WHEN** the Executor has already remapped a transcript sidecar
- **THEN** meeting-merge does not apply TimeMap to that sidecar again

### Requirement: Fix-overlap gate and markdown resync

A Job with at least two text branches MUST include `fix-overlap` even if diarize is off, run it after merge or subtract-plus-merge, write `meeting.json` and `meeting.md` before dedupe, regenerate `meeting.md` from surviving turns after `fix-overlap`, and print a `**Name**` header only when the speaker changes, with later same-speaker turns as blank-line paragraphs.
#### Scenario: Two text branches

- **WHEN** the Job has two or more text branches
- **THEN** `fix-overlap` is present even if diarize is absent

#### Scenario: Order

- **WHEN** overlap cleanup runs
- **THEN** it runs after merge (or subtract plus merge) and not before speaker, time, and text are together

#### Scenario: Markdown matches deduped JSON

- **WHEN** `fix-overlap` rewrites `meeting.json`
- **THEN** `meeting.md` is regenerated from the surviving turns

#### Scenario: Speaker-change headers

- **WHEN** markdown is rendered
- **THEN** a `**Name**` header appears only on a speaker change

### Requirement: Cleanup class boundaries

Cleanup ownership MUST put speech noise, glued onsets, and fillers on `vd-fix-disfluency` (and `vd-text`), listed mishears on `vd-fix-asr` via `--dictionary`, `.voxdecoder/asr-dictionary.yml`, or context with no builtin table, names on `vd-fix-terms` via `--terms` or meeting docs with no shipped word list, and duplicates on `vd-fix-overlap` plus subtract, leaving echo cancel, mid-string fuzzy deletion, LLM cleanup, and invented brands out of scope.
#### Scenario: No builtin ASR table

- **WHEN** ASR correction needs a mishear mapping
- **THEN** it comes from a dictionary, `asr-dictionary.yml`, or context materials and not from a table built into the binary

#### Scenario: No shipped term list

- **WHEN** terminology correction runs
- **THEN** terms come from `--terms` or meeting docs and not from a word list shipped in the binary

### Requirement: Planner steps

The planner MUST collect inputs, normalize the model (ids, defaults, constraint consistency), resolve purposes, choose transcripts and whether a SpeakerTimeline is required, skip room ASR when `transcript` is absent, build transcript branches, add diarize only when policy allows and a timeline source exists, build `meeting-merge`, then submit or return the Job.
#### Scenario: Dry-run returns the Job

- **WHEN** the caller asks for a plan without execution
- **THEN** the planner returns the Job and does not require a submit

#### Scenario: No wasted room ASR

- **WHEN** a room source's resolved purposes do not include `transcript`
- **THEN** the planner does not add room ASR for that source

### Requirement: Dry-run output

`--dry-run` MUST print the Job and exit 0, and with `--json` print that Job in the Executor schema.
#### Scenario: JSON Job

- **WHEN** the user passes `--dry-run --json`
- **THEN** stdout is the Job document and nothing is submitted for execution

### Requirement: Progress phases

Planner progress MUST use `collecting`, `normalizing`, `planning`, and `submitting`, then `vd-pipeline` Executor progress after submit.
#### Scenario: Before submit

- **WHEN** the planner is still building the Job
- **THEN** progress reports those planner phases

#### Scenario: After submit

- **WHEN** the Executor has the Job
- **THEN** further progress is Executor progress

### Requirement: Exit codes

The process MUST exit 0 for success or dry-run, 1 for Executor or I/O failure, 2 for a bad document, unknown role, or invalid constraints, and 3 for missing or unreadable inputs.
#### Scenario: Invalid document

- **WHEN** the document is bad, the role is unknown, or constraints are invalid
- **THEN** the exit code is `2`

#### Scenario: Unreadable input

- **WHEN** an input is missing or unreadable
- **THEN** the exit code is `3`

#### Scenario: Executor failure

- **WHEN** the Executor or I/O fails after planning
- **THEN** the exit code is `1`

### Requirement: Meeting config

`config` `list`/`get`/`set`/`path` MUST store `diarization.enabled` (default `auto`), `alignment.mode` (default `longest`), `asr` and `max_parallel` (pipeline defaults on BuildOptions), and `progress` (default `text`) at `$VD_MEETING_CONFIG` or the platform config dir, with priority CLI, then document, then config, then default.
#### Scenario: Alignment default

- **WHEN** no CLI flag, document, or config sets alignment mode
- **THEN** `alignment.mode` is `longest`

#### Scenario: Document beats config

- **WHEN** the meeting document and config set different `diarization.enabled` values and the CLI does not override them
- **THEN** the document value wins

#### Scenario: CLI beats document

- **WHEN** a CLI BuildOption or model flag conflicts with the document
- **THEN** the CLI value wins

### Requirement: Meeting artifact

The canonical result MUST be `ArtifactType::Meeting`: `meeting.json` (roster, turns, timeline, alignment) and preferred human `meeting.md` (`[Speaker]` blocks), with JSON participants as display names from `known[].name` when set, not duplicated id+name pairs, exports not a second source of truth, and today's `vd-pipeline` binder still the stub until acoustic force-align exists.
#### Scenario: Display names

- **WHEN** `participants.known[].name` is set for a text track
- **THEN** the JSON roster uses that display name and does not duplicate id and name as a pair

#### Scenario: Stub binder

- **WHEN** merge writes the final `meeting.json` today
- **THEN** it uses the stub binder and does not acoustic-force-align

### Requirement: Planner guarantees

`vd-meeting` MUST NOT run steps, put Job knobs (`overwrite`, `max_parallel`, and the other BuildOptions) inside the Meeting Model or MeetingRequest, invent participant names without model data or a successful merge match, or hard-code modes.

#### Scenario: No invented names

- **WHEN** the model has no name and merge did not match a speaker
- **THEN** the planner does not invent a participant name

### Requirement: Unrecorded participant hints

After accept/edit/drop, the wizard MUST ask if others spoke (default No) and, if yes, how many (`4` min=max, `5-7` range, `8+` min only), store full head-count in `expected` (hint plus recorded tracks), and take optional `Name[:tag]` (`m`/`f`/`c`, combinable, order-independent; Enter skips) as optional `known` with no track, `c` as `age.max` 12 (a convention, not a clinical cutoff or `is_child`), no `constraints` if untagged, and copy that diarization is unchanged.
#### Scenario: Default no extras

- **WHEN** the user accepts the default No
- **THEN** no unrecorded-participant hint is added

#### Scenario: Exact and open counts

- **WHEN** the user answers `4` or `8+`
- **THEN** `4` becomes min=max=4 and `8+` becomes min=8 with no max, then both are combined with the recorded-track count into `expected`

#### Scenario: Tagged names

- **WHEN** the user enters `Ivan:m, Maria:fc, Alex`
- **THEN** Ivan is optional known with gender male, Maria is optional known with gender female and `age.max` 12, and Alex is optional known with no `constraints` key

#### Scenario: Copy denies a diarization effect

- **WHEN** the name prompt is shown
- **THEN** the copy states that diarization itself is unchanged

### Requirement: Hints do not drive diarization

Participant hints MUST stay metadata on `meeting-merge` (gender and age both serialized there) and not be read by stub, pyannote, or NeMo clustering, not be passed into the `diarize` step, not be described as a diarization-quality feature, and not imply pitch or F0 checks; wiring `expected` to `num_speakers` / `min_speakers` / `max_speakers` stays future work.
#### Scenario: Diarize step ignores expected

- **WHEN** a Job is planned with `participants.expected` and known age or gender constraints
- **THEN** those values are on the merge step and are not passed into `diarize`

#### Scenario: Age survives merge options

- **WHEN** a known participant has `constraints.age` and `constraints.gender`
- **THEN** both are serialized onto the `meeting-merge` step options

#### Scenario: No pitch check

- **WHEN** clusters are produced
- **THEN** the pipeline does not estimate F0 or verify gender or child labels from pitch
