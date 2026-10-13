# Input Source Specification

## Purpose

An InputSource is the single client shape for pointing the Runtime at media or prior artifacts. `plan.audio` and `plan.meeting` resolve `InputSource.url` to a local path before planning. Default plans do not insert `use: import-url`. An explicit Job step `use: import-url` still runs the `vd-url` library. Sources: docs/input-source.md, docs/adr/0008-input-resolution-layer.md, and the InputSource contract in src/cli/process/vd-url/README.md.

## Requirements

### Requirement: Shared client shape

Every Runtime client MUST use the same InputSource shape for media and prior artifacts.

#### Scenario: Clients share the shape

- **WHEN** MCP, Desktop, CLI, REST, or Web points the Runtime at an input
- **THEN** the pointer is an InputSource
- **AND** Domain Requests use that same shape

### Requirement: No private upload protocol

The gateway MUST NOT invent a private upload protocol for inputs.

#### Scenario: Gateway uses InputSource

- **WHEN** a gateway accepts media or a prior artifact
- **THEN** it uses InputSource
- **AND** it does not define its own upload protocol

### Requirement: Exactly one source field

An InputSource MUST set exactly one of `path`, `uri`, `url`, `artifact`, or `blob`.

#### Scenario: One field

- **WHEN** an InputSource is parsed
- **THEN** XOR validation accepts it only when exactly one of those fields is set

#### Scenario: Missing or multiple fields

- **WHEN** an InputSource sets none of those fields or more than one
- **THEN** XOR validation rejects it

### Requirement: Path field

The `path` field MUST be a filesystem path visible to the Runtime or the host.

#### Scenario: Local audio path

- **WHEN** audio is `/work/meeting.wav`
- **THEN** the InputSource is `path: /work/meeting.wav`

### Requirement: URI field

The `uri` field MUST carry a generic scheme, especially `file://`, and any other scheme MUST be one the Runtime policy allows.

#### Scenario: File URI

- **WHEN** the InputSource uri is `file://`
- **THEN** that uri is a valid generic-scheme input

#### Scenario: Other scheme

- **WHEN** the uri scheme is not `file://`
- **THEN** it is allowed only under Runtime policy
- **AND** ADR 0008 names no v1 resolver for that non-file uri

### Requirement: URL field

The `url` field MUST carry http or https online media.

#### Scenario: Online audio

- **WHEN** audio is an http or https URL such as `https://youtu.be/...`
- **THEN** the InputSource field is `url`
- **AND** it is not a separate `source:` type

### Requirement: Prefer URL over URI

Online media MUST use `url`, and generic schemes MUST stay on `uri`.

#### Scenario: Online versus file scheme

- **WHEN** the input is online media
- **THEN** the field is `url`
- **AND** `uri` remains the field for generic schemes, especially `file://`

### Requirement: Artifact field

The `artifact` field MUST be an ArtifactId already known to the Runtime.

#### Scenario: Known artifact

- **WHEN** the client names an artifact the Runtime already stores
- **THEN** the InputSource field is `artifact`

### Requirement: Blob field

The `blob` field MUST be a small inline payload, such as MCP binary or base64, and the Runtime MUST store it.

#### Scenario: Inline payload

- **WHEN** a client inlines a small payload
- **THEN** the InputSource field is `blob`
- **AND** the Runtime stores that payload

### Requirement: Blob is not bulk storage

A blob MUST stay a small payload, and MCP MUST NOT be treated as a bulk file store.

#### Scenario: Large media

- **WHEN** media is too large for a small inline payload
- **THEN** it is not sent as `blob`
- **AND** MCP is not used as the bulk store

### Requirement: Resolution order

Resolution MUST run InputSource through the vd-input resolver to a ResolvedInput before the planner builds a Job for the executor.

#### Scenario: Pipeline order

- **WHEN** a user input is resolved
- **THEN** the order is InputSource, then vd-input, then ResolvedInput, then Planner, then Job, then Executor

### Requirement: ResolvedInput contents

ResolvedInput MUST provide Runtime-ready paths for audio and metadata, and it MUST allow an optional subtitle path.

#### Scenario: Audio and metadata

- **WHEN** resolution succeeds for playable media
- **THEN** ResolvedInput includes audio and metadata paths

#### Scenario: Optional subtitle

- **WHEN** resolution also produces subtitles
- **THEN** ResolvedInput may include a subtitle path
- **AND** a subtitle path is optional

### Requirement: File resolver

`path` and `file://` MUST resolve through the file resolver.

#### Scenario: Path resolver

- **WHEN** the InputSource field is `path`
- **THEN** the file resolver materializes it

#### Scenario: File URI resolver

- **WHEN** the InputSource uri is `file://`
- **THEN** the file resolver materializes it

### Requirement: URL resolver

`url` MUST resolve through one UrlResolver shared by `vd-url` and the Runtime.

#### Scenario: Shared resolver

- **WHEN** the Runtime or the `vd-url` CLI resolves a url
- **THEN** both use that same UrlResolver
- **AND** the Planning API does not own the HTTP or yt-dlp implementation

### Requirement: Artifact resolver

`artifact` MUST resolve through the artifact-store resolver.

#### Scenario: Store lookup

- **WHEN** the InputSource field is `artifact`
- **THEN** the artifact resolver reads it from the artifact store

### Requirement: Blob resolver

`blob` MUST resolve through the blob-ingest resolver.

#### Scenario: Ingest

- **WHEN** the InputSource field is `blob`
- **THEN** the blob resolver ingests it

### Requirement: Resolve operation

Resolution MUST be `resolve(InputSource, ResolveContext)` and MUST return ResolvedInput.

#### Scenario: Call shape

- **WHEN** the Runtime resolves an input
- **THEN** it calls `resolve` with the InputSource and a ResolveContext
- **AND** the result is a ResolvedInput

### Requirement: Resolver ownership

vd-input MUST own InputSource parsing and XOR validation, provider and resolver selection, artifact materialization, and metadata propagation into ResolvedInput.

#### Scenario: Owned work

- **WHEN** an InputSource is resolved
- **THEN** vd-input parses it, selects the resolver, materializes artifacts, and copies metadata onto ResolvedInput

### Requirement: Resolver non-ownership

vd-input MUST NOT own Job construction, scheduling, transcription, preprocess, diarize, or postprocess.

#### Scenario: Left to later stages

- **WHEN** resolution finishes
- **THEN** vd-input has not built the Job, scheduled it, or run transcription, preprocess, diarize, or postprocess

### Requirement: Resolution before planning

Input resolution MUST finish before Job planning.

#### Scenario: Planner starts

- **WHEN** a planner builds a Job
- **THEN** resolution has already produced artifacts

### Requirement: Planners consume artifacts

A planner MUST consume ResolvedInput artifact paths and MUST NOT consume raw user sources.

#### Scenario: URL hidden from planner

- **WHEN** the original InputSource was a url
- **THEN** the planner does not see `InputSource.url`
- **AND** it receives artifact paths from ResolvedInput

#### Scenario: Any original source

- **WHEN** artifacts came from a local file, a URL, another Job, or a future provider
- **THEN** the planner still receives only Runtime artifacts

### Requirement: Runtime owns resolution

The Runtime MUST resolve inputs through vd-input on the Planning API, and frontends and domain planners MUST NOT resolve inputs themselves.

#### Scenario: Frontend submits a source

- **WHEN** a frontend or domain planner has an InputSource
- **THEN** it leaves resolution to the Runtime
- **AND** it does not resolve that input independently

### Requirement: Import options sit on the request

Import options, including `subtitles` values `ignore`, `prefer`, and `require`, and a resolver hint, MUST live on the Domain Request or ResolveContext and MUST NOT be fields inside InputSource.

#### Scenario: Subtitle policy beside a url

- **WHEN** a request sets `subtitles: prefer` for `audio.url`
- **THEN** `subtitles` is request or ResolveContext data
- **AND** it is not a field of the InputSource

#### Scenario: Job step options

- **WHEN** the same option is carried as a Job step option
- **THEN** it is still outside the InputSource object

### Requirement: Import provenance

Online import provenance, including `import.provider`, MUST live on the Metadata Artifact.

#### Scenario: Provider recorded

- **WHEN** online media is imported
- **THEN** the Metadata Artifact carries `import.provider`
- **AND** that provenance is not stored inside the InputSource

### Requirement: Static default audio pipeline

After resolution, the default audio pipeline MUST stay static: ResolvedInput audio, then preprocess, then transcribe, then the fix steps.

#### Scenario: File or url

- **WHEN** the original source was a file or a url
- **THEN** `default_job` still builds that same static pipeline
- **AND** the pipeline shape does not depend on the original source kind

### Requirement: Default planners omit import-url

`default_job` and meeting DAG builders MUST NOT insert `import-url`.

#### Scenario: Default audio job

- **WHEN** `default_job` is constructed after URL resolution
- **THEN** it does not insert an `import-url` step

#### Scenario: Meeting DAG

- **WHEN** a meeting DAG is built
- **THEN** the builder does not insert `import-url`

### Requirement: Explicit import-url remains

The `import-url` capability MUST remain available for an explicit Job and for the `vd-url` CLI.

#### Scenario: Explicit job

- **WHEN** a Job explicitly requests `import-url`
- **THEN** that capability is still allowed

#### Scenario: CLI

- **WHEN** the `vd-url` CLI imports a URL
- **THEN** it may use the same import library as an explicit capability leaf
- **AND** domain planners still do not emit `import-url` by default

### Requirement: Meeting inputs per entry

The Planning API MUST resolve each meeting input through vd-input before the meeting planner runs, and the meeting DAG MUST be built from the local artifact paths.

#### Scenario: Role plus one source

- **WHEN** a meeting entry has a role such as `room` or `context` and exactly one InputSource field
- **THEN** that entry is resolved on its own
- **AND** the planner receives the local artifact path rather than the original url or path

### Requirement: Remote materialization before planning

URL and other remote sources MUST be materialized to local artifact paths before the planner builds the Job. That resolution MUST NOT insert `use: import-url` into the default DAG.

#### Scenario: Submit sees artifacts

- **WHEN** a Job is submitted from a remote InputSource
- **THEN** the URL has already been resolved to a local path, and the default DAG does not contain `use: import-url`

### Requirement: Plan-only download

Plan-only resolution of a live URL MUST be permitted to download, and tests MUST be permitted to use a stub provider.

#### Scenario: Live URL plan

- **WHEN** a plan-only request resolves a live URL
- **THEN** resolution may download during Planning

#### Scenario: Test stub

- **WHEN** a test resolves a remote source
- **THEN** it may use a stub provider instead of downloading

### Requirement: Deterministic default jobs

A default Job MUST be deterministic for a given ResolvedInput.

#### Scenario: Same artifacts

- **WHEN** two resolutions yield the same ResolvedInput audio
- **THEN** the default audio pipeline is the same Job shape

### Requirement: New provider is a new resolver

A new input provider MUST be added only as a new Resolver.

#### Scenario: Provider without planner edits

- **WHEN** a new provider is added
- **THEN** the change is a new Resolver
- **AND** planners stay source-agnostic

### Requirement: Future providers unchecked

Future providers, including Vimeo, RuTube, VK Video, archives, and cloud storage, MUST NOT require Planner changes, and ADR 0008 leaves that success criterion unchecked.

#### Scenario: Named future sources

- **WHEN** a future Vimeo, RuTube, VK Video, archive, or cloud-storage source is added
- **THEN** the intended outcome is a new Resolver with no Planner change
- **AND** that success criterion is not checked

### Requirement: Acceptance still pending

ADR 0008 MUST remain short of Accepted until Runtime and MCP docs and skills are aligned.

#### Scenario: Implemented but not Accepted

- **WHEN** the crate behavior is already implemented in-tree
- **THEN** the ADR status note still withholds Accepted
- **AND** promotion waits on Runtime and MCP docs and skills
