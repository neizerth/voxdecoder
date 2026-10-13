# vd-preprocess Specification

## Purpose

`vd-preprocess` is the universal media filter-chain executor. Media plus an ordered filter chain plus one or more providers becomes prepared media. The same binary and library serve the standalone CLI and `use: preprocess` on the shared Executor. It prepares audio or video for downstream capabilities. It does not transcribe, diarize, fix text, or invent product modes. Provider means a DSP or media backend, not one fixed flag set.

Status (cli.md): implemented. Status (README): implemented. Workspace member: `src/cli/process/vd-preprocess`. CI and dry-Job default provider is `stub` (copy-through). `ffmpeg` is wired for real DSP when available. Heavy backends (`deepfilternet`, `rnnoise`, `demucs`, and further heavy backends) are typed but not wired yet. Planned, not shipped: `vd-preprocess filters`, `vd-preprocess validate`, the `-i FILE` shorthand that inserts `run`, and first-class config keys.

Sources: `src/cli/process/vd-preprocess/cli.md`, `src/cli/process/vd-preprocess/README.md`.

The ffmpeg binary is `$VD_FFMPEG` when that variable is set, otherwise `ffmpeg` on `PATH`. There is no `FFMPEG` environment variable.

## Requirements

### Requirement: Filter-chain executor
`vd-preprocess` MUST turn media plus a filter chain plus provider or providers into prepared media, as a standalone CLI and as `use: preprocess`.

#### Scenario: Both surfaces
- **WHEN** the user runs the CLI or the Executor schedules `use: preprocess`
- **THEN** the same binary and library apply the chain
- **AND** the registered output is prepared media

#### Scenario: MCP submits a step
- **WHEN** MCP or `vd-srv` requests preprocessing
- **THEN** it submits a Job step
- **AND** it does not send an ffmpeg SDK and does not shell out itself

### Requirement: Run command
`vd-preprocess run` SHALL apply a filter chain to one media input.

#### Scenario: Run
- **WHEN** the user invokes `vd-preprocess run` with an input and a non-empty chain
- **THEN** the filter chain is applied to that media input

### Requirement: Planned filters command
The planned `vd-preprocess filters` command SHALL list the catalog as groups, operations, and providers.

#### Scenario: Catalog listing
- **WHEN** the planned `filters` command is invoked
- **THEN** it lists groups, operations, and providers

### Requirement: Config command
`vd-preprocess config` SHALL expose defaults for provider, progress, binary paths, and related settings.

#### Scenario: Config command present
- **WHEN** the user needs those defaults
- **THEN** they use `vd-preprocess config`

### Requirement: Planned validate command
The planned `vd-preprocess validate` command SHALL check a filter chain without invoking providers.

#### Scenario: Validate without DSP
- **WHEN** the planned `validate` command is invoked
- **THEN** the chain is checked and providers are not invoked

### Requirement: Planned run shorthand
The planned shorthand SHALL treat `-i FILE` without a subcommand as `run`.

#### Scenario: Insert run
- **WHEN** the planned shorthand is used as `vd-preprocess -i FILE`
- **THEN** it is treated as `vd-preprocess run -i FILE`

### Requirement: Input flag
`--input` / `-i` MUST be a required media path.

#### Scenario: Missing input
- **WHEN** `run` is invoked without `-i` / `--input`
- **THEN** the failure is usage for missing input

#### Scenario: Input set
- **WHEN** the user passes `-i meeting.wav` or `--input meeting.wav`
- **THEN** that path is the media input

### Requirement: Chain flag
`--chain` / `-c` SHALL load a YAML or JSON file that contains `filters` and may contain `provider`.

#### Scenario: Chain file
- **WHEN** the user passes `--chain ./prepare.yaml` or `-c ./prepare.yaml`
- **THEN** filters are loaded from that file
- **AND** an optional file-level `provider` applies as documented

### Requirement: Filter flag
`--filter` / `-f` SHALL be a repeatable short filter in the form `name` or `name:key=val,…`.

#### Scenario: Repeated short filters
- **WHEN** the user passes `--filter trim-silence`, `--filter normalize`, and `--filter 'speed:factor=1.15'`
- **THEN** each short filter is appended to the chain

### Requirement: Provider flag
`--provider` SHALL be the default provider for short `--filter` entries and for `type:` entries, defaulting to config or `ffmpeg`.

#### Scenario: Default provider
- **WHEN** `--provider` is omitted
- **THEN** the default is the config provider or `ffmpeg`

#### Scenario: Explicit provider
- **WHEN** the user passes `--provider ffmpeg`
- **THEN** short filters and `type:` filters use `ffmpeg` unless a filter sets its own provider

### Requirement: Output flag
`--output` / `-o` SHALL set the prepared-media path, following the next-to-input stem rule when the flag is omitted.

#### Scenario: Explicit output
- **WHEN** the user passes `-o track.prepared.wav`
- **THEN** prepared media is written to that path

#### Scenario: Stem rule
- **WHEN** `-o` is omitted
- **THEN** the output path follows the next-to-input stem rule

### Requirement: Output directory flag
`--output-dir` / `-d` SHALL be the directory used for the default output name.

#### Scenario: Directory for the default name
- **WHEN** the user passes `-d` or `--output-dir` and does not pass `-o`
- **THEN** the default output name is placed in that directory

### Requirement: Dry-run flag
`--dry-run` SHALL plan only, without invoking DSP.

#### Scenario: Plan only
- **WHEN** the user passes `--dry-run`
- **THEN** an execution plan is produced and DSP is not invoked

### Requirement: JSON flag
`--json` together with `--dry-run` SHALL emit the plan as JSON.

#### Scenario: Plan JSON
- **WHEN** the user runs `vd-preprocess run -i meeting.wav --chain prepare.yaml --dry-run --json`
- **THEN** the plan is JSON

### Requirement: Progress flag
`--progress` SHALL default to `text` and accept `text` or `json`.

#### Scenario: Default text
- **WHEN** `--progress` is omitted
- **THEN** progress mode is `text`

#### Scenario: JSON progress
- **WHEN** the user passes `--progress=json`
- **THEN** progress is JSON for machines

### Requirement: Quiet flag
`--quiet` / `-q` SHALL disable progress.

#### Scenario: Quiet
- **WHEN** the user passes `-q` or `--quiet`
- **THEN** progress is disabled

### Requirement: Overwrite flag
`--overwrite` SHALL replace an existing output.

#### Scenario: Replace
- **WHEN** the user passes `--overwrite` and the output path already exists
- **THEN** the existing output is replaced

### Requirement: Non-empty chain required
At least one of `--chain` or `--filter` SHALL be present so the chain after merge is non-empty.

#### Scenario: Empty invocation
- **WHEN** the user runs `vd-preprocess run -i meeting.wav` with no chain and no filter
- **THEN** the command fails

#### Scenario: Merge still empty
- **WHEN** chain and filter inputs merge to an empty filter list
- **THEN** the command fails

### Requirement: No filters error
An empty filter list MUST be an error with exit 2 and the message `error: no filters specified`, not a silent default chain inside the binary.

#### Scenario: Documented error
- **WHEN** no filters are specified
- **THEN** the process exits 2
- **AND** the error text is `error: no filters specified`
- **AND** the binary does not invent filters and does not ship a hidden always-denoise mode

### Requirement: Exit code 0
The process MUST exit 0 on success.

#### Scenario: Success
- **WHEN** the filter chain completes successfully
- **THEN** the exit code is 0

### Requirement: Exit code 2
The process MUST exit 2 for usage errors, including missing input, empty filters, and bad flags.

#### Scenario: Usage
- **WHEN** input is missing, filters are empty, or flags are invalid
- **THEN** the exit code is 2

### Requirement: Exit code 3
The process MUST exit 3 for I/O errors or a missing file.

#### Scenario: Missing file
- **WHEN** a required file is missing or another I/O error occurs
- **THEN** the exit code is 3

### Requirement: Exit code 4
The process MUST exit 4 when provider or filter execution fails.

#### Scenario: Execution failure
- **WHEN** a provider or filter fails while executing
- **THEN** the exit code is 4

### Requirement: Exit code 5
The process MUST exit 5 when the operation is unsupported for the provider.

#### Scenario: Unsupported operation
- **WHEN** the selected provider does not support the operation
- **THEN** the exit code is 5

### Requirement: Chain file shape
A chain file MUST contain a `filters` list and MAY include a default `provider`.

#### Scenario: Documented chain
- **WHEN** a chain file lists `type` entries such as `extract-audio`, `resample` with `rate`, `mono`, `trim-silence` with `min_duration`, and `normalize`
- **THEN** those entries are the ordered filters
- **AND** a file-level `provider` such as `ffmpeg` is optional

### Requirement: Explicit filter provider
A filter object MUST be able to name `provider` and `operation` plus operation-specific fields.

#### Scenario: Mixed providers
- **WHEN** a chain contains `provider: ffmpeg` with `operation: normalize`, then `provider: deepfilternet` with `operation: enhance`, then `provider: ffmpeg` with `operation: speed` and `factor: 1.1`
- **THEN** each filter runs with its own provider and operation

### Requirement: Type sugar
`type: X` MUST mean `provider` is the step or default provider and `operation` is `X`.

#### Scenario: Short type
- **WHEN** a filter is `type: trim-silence` with `min_duration: 500ms`, or `type: normalize`, or `type: speed` with `factor: 1.15`
- **THEN** the provider is the default provider and the operation is that type

### Requirement: Job step options
A `use: preprocess` step SHALL take `options.provider` and `options.filters`, with planners adding that step rather than a hidden product mode.

#### Scenario: Step filters
- **WHEN** a Job step sets `use: preprocess` with `options.provider` and `options.filters`
- **THEN** those filters are the chain
- **AND** a following step may consume the step `id` as its input

#### Scenario: Room branch keeps timeline
- **WHEN** a meeting room step uses only `normalize` and `denoise`
- **THEN** that chain is valid input for diarize
- **AND** it does not include trim or speed

#### Scenario: Participant branch may speed
- **WHEN** a participant step uses `normalize` and `speed` with `factor: 1.15` because its timeline is not shared with diarize
- **THEN** that chain is valid input for transcribe

### Requirement: Filter equals provider plus operation
A filter MUST be a provider plus an operation plus operation-specific fields.

#### Scenario: Who and what
- **WHEN** a filter is specified in long form
- **THEN** it names the provider that runs it and the operation to run

### Requirement: Chain order
Filters MUST execute strictly left to right unless a filter documents otherwise.

#### Scenario: Order kept
- **WHEN** a chain lists extract, resample, mono, then normalize
- **THEN** they run in that order

### Requirement: Job contract is the chain
The product model MUST be the filter chain, and flat flags such as speed, normalize, or denoise MAY only sugar common filters.

#### Scenario: No flat product flags
- **WHEN** a user or builder wants normalize or speed
- **THEN** that choice is a filter in the chain
- **AND** a flat flag may only sugar a common filter

### Requirement: Media group
The Media catalog group MUST list `extract-audio`, `convert`, `resample`, `mono`, and `stereo`.

#### Scenario: Media operations
- **WHEN** the catalog is grouped for a GUI or the filters listing
- **THEN** the Media group contains those five operations

### Requirement: Audio group
The Audio catalog group MUST list `normalize`, `denoise`, `highpass`, `lowpass`, and `compressor`.

#### Scenario: Audio operations
- **WHEN** the catalog is grouped
- **THEN** the Audio group contains those five operations

### Requirement: Timing group
The Timing catalog group MUST list `speed`, `trim-silence`, `trim`, and `chunk`.

#### Scenario: Timing operations
- **WHEN** the catalog is grouped
- **THEN** the Timing group contains those four operations

### Requirement: Channels group
The Channels catalog group MUST list `split-channels` and `merge-channels`.

#### Scenario: Channel operations
- **WHEN** the catalog is grouped
- **THEN** the Channels group contains those two operations

### Requirement: Groups are not executors
Filter groups SHALL exist for UX, docs, and discovery only, so new providers can add operations under the same groups without changing the Job schema.

#### Scenario: Same schema
- **WHEN** a new provider adds an operation in an existing group
- **THEN** the Job schema stays the same
- **AND** groups do not become separate executors

### Requirement: Resample params
`resample` MUST accept `rate` in Hz.

#### Scenario: Rate
- **WHEN** a resample filter sets `rate`
- **THEN** the value is a sample rate in Hz

### Requirement: Speed params
`speed` SHALL accept `factor` from `0.25` through `4.0`, with `atempo` chained when the factor is above `2.0` or below `0.5`.

#### Scenario: Factor range
- **WHEN** a speed filter sets `factor`
- **THEN** the documented range is `0.25` through `4.0`

#### Scenario: Atempo chaining
- **WHEN** `factor` is above `2.0` or below `0.5`
- **THEN** `atempo` is chained

### Requirement: Trim-silence params
`trim-silence` MUST accept `min_duration` and `threshold`.

#### Scenario: Silence params
- **WHEN** a trim-silence filter sets parameters
- **THEN** the documented parameters are `min_duration` and `threshold`

### Requirement: Trim params
`trim` MUST accept `start` and either `end` or `duration`.

#### Scenario: Trim window
- **WHEN** a trim filter sets parameters
- **THEN** the documented parameters are `start` and `end` or `duration`

### Requirement: Cutoff params
`highpass` and `lowpass` MUST accept `cutoff_hz`.

#### Scenario: Cutoff
- **WHEN** a highpass or lowpass filter sets parameters
- **THEN** the documented parameter is `cutoff_hz`

### Requirement: Denoise and enhance params
`denoise` and `enhance` MUST accept provider-specific parameters such as `model` and `strength`.

#### Scenario: Provider-specific knobs
- **WHEN** a denoise or enhance filter sets parameters
- **THEN** those parameters are owned by the provider, including `model` and `strength`

### Requirement: Provider-owned schema
The exact parameter schema SHALL be owned by the provider, and plan-time validation rejects unknown keys when that provider declares a schema.

#### Scenario: Unknown key
- **WHEN** a provider declares a parameter schema and a filter uses an unknown key
- **THEN** plan-time validation rejects that key

### Requirement: Provider ffmpeg
Provider `ffmpeg` SHALL be the default local media toolbox with target status primary.

#### Scenario: Default toolbox
- **WHEN** a chain needs the default local toolbox
- **THEN** the provider is `ffmpeg`
- **AND** its catalog status is primary

### Requirement: Provider sox
Provider `sox` MUST be an optional alternate DSP.

#### Scenario: Sox
- **WHEN** the catalog lists sox
- **THEN** its role is alternate DSP and its status is optional

### Requirement: Provider deepfilternet
Provider `deepfilternet` MUST be optional ML enhance or denoise with optional assets.

#### Scenario: DeepFilterNet
- **WHEN** the catalog lists deepfilternet
- **THEN** its role is ML enhance or denoise and its status is optional assets

### Requirement: Provider rnnoise
Provider `rnnoise` MUST be optional noise suppression.

#### Scenario: RNNoise
- **WHEN** the catalog lists rnnoise
- **THEN** its role is noise suppression and its status is optional

### Requirement: Provider demucs
Provider `demucs` MUST be optional source separation.

#### Scenario: Demucs
- **WHEN** the catalog lists demucs
- **THEN** its role is source separation and its status is optional

### Requirement: Provider stub
Provider `stub` MUST be the deterministic provider for CI and dry pipelines, with catalog status tests.

#### Scenario: Stub in the catalog
- **WHEN** the catalog lists stub
- **THEN** its role is deterministic CI or dry pipelines and its status is tests

### Requirement: Providers are extensible
The provider set SHALL stay open, with each filter naming who runs it and which operation runs.

#### Scenario: Further providers
- **WHEN** a chain names ffmpeg, sox, deepfilternet, rnnoise, demucs, or a later provider
- **THEN** the Job schema still identifies that filter by provider plus operation

### Requirement: Provider wiring status
Wiring SHALL keep `stub` as the CI and dry-Job copy-through default, use `ffmpeg` for real DSP when it is available, and leave `deepfilternet`, `rnnoise`, `demucs`, and further heavy backends typed but unwired.

#### Scenario: Stub copy-through
- **WHEN** a CI or dry Job uses the default provider
- **THEN** the provider is `stub` and the media is copied through

#### Scenario: Ffmpeg when available
- **WHEN** real DSP is requested and ffmpeg is available
- **THEN** provider `ffmpeg` performs that DSP

#### Scenario: Heavy backends unwired
- **WHEN** a heavy backend such as `deepfilternet`, `rnnoise`, or `demucs` is named
- **THEN** it stays typed and is not wired yet

### Requirement: Ffmpeg binary discovery
The ffmpeg binary MUST be `$VD_FFMPEG` when that variable is set, and otherwise `ffmpeg` on `PATH`. There is no `FFMPEG` environment variable.

#### Scenario: Override
- **WHEN** `$VD_FFMPEG` is set
- **THEN** provider `ffmpeg` uses that binary

#### Scenario: Path fallback
- **WHEN** `$VD_FFMPEG` is unset
- **THEN** provider `ffmpeg` uses `ffmpeg` on `PATH`

#### Scenario: No FFMPEG variable
- **WHEN** the environment sets `FFMPEG` and does not set `VD_FFMPEG`
- **THEN** that `FFMPEG` variable is not the binary selector

### Requirement: Config subcommands
`vd-preprocess config` MUST support `list`, `get`, `set`, and `path`.

#### Scenario: Provider get and set
- **WHEN** the user runs `vd-preprocess config set provider ffmpeg`, `vd-preprocess config get provider`, `vd-preprocess config list`, or `vd-preprocess config path`
- **THEN** the provider default is written, read, listed, or the config path is shown

### Requirement: Planned config keys
Planned first-class config keys MUST include `provider` (default for `type:` and `--filter` sugar), `progress` (`text` or `json`), and provider-specific values such as the ffmpeg path and the deepfilternet model directory.

#### Scenario: Planned keys
- **WHEN** the planned config surface is present
- **THEN** `provider`, `progress`, and provider-specific paths are first-class keys

### Requirement: Step-level default provider
A preprocess step MUST be able to set `options.provider` as the default for short `type:` filters, analogous to `transcribe` `engine`.

#### Scenario: Step default
- **WHEN** a step sets `provider: ffmpeg` and lists `type: normalize` and `type: resample` with `rate: 16000`
- **THEN** those short filters use `ffmpeg`

### Requirement: Discovery stays out of the meeting model
Auth, model paths, and binary discovery SHALL go through env and config and stay out of the Meeting Model.

#### Scenario: Not a meeting field
- **WHEN** a binary path or model path is configured
- **THEN** it is env or config
- **AND** it is not stored as Meeting Model state

### Requirement: Execution plan contents
Dry-run MUST emit an ExecutionPlan after provider resolution, containing the default provider, expanded filters with provider, operation, and params, resolved binaries and models, and the output path, with no media writes and no DSP invoke.

#### Scenario: Plan fields
- **WHEN** `--dry-run` builds the plan
- **THEN** the plan includes the default provider, each expanded filter’s provider, operation, and params, resolved binaries and models, and the output path
- **AND** no media is written and DSP is not invoked

### Requirement: Progress events
Progress on stderr MUST follow `start`, then an optional per-filter `phase`, then `done` or `error`.

#### Scenario: Event order
- **WHEN** progress is enabled
- **THEN** stderr receives `start`, optional per-filter `phase` events, then `done` or `error`

### Requirement: TimeMap sidecar
When timing filters rewrite the clock, including `speed` and `trim-silence`, the step MUST emit a TimeMap sidecar `{output_stem}.timemap.json` mapping processed time to original time.

#### Scenario: Timing rewrite
- **WHEN** the chain includes a timing filter that rewrites the clock, such as `speed` or `trim-silence`
- **THEN** prepared media is accompanied by `{output_stem}.timemap.json`
- **AND** the map direction is processed time to original time

### Requirement: Executor remaps timeline artifacts
The Job Executor MUST remap downstream timeline artifacts with that TimeMap.

#### Scenario: Downstream timelines
- **WHEN** a preprocess step has written a TimeMap sidecar
- **THEN** the Job Executor remaps downstream timeline artifacts from processed time back to original time

### Requirement: Timeline-sensitive branches
A timeline-sensitive branch MUST NOT rewrite time with `speed` or aggressive `trim-silence` unless the planner accepts the skew.

#### Scenario: Planner accepts skew
- **WHEN** a branch shares a timeline with diarize or merge and the planner has not accepted skew
- **THEN** the chain does not use `speed` or aggressive `trim-silence`

### Requirement: Timeline purposes guard
A timeline branch MUST avoid `speed` and silence removal that desynchronizes speakers unless `purposes` allow it.

#### Scenario: Purposes allow desync
- **WHEN** a room or timeline branch is built and `purposes` do not allow speaker desync
- **THEN** the chain avoids `speed` and silence removal

### Requirement: CLI matches capability
CLI flags and Job `options` MUST express the same preprocess options.

#### Scenario: Same chain either way
- **WHEN** a chain is given with flags or with Job `options.filters`
- **THEN** both surfaces call the same implementation

### Requirement: Artifacts in and out
Prepared media MUST be registered like any other step output, with `id` mapping to the output path.

#### Scenario: Id registration
- **WHEN** a preprocess step sets `id`
- **THEN** that id registers the prepared-media path for downstream steps

### Requirement: Local-first providers
Default providers SHALL run on the machine, with optional ML denoiser asset download and no upload of user media by default.

#### Scenario: On-machine DSP
- **WHEN** a default provider runs
- **THEN** DSP runs on the machine

#### Scenario: No default upload
- **WHEN** an optional ML denoiser needs assets
- **THEN** asset download is allowed
- **AND** user media is not uploaded by default

### Requirement: Preprocess knows no meeting or ASR policy
`vd-preprocess` SHALL stay unaware of meetings, ASR engines, and speaker identity, and not assume every provider is ffmpeg.

#### Scenario: Callers own policy
- **WHEN** a meeting or ASR policy chooses filters
- **THEN** the planner puts that policy in `options.filters` and an optional default `provider`
- **AND** the binary does not infer it

### Requirement: Boundaries
`vd-preprocess` SHALL load the filter chain, resolve providers, run DSP or media steps, and write or register prepared media, without replacing `postprocess` or `fix-*`.

#### Scenario: What it owns
- **WHEN** a preprocess step runs
- **THEN** it loads the chain, resolves providers, runs the media steps, and registers prepared media

#### Scenario: What it leaves alone
- **WHEN** text repair or derived artifacts are required
- **THEN** those stay with `fix-*` and `postprocess`

### Requirement: Builder owns the default chain
The exact default ASR chain MUST be owned by the Job builder, not hard-coded inside the preprocess binary as a silent product mode.

#### Scenario: Binary has no silent mode
- **WHEN** the binary is invoked with an empty chain
- **THEN** it errors
- **AND** it does not insert the builder’s ASR chain on its own

### Requirement: Typical ASR filter intent
The documented typical ASR intent MUST be `extract-audio` when the input is video, then `resample` at rate `16000`, `mono`, optional `trim-silence` that defaults on for single-file ASR Jobs, then `normalize`.

#### Scenario: Typical intent
- **WHEN** a builder documents the typical single-file ASR chain
- **THEN** the intent is extract-audio for video, resample to 16000 Hz, mono, trim-silence on by default for that single-file ASR Job, and normalize

### Requirement: Default linear placement
The default single-source placement MUST be preprocess, then transcribe, then prepare-context, then `fix-*`, then optional postprocess.

#### Scenario: Linear head
- **WHEN** a default single-source Job includes the documented cleanup order
- **THEN** preprocess is first and transcribe follows it

### Requirement: Meeting placement
A meeting DAG MUST be allowed to use preprocess on each branch, with track preprocess then transcribe then `fix-*`, and room preprocess then diarize then meeting-merge.

#### Scenario: Per-role chains
- **WHEN** `vd-meeting` emits chains
- **THEN** a participant track can use its own preprocess chain before transcribe
- **AND** the room branch can use its own preprocess chain before diarize

### Requirement: Explicit Job may omit preprocess
An explicit Job MUST be allowed to omit preprocess or to place it only on selected branches.

#### Scenario: Omitted
- **WHEN** a Job author leaves preprocess out
- **THEN** the Executor does not require it on every branch

### Requirement: Pipeline inserts default ASR preprocess
The documented relationship to `vd-pipeline` MUST have the default builder insert `use: preprocess` with the default ASR chain before transcribe for `vd-pipeline run -i`.

#### Scenario: Builder insert
- **WHEN** the user runs `vd-pipeline run -i meeting.ogg` under this relationship
- **THEN** the builder inserts `use: preprocess` before transcribe

### Requirement: Platform twin
`vd-preprocess` MUST be the filter-chain twin of `vd-postprocess`: a filter is the unit of work, the domain is media, an empty chain is an error, and placement is anywhere in the DAG.

#### Scenario: Twin comparison
- **WHEN** preprocess is compared with postprocess
- **THEN** preprocess executes a graph of DSP or media filters identified by provider plus operation
- **AND** an empty chain is an error
- **AND** the step may sit anywhere in the capability DAG

### Requirement: Platform flow position
Media MUST enter the filter graph before the capability DAG, which sits before the recipe graph.

#### Scenario: Three executors
- **WHEN** the platform flow is described from this component
- **THEN** media goes through the filter graph to artifacts, then the capability DAG, then the recipe graph to derived artifacts
