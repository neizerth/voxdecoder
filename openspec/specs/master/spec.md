# Master Specification

## Purpose

This is the VoxDecoder master contract: the system identity, the cross-cutting rules, and the map from each capability to the spec that owns its detailed behavior. Detailed flags, exit codes, and scenarios stay in the named capability spec. Sources: README.md, src/cli/fix/README.md, src/cli/manage/vdctl/README.md, src/desktop/README.md, openspec/config.yaml, and the capability specs under openspec/specs/.

Root README still lists a three-step fix chain and marks `vd-mcp` as planned. The more specific materials are `src/cli/fix/README.md` (five-step default audio cleanup) and `openspec/specs/vd-mcp/spec.md` (implemented v0). This master spec follows those more specific contracts.

## Requirements

### Requirement: Code quality gates

Rust sources MUST pass `cargo fmt --check` and workspace Clippy with `all`, `pedantic`, and `nursery` denied. `unsafe` MUST be forbidden. Production code MUST NOT use `unwrap`, `expect`, `panic`, `todo`, `unimplemented`, or `dbg`.

#### Scenario: Lint command

- **WHEN** a contributor runs `npm run lint:rust`
- **THEN** rustfmt, Clippy, and the 200-line ratchet all run
- **AND** a failure in any of those gates fails the command

### Requirement: Complexity thresholds

Clippy MUST enforce cognitive complexity at most 15, function length at most 80 lines, at most 7 arguments, and type complexity at most 200.

#### Scenario: Function over complexity cap

- **WHEN** a function exceeds a configured Clippy complexity threshold
- **THEN** Clippy fails the lint gate

### Requirement: File length ratchet

New Rust files MUST be at most 200 lines. Existing files over 200 lines MUST NOT grow. A shrink MUST update `scripts/lint-metrics-baseline.txt`.

#### Scenario: New oversized file

- **WHEN** a new Rust file exceeds 200 lines
- **THEN** the metrics gate fails

#### Scenario: Oversized file grows

- **WHEN** a baseline file over 200 lines grows past its recorded count
- **THEN** the metrics gate fails

### Requirement: Product scope

VoxDecoder MUST provide local speech-to-text, transcript cleanup, and derived artifacts.

#### Scenario: Local processing

- **WHEN** a user processes media with VoxDecoder
- **THEN** the product performs local speech-to-text, transcript cleanup, and derived artifacts

### Requirement: Artifact model

Every capability MUST transform one or more artifacts into one or more artifacts.

#### Scenario: Capability run

- **WHEN** a capability executes
- **THEN** its inputs and outputs are artifacts

### Requirement: Three executors

The platform MUST share one artifact-processing model across the filter graph (`vd-preprocess`), the capability DAG (`vd-pipeline`), and the recipe graph (`vd-postprocess`).

#### Scenario: Shared model

- **WHEN** media is processed into derived artifacts
- **THEN** those three executors run that shared model

### Requirement: Processing order

Processing MUST run the filter graph, then the capability DAG, then the recipe graph.

#### Scenario: End-to-end order

- **WHEN** media is processed into derived artifacts
- **THEN** `vd-preprocess` runs before `vd-pipeline`
- **AND** `vd-pipeline` runs before `vd-postprocess`

### Requirement: TimeMap remap

When a timing filter rewrote the clock, the executor MUST remap timeline artifacts onto the original media clock before they are registered as canonical.

#### Scenario: Clock rewrite

- **WHEN** a timing filter rewrote the clock and emitted a TimeMap
- **THEN** timeline artifacts are remapped onto the original media clock before they are registered as canonical

### Requirement: Runtime

`vd-srv` MUST be the Runtime that accepts Jobs, schedules work, limits resources, persists state, and exposes progress through the shared Executor.

#### Scenario: Background or container run

- **WHEN** work runs in the background, in Docker, or on Kubernetes
- **THEN** `vd-srv` is the Runtime

### Requirement: Runtime API clients

A Runtime API client MUST speak only the Runtime API.

#### Scenario: Documented clients

- **WHEN** the client is Desktop, Web, CLI `--via-srv`, REST, gRPC, `vd-mcp`, or `vd-audio`
- **THEN** it speaks only the Runtime API

### Requirement: MCP gateway

`vd-mcp` MUST forward Runtime requests and MUST NOT plan or execute Jobs.

#### Scenario: Gateway call

- **WHEN** an MCP host invokes a `vd-mcp` tool
- **THEN** the gateway forwards a Runtime request
- **AND** a planner in the Runtime builds the Job

### Requirement: Unified local entrypoint

`vd-audio` MUST classify inputs, build the matching Runtime request, and submit it to `vd-srv`. It MUST NOT run a Job itself.

#### Scenario: Local audio submit

- **WHEN** a user runs `vd-audio` on local media
- **THEN** `vd-audio` submits a Runtime request to `vd-srv`
- **AND** `vd-audio` does not execute the Job

### Requirement: Foreground local CLIs

`vd-pipeline run` and `vd-meeting` MAY plan or run locally without a Runtime. Background work MUST go through the Runtime.

#### Scenario: Foreground pipeline

- **WHEN** `vd-pipeline run` executes in the foreground without `vd-srv`
- **THEN** it may plan and run locally

#### Scenario: Background job

- **WHEN** work runs in the background
- **THEN** that work goes through the Runtime

### Requirement: Meeting planner

`vd-meeting` MUST plan a Meeting Request into a Job and MUST NOT execute capability steps.

#### Scenario: Meeting plan

- **WHEN** `vd-meeting` plans a meeting
- **THEN** it emits a Job
- **AND** it does not execute the capability steps

### Requirement: Platform control

Everything that modifies the platform MUST go through `vdctl`. `vdctl` MUST NOT process user media.

#### Scenario: Install or update

- **WHEN** the local installation is installed, updated, started, or stopped
- **THEN** that change goes through `vdctl`

#### Scenario: Media processing

- **WHEN** user media is transcribed or cleaned
- **THEN** `vdctl` does not perform that processing

### Requirement: User data path

Everything that processes user data MUST go through the Runtime, except the documented foreground local CLIs.

#### Scenario: Runtime processing

- **WHEN** user data is processed through a Runtime client
- **THEN** that processing goes through the Runtime

### Requirement: AI communication

Everything that communicates with AI MUST go through Runtime capabilities.

#### Scenario: AI step

- **WHEN** a Job needs an AI capability
- **THEN** that communication goes through a Runtime capability

### Requirement: Default audio cleanup order

The default audio cleanup order MUST be `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`.

#### Scenario: Default audio job

- **WHEN** a default audio job cleans a transcript
- **THEN** those five fix stages run in that order

### Requirement: Project assets directory

The default project assets directory MUST be `.voxdecoder/` with `md/` and `terms.yml`.

#### Scenario: Default assets path

- **WHEN** no project-directory override is set
- **THEN** project assets live under `.voxdecoder/`

### Requirement: Project directory override

The project assets directory MUST be overridable with `$VD_PROJECT_DIR` or `VD_PROJECT_DIR=` in `.voxdecoder/env` or `.env`.

#### Scenario: Override set

- **WHEN** `$VD_PROJECT_DIR` or `VD_PROJECT_DIR=` is set
- **THEN** that path is the project assets directory

### Requirement: InputSource

An InputSource MUST be the single client shape for pointing the Runtime at media or prior artifacts.

#### Scenario: Client points at media

- **WHEN** a Runtime client names media or a prior artifact
- **THEN** it uses an InputSource

### Requirement: Capability map platform

The `platform` capability MUST own the shared artifact-processing model, executor roles, TimeMap rules, and Runtime/client role split in `openspec/specs/platform/spec.md`.

#### Scenario: Platform lookup

- **WHEN** a change needs the shared platform model
- **THEN** the owning contract is `openspec/specs/platform/spec.md`

### Requirement: Capability map input-source

The `input-source` capability MUST own the InputSource contract in `openspec/specs/input-source/spec.md`.

#### Scenario: InputSource lookup

- **WHEN** a change needs InputSource behavior
- **THEN** the owning contract is `openspec/specs/input-source/spec.md`

### Requirement: Capability map distribution

The `distribution` capability MUST own native and container build, image, and release-channel rules in `openspec/specs/distribution/spec.md`.

#### Scenario: Distribution lookup

- **WHEN** a change needs build or distribution behavior
- **THEN** the owning contract is `openspec/specs/distribution/spec.md`

### Requirement: Capability map output-layout

The `output-layout` capability MUST own the transparent output layout in `openspec/specs/output-layout/spec.md`.

#### Scenario: Output layout lookup

- **WHEN** a change needs default output paths or `{stem}.raw.md` behavior
- **THEN** the owning contract is `openspec/specs/output-layout/spec.md`

### Requirement: Capability map named-contexts

The `named-contexts` capability MUST own named Context bundles in `openspec/specs/named-contexts/spec.md`.

#### Scenario: Named Context lookup

- **WHEN** a change needs named Context storage or `--context` behavior
- **THEN** the owning contract is `openspec/specs/named-contexts/spec.md`

### Requirement: Capability map skills

The `skills` capability MUST own VoxDecoder Skill assets in `openspec/specs/skills/spec.md`.

#### Scenario: Skills lookup

- **WHEN** a change needs `vd-audio` or `vd-meeting` skill behavior
- **THEN** the owning contract is `openspec/specs/skills/spec.md`

### Requirement: Capability map vd-assets

The `vd-assets` capability MUST own project asset preparation in `openspec/specs/vd-assets/spec.md`.

#### Scenario: Assets lookup

- **WHEN** a change needs `.voxdecoder/` asset preparation
- **THEN** the owning contract is `openspec/specs/vd-assets/spec.md`

### Requirement: Capability map vd-audio

The `vd-audio` capability MUST own the unified local Runtime client in `openspec/specs/vd-audio/spec.md`.

#### Scenario: vd-audio lookup

- **WHEN** a change needs `vd-audio` behavior
- **THEN** the owning contract is `openspec/specs/vd-audio/spec.md`

### Requirement: Capability map vd-diarize

The `vd-diarize` capability MUST own speaker diarization in `openspec/specs/vd-diarize/spec.md`.

#### Scenario: Diarize lookup

- **WHEN** a change needs SpeakerTimeline behavior
- **THEN** the owning contract is `openspec/specs/vd-diarize/spec.md`

### Requirement: Capability map vd-gigaam

The `vd-gigaam` capability MUST own local GigaAM transcription in `openspec/specs/vd-gigaam/spec.md`.

#### Scenario: GigaAM lookup

- **WHEN** a change needs GigaAM transcription behavior
- **THEN** the owning contract is `openspec/specs/vd-gigaam/spec.md`

### Requirement: Capability map vd-url

The `vd-url` capability MUST own online-media import in `openspec/specs/vd-url/spec.md`.

#### Scenario: URL import lookup

- **WHEN** a change needs URL-to-media import behavior
- **THEN** the owning contract is `openspec/specs/vd-url/spec.md`

### Requirement: Capability map vd-preprocess

The `vd-preprocess` capability MUST own the media filter graph in `openspec/specs/vd-preprocess/spec.md`.

#### Scenario: Preprocess lookup

- **WHEN** a change needs filter-graph behavior
- **THEN** the owning contract is `openspec/specs/vd-preprocess/spec.md`

### Requirement: Capability map vd-pipeline

The `vd-pipeline` capability MUST own the Job Executor and capability DAG in `openspec/specs/vd-pipeline/spec.md`.

#### Scenario: Pipeline lookup

- **WHEN** a change needs Job execution or `use:` capability behavior
- **THEN** the owning contract is `openspec/specs/vd-pipeline/spec.md`

### Requirement: Capability map vd-meeting

The `vd-meeting` capability MUST own meeting planning in `openspec/specs/vd-meeting/spec.md`.

#### Scenario: Meeting lookup

- **WHEN** a change needs Meeting Planner behavior
- **THEN** the owning contract is `openspec/specs/vd-meeting/spec.md`

### Requirement: Capability map vd-postprocess

The `vd-postprocess` capability MUST own recipe-graph execution in `openspec/specs/vd-postprocess/spec.md`.

#### Scenario: Postprocess lookup

- **WHEN** a change needs recipe-graph behavior
- **THEN** the owning contract is `openspec/specs/vd-postprocess/spec.md`

### Requirement: Capability map vd-text

The `vd-text` capability MUST own the shared linguistic library in `openspec/specs/vd-text/spec.md`.

#### Scenario: vd-text lookup

- **WHEN** a change needs shared linguistic library behavior
- **THEN** the owning contract is `openspec/specs/vd-text/spec.md`

### Requirement: Capability map vd-fix-casing

The `vd-fix-casing` capability MUST own presentation cleanup in `openspec/specs/vd-fix-casing/spec.md`.

#### Scenario: Casing lookup

- **WHEN** a change needs punctuation, casing, or whitespace cleanup
- **THEN** the owning contract is `openspec/specs/vd-fix-casing/spec.md`

### Requirement: Capability map vd-fix-asr

The `vd-fix-asr` capability MUST own ASR wording repair in `openspec/specs/vd-fix-asr/spec.md`.

#### Scenario: ASR repair lookup

- **WHEN** a change needs recognition-mistake repair
- **THEN** the owning contract is `openspec/specs/vd-fix-asr/spec.md`

### Requirement: Capability map vd-fix-disfluency

The `vd-fix-disfluency` capability MUST own speech-noise removal in `openspec/specs/vd-fix-disfluency/spec.md`.

#### Scenario: Disfluency lookup

- **WHEN** a change needs filler or speech-noise removal
- **THEN** the owning contract is `openspec/specs/vd-fix-disfluency/spec.md`

### Requirement: Capability map vd-fix-terms

The `vd-fix-terms` capability MUST own canonical terminology in `openspec/specs/vd-fix-terms/spec.md`.

#### Scenario: Terms lookup

- **WHEN** a change needs canonical term locking
- **THEN** the owning contract is `openspec/specs/vd-fix-terms/spec.md`

### Requirement: Capability map vd-fix-layout

The `vd-fix-layout` capability MUST own paragraph and block layout in `openspec/specs/vd-fix-layout/spec.md`.

#### Scenario: Layout lookup

- **WHEN** a change needs paragraph layout behavior
- **THEN** the owning contract is `openspec/specs/vd-fix-layout/spec.md`

### Requirement: Capability map vd-fix-overlap

The `vd-fix-overlap` capability MUST own duplicated-speech removal after meeting merge in `openspec/specs/vd-fix-overlap/spec.md`.

#### Scenario: Overlap lookup

- **WHEN** a change needs overlap cleanup across speaker branches
- **THEN** the owning contract is `openspec/specs/vd-fix-overlap/spec.md`

### Requirement: Capability map vd-fix-ai

The `vd-fix-ai` capability MUST own tiered local AI transcript cleanup in `openspec/specs/vd-fix-ai/spec.md`.

#### Scenario: AI cleanup lookup

- **WHEN** a change needs local AI transcript cleanup
- **THEN** the owning contract is `openspec/specs/vd-fix-ai/spec.md`

### Requirement: Capability map vd-srv

The `vd-srv` capability MUST own the Runtime API and Runtime process in `openspec/specs/vd-srv/spec.md`.

#### Scenario: Runtime lookup

- **WHEN** a change needs Runtime API, queue, or transport behavior
- **THEN** the owning contract is `openspec/specs/vd-srv/spec.md`

### Requirement: Capability map vd-mcp

The `vd-mcp` capability MUST own the MCP gateway in `openspec/specs/vd-mcp/spec.md`.

#### Scenario: MCP lookup

- **WHEN** a change needs MCP gateway behavior
- **THEN** the owning contract is `openspec/specs/vd-mcp/spec.md`

### Requirement: Capability map vdctl

The `vdctl` capability MUST own local installation control in `openspec/specs/vdctl/spec.md`.

#### Scenario: vdctl lookup

- **WHEN** a change needs install, Runtime supervision, skills, or health behavior
- **THEN** the owning contract is `openspec/specs/vdctl/spec.md`

### Requirement: Reserved Whisper CLI

`vd-whisper` MUST remain a reserved Whisper ASR CLI until a capability spec for it exists.

#### Scenario: Whisper reserved

- **WHEN** a caller looks up Whisper ASR in the current product map
- **THEN** `vd-whisper` is reserved
- **AND** no `openspec/specs/vd-whisper/spec.md` contract is claimed

### Requirement: Unspecified unit tool

`vd-unit` MUST remain unspecified until a capability spec for it exists.

#### Scenario: Unit tool TBD

- **WHEN** a caller looks up `vd-unit` in the current product map
- **THEN** README marks it TBD
- **AND** no `openspec/specs/vd-unit/spec.md` contract is claimed

### Requirement: Desktop client

The Desktop app MUST be a Runtime API client of local `vd-srv`.

#### Scenario: Desktop talks to Runtime

- **WHEN** Desktop submits or observes work
- **THEN** it uses the Runtime API of local `vd-srv`

### Requirement: Master does not replace capability specs

A capability change MUST update the owning capability spec. The master spec MUST keep the system map and MUST NOT silently replace a capability contract.

#### Scenario: Capability behavior change

- **WHEN** a change alters `vd-gigaam` behavior
- **THEN** `openspec/specs/vd-gigaam/spec.md` is updated
- **AND** the master map still points at that spec
