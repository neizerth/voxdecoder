# vd-diarize

## Purpose

`vd-diarize` is local-first speaker diarization: one audio recording becomes a `SpeakerTimeline` of anonymous speech activity. The same binary and library serve the CLI and `use: diarize`. It does not transcribe, name people, fix text, or build meetings.

Status: implemented workspace member. Default backend `stub` infers a `SpeakerTimeline`. `pyannote` and `nemo` assets can be installed. Their `infer()` returns unavailable because the local runtime is not wired. Local pyannote and nemo inference is not shipped.

Sources: `src/cli/process/vd-diarize/cli.md`, `src/cli/process/vd-diarize/README.md`.

## Requirements

### Requirement: One timeline capability

`vd-diarize` MUST be both the CLI and the shared-Executor `use: diarize` library, answering who spoke when with anonymous ids, and not transcribe, name people, fix text, build meetings, or join a transcript / `fix-*` branch.
#### Scenario: CLI and Job share implementation

- **WHEN** a user runs the CLI or a Job step uses `use: diarize` with backend `stub`
- **THEN** both call the same diarization implementation and `stub` emits a `SpeakerTimeline`

#### Scenario: Meeting stays outside

- **WHEN** diarization runs
- **THEN** `vd-diarize` does not interpret a Meeting Model, and naming speakers is not done here

### Requirement: Commands and shorthand

The CLI MUST provide `run`, `install`, `remove`, `list`, `info`, and `config`, with `vd-diarize -i FILE` equivalent to `vd-diarize run -i FILE`.
#### Scenario: Run

- **WHEN** the user invokes `vd-diarize run` with backend `stub`
- **THEN** one audio file is diarized to a SpeakerTimeline

#### Scenario: Asset commands

- **WHEN** the user invokes `install`, `remove`, `list`, or `info`
- **THEN** those commands install, remove, list, or describe backend assets

#### Scenario: Shorthand

- **WHEN** the user invokes `vd-diarize -i FILE` with no subcommand
- **THEN** it is `run -i FILE`

### Requirement: Run arguments

`run` MUST require `--input`/`-i`, default `--output`/`-o` next to the input, accept `--output-dir`/`-d` for the default artifact name, `--backend` (default `stub`; `pyannote` and `nemo` select installable providers whose `infer()` is unavailable), `--model`/`-m` (provider default), `--device` (default `auto`), `--dry-run`, `--json` with `--dry-run`, `--progress` `text`|`json` (default `text`), `--quiet`/`-q`, and `--overwrite`.
#### Scenario: Input required

- **WHEN** `run` is invoked without an audio file
- **THEN** the input is missing

#### Scenario: Default output path

- **WHEN** `-o` is omitted
- **THEN** the export is written next to the input, or under `--output-dir` when `-d` is set, using the default artifact name

#### Scenario: Backend and model defaults

- **WHEN** `--backend` and `--model` are omitted
- **THEN** the provider comes from config and the model is that provider's default

#### Scenario: Device auto

- **WHEN** `--device` is omitted
- **THEN** the local device hint is `auto`

#### Scenario: Dry-run JSON

- **WHEN** the user passes `--dry-run --json`
- **THEN** the plan is emitted as JSON and inference does not run

#### Scenario: Quiet

- **WHEN** the user passes `-q` or `--quiet`
- **THEN** progress is not shown

### Requirement: Job step options

A `use: diarize` step MUST accept one audio input and options `backend.provider`, `backend.model`, and `device`. `stub` returns a SpeakerTimeline. `pyannote` and `nemo` do not.
#### Scenario: Documented step shape

- **WHEN** a Job step sets `backend.provider` to `stub`
- **THEN** `infer()` returns a SpeakerTimeline

#### Scenario: Unwired providers

- **WHEN** a Job step sets `backend.provider` to `pyannote` or `nemo`
- **THEN** `infer()` returns unavailable and the step does not emit a local pyannote or nemo timeline

### Requirement: Run behavior and exit codes

A run MUST resolve input (exit 3 if missing), then provider+model (CLI, Job options, config, default), then assets (exit 3 with an install hint if missing), then call `infer()`. `stub` writes a SpeakerTimeline with `backend` metadata. `pyannote` and `nemo` return unavailable. Exit 0 is success or `--dry-run`, exit 1 is inference, unavailable runtime, or I/O failure, and exit 2 is bad options, an unknown provider, or usage errors.
#### Scenario: Missing file

- **WHEN** the input path is missing
- **THEN** the exit code is `3`

#### Scenario: Missing assets

- **WHEN** the selected backend's assets are not installed
- **THEN** the exit code is `3` and the error hints to install

#### Scenario: Unknown provider

- **WHEN** the provider is unknown or the options are invalid
- **THEN** the exit code is `2`

#### Scenario: Dry-run

- **WHEN** `--dry-run` is set and the plan resolves
- **THEN** the exit code is `0` and no timeline is inferred

#### Scenario: Inference failure

- **WHEN** `stub` inference or artifact I/O fails
- **THEN** the exit code is `1`

#### Scenario: Unwired backend

- **WHEN** the selected backend is `pyannote` or `nemo`
- **THEN** `infer()` returns unavailable and the run does not write a local pyannote or nemo SpeakerTimeline

#### Scenario: Success

- **WHEN** `stub` inference writes the SpeakerTimeline
- **THEN** the exit code is `0` and `backend` metadata is present

### Requirement: Asset install

`install` MUST install backend assets (weights, configs, rules, tokenizers), not one opaque blob, from optional Hugging Face, a local directory, a configurable enterprise-mirror URL, or bundled assets, with `list`, `info`, and `remove` addressing that named provider.
#### Scenario: Install a provider

- **WHEN** the user runs `vd-diarize install pyannote` or `vd-diarize install nemo`
- **THEN** that provider's assets are installed from a supported channel

#### Scenario: List and info

- **WHEN** the user runs `vd-diarize list` or `vd-diarize info pyannote`
- **THEN** installed providers or that provider's details are shown

#### Scenario: Remove

- **WHEN** the user runs `vd-diarize remove pyannote`
- **THEN** installed assets for that provider are removed

### Requirement: Local inference and no upload

`stub` inference MUST stay on the local machine. The network is used only to install optional assets. Those assets are cached for CLI and Executor reuse. A run after install needs no network for `stub`. Audio and embeddings are not uploaded. Cloud APIs stay out of scope. Installing `pyannote` or `nemo` assets MUST NOT enable local inference for those providers.
#### Scenario: Stub after install

- **WHEN** the selected backend is `stub`
- **THEN** `infer()` returns a SpeakerTimeline on the local machine and does not use the network

#### Scenario: Installed pyannote or nemo

- **WHEN** `pyannote` or `nemo` assets are already installed
- **THEN** `infer()` still returns unavailable because the local runtime is not wired

#### Scenario: No cloud upload

- **WHEN** diarization runs
- **THEN** audio is not transmitted to a service

### Requirement: SpeakerTimeline contents

The canonical artifact MUST be `SpeakerTimeline` (`ArtifactType::SpeakerTimeline`), including exports such as `meeting.diarization.json`: speech only, local anonymous ids, segments, optional confidence, overlaps, structured embeddings, and speech regions, required `backend` (`provider`, `model`, plus `version` and `device` when set), fields `version`, `audio.path`, `speakers`, `segments`, `overlaps`, `speech_regions`, optional `embeddings.per_speaker`, and no transcript text.
#### Scenario: Required backend block

- **WHEN** a SpeakerTimeline is written
- **THEN** `backend.provider` and `backend.model` are present and the body has no transcript text

#### Scenario: Optional richness

- **WHEN** the backend can supply confidence, overlaps, speech regions, or structured embeddings
- **THEN** those fields may be present and embeddings stay structured

### Requirement: Speaker ids are local

Speaker ids MUST stay local to one SpeakerTimeline, so `S0` in one file is not `S0` in another, names are never invented here, and `meeting-merge` is what maps an id to a person.
#### Scenario: Anonymous labels

- **WHEN** speakers are labeled
- **THEN** labels are anonymous ids such as `S0` and `S1`, not personal names

#### Scenario: No cross-file identity

- **WHEN** two SpeakerTimeline artifacts both contain `S0`
- **THEN** those ids are not a global identity

### Requirement: Scope guarantees

`vd-diarize` MUST take one audio recording and emit one speech-activity SpeakerTimeline, and not run ASR, treat ids as global, merge tracks, run `fix-*` or a transcript branch, export a meeting transcript, or upload audio.
#### Scenario: One file

- **WHEN** diarization is requested
- **THEN** exactly one audio recording is accepted

#### Scenario: No transcript branch

- **WHEN** a Job includes diarization
- **THEN** `vd-diarize` does not run a transcript or `fix-*` branch and does not export a meeting transcript

### Requirement: Swappable backends

Backends MUST be selected only by `backend.provider` and `backend.model`. `stub` is the backend that infers a SpeakerTimeline. `pyannote` and `nemo` are asset providers whose `infer()` returns unavailable. `speechbrain` and `wespeaker` are embedding components inside a stack, WhisperX is not a diarization backend, and Resemblyzer is not a production target.
#### Scenario: Provider plus model

- **WHEN** the user or Job sets `provider: pyannote` or `provider: nemo` and a model id
- **THEN** that pair selects the named provider, and `infer()` returns unavailable instead of a local timeline

#### Scenario: Not a diarization backend

- **WHEN** a caller expects WhisperX or Resemblyzer as a `vd-diarize` provider
- **THEN** WhisperX is not a diarization backend and Resemblyzer is not a production target

### Requirement: Config

`config` `list`/`get`/`set`/`path` MUST store `backend.provider` (default offline `stub`), `backend.model` (provider default), `progress` (default `text`), and `download_root` (platform cache) at `$VD_DIARIZE_CONFIG` or the platform config dir, with priority CLI, then Job options, then config, then default. Selecting `pyannote` or `nemo` after asset install does not wire a local runtime.
#### Scenario: Stub default

- **WHEN** no provider is set on the CLI, Job, or config
- **THEN** `backend.provider` is `stub` and can run offline

#### Scenario: Config path

- **WHEN** the user runs `vd-diarize config path`
- **THEN** the resolved file is `$VD_DIARIZE_CONFIG` or the platform config dir

#### Scenario: Priority

- **WHEN** CLI `--backend` and config `backend.provider` disagree
- **THEN** the CLI value wins over Job options, config, and the default

### Requirement: Public contract

The public contract MUST be `stub` inference of a SpeakerTimeline, installable `pyannote` and `nemo` assets whose `infer()` returns unavailable, and swappable `provider` + `model` names. Cloud diarization and identity mapping stay out of scope. The Executor schedules `use: diarize`. `vd-meeting` may plan that branch and does not reimplement it. `meeting-merge` owns `S*` names.
#### Scenario: Planner does not reimplement

- **WHEN** a meeting Job needs a speaker timeline
- **THEN** the planner adds `use: diarize` and does not reimplement diarization inside the meeting tool
