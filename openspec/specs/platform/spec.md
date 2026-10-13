# Platform Specification

## Purpose

VoxDecoder is an artifact-processing platform where every capability maps Artifact(s) to Artifact(s), and the filter graph, capability DAG, and recipe graph share that model. Resource-class leases live inside the Runtime job worker. There is no separate Resource Manager process. A TimeMap is emitted when a timing filter rewrites the clock. Sources: README.md, docs/runtime.md, docs/adr/0001-platform-refactoring-plan.md.

## Requirements

### Requirement: Artifact transformation

Every capability MUST transform one or more artifacts into one or more artifacts.

#### Scenario: Capability runs

- **WHEN** a capability executes
- **THEN** its inputs and outputs are artifacts

### Requirement: Shared execution model

The platform MUST share one artifact-processing model across the filter graph, the capability DAG, and the recipe graph.

#### Scenario: Three executors

- **WHEN** media is processed into derived artifacts
- **THEN** `vd-preprocess`, `vd-pipeline`, and `vd-postprocess` are the three executors of that model

### Requirement: Filter graph executor

`vd-preprocess` MUST execute a graph of media filters, including ffmpeg, into prepared media.

#### Scenario: Prepared media

- **WHEN** a filter graph runs
- **THEN** the product is prepared media
- **AND** a TimeMap is included only when a timing filter rewrites the clock

### Requirement: Capability DAG executor

`vd-pipeline` MUST execute a DAG of capabilities such as `transcribe`, `diarize`, `meeting-merge`, and `postprocess`.

#### Scenario: DAG product

- **WHEN** the capability DAG runs
- **THEN** the product is domain artifacts such as a transcript or a timeline

### Requirement: Recipe graph executor

`vd-postprocess` MUST execute a graph of recipe nodes, including `LLM`, `process`, `http`, and `mcp`, through `ExecutionRunner`.

#### Scenario: Derived artifacts

- **WHEN** a recipe graph runs
- **THEN** the product is derived artifacts

### Requirement: Processing order

Processing MUST run the filter graph, then the capability DAG, then the recipe graph. When a timing filter rewrote the clock, the executor MUST remap timeline artifacts onto the original media clock before they are registered as canonical.

#### Scenario: Clock preserved into canonical artifacts

- **WHEN** a timing filter rewrote the clock and emitted a TimeMap
- **THEN** the executor remaps timeline artifacts onto the original media clock before they are registered as canonical
- **AND** the recipe graph then consumes those canonical artifacts

#### Scenario: No clock rewrite

- **WHEN** no timing filter rewrites the clock
- **THEN** no TimeMap is required between prepared media and the capability DAG

### Requirement: Layer abstractions

Each graph layer MUST own its own abstraction.

#### Scenario: Preprocess layer

- **WHEN** the filter graph builds a transformation
- **THEN** the unit is a filter and the product is prepared media, plus a TimeMap when time changes

#### Scenario: Pipeline layer

- **WHEN** the capability DAG builds a transformation
- **THEN** the unit is a capability and the product is a domain artifact

#### Scenario: Postprocess layer

- **WHEN** the recipe graph builds a transformation
- **THEN** the unit is a recipe node and the product is a derived artifact

#### Scenario: Meeting planner layer

- **WHEN** `vd-meeting` builds a transformation
- **THEN** the unit is a planner and the product is a Job that is a capability DAG

### Requirement: DAG execution

The executor MUST execute a Job as a DAG rather than a strictly linear chain.

#### Scenario: Dependency edges

- **WHEN** a Job names steps with dependencies
- **THEN** a later step waits for the steps it depends on
- **AND** the chain is not required to be a single line

### Requirement: Node start after dependencies

A DAG node MUST start only after all of its dependencies have completed.

#### Scenario: Waiting step

- **WHEN** a step still has an incomplete dependency
- **THEN** that step does not start

#### Scenario: Ready step

- **WHEN** every dependency of a step has completed
- **THEN** that step is eligible to start

### Requirement: Concurrent branches

Independent DAG branches MUST execute concurrently.

#### Scenario: Parallel transcript branches

- **WHEN** participant transcript branches do not depend on each other
- **THEN** those branches run simultaneously
- **AND** a merge step waits until those branches have completed

### Requirement: Present DAG mechanisms

DAG scheduling MUST be treated as partial: `sequence`, `parallel`, `depends`, `consumes`, Kahn topological ordering, and `max_parallel` are present, and ready-queue scheduling remains further work.

#### Scenario: Topological order

- **WHEN** a Job is scheduled with the mechanisms present today
- **THEN** `sequence`, `parallel`, `depends`, `consumes`, Kahn ordering, and `max_parallel` are available
- **AND** ready-queue scheduling is not complete

### Requirement: Job dependency sugar

Unification of Job sugar `needs` with `depends` and `consumes` MUST remain further work.

#### Scenario: Target needs field

- **WHEN** a target Job example uses `needs` between steps
- **THEN** that form is not yet the unified replacement for `depends` and `consumes`

### Requirement: Configurable concurrency

The executor MUST support configurable concurrency with the Job option `max_parallel`.

#### Scenario: Parallel limit

- **WHEN** a Job sets `max_parallel`
- **THEN** concurrent work is limited by that option
- **AND** the documented example value is 4

### Requirement: Resource-class leases

The Runtime job worker MUST lease resource classes for a Job from configured capacities before that Job runs, and it MUST release the lease when the Job finishes. There MUST NOT be a separate Resource Manager process. `max_parallel` remains the executor's parallel-batch limit.

#### Scenario: Lease before run

- **WHEN** a queued Job needs resource classes and the lease fits
- **THEN** the job worker leases those classes and the Job runs

#### Scenario: Wait until the lease fits

- **WHEN** the needed classes exceed remaining capacity
- **THEN** the Job waits inside the Runtime job worker until the lease fits

#### Scenario: No separate process

- **WHEN** resource classes are leased
- **THEN** the lease lives inside the Runtime job worker
- **AND** no separate Resource Manager process is started

### Requirement: Preprocess capability

The Job executor MUST bind `use: preprocess` to the `vd-preprocess` filter graph, and ADR 0001 records that binding as done.

#### Scenario: Audio then transcribe

- **WHEN** a Job preprocesses audio before transcription
- **THEN** the flow is audio, then `preprocess`, then prepared audio, then `transcribe`

### Requirement: TimeMap direction

A TimeMap MUST map the processed timeline onto the original timeline.

#### Scenario: Timestamp lookup

- **WHEN** a timeline value is expressed on the processed clock
- **THEN** the TimeMap yields the corresponding original-timeline interval

### Requirement: TimeMap segment shape

A TimeMap artifact MUST use kind TimeMap, `version: 1`, and segments that each pair `processed` start and end with `original` start and end.

#### Scenario: Two segments

- **WHEN** a TimeMap records the documented two-segment example
- **THEN** processed 0–20 maps to original 0–25
- **AND** processed 20–40 maps to original 30–50

### Requirement: Constant speed TimeMap

Constant `speed` MUST be a single TimeMap segment covering the full utterance, with `processed_end` equal to `original_end` divided by the speed factor.

#### Scenario: Uniform speed

- **WHEN** preprocessing is a constant speed change
- **THEN** one segment covers the utterance
- **AND** `processed_end = original_end / factor`

### Requirement: TimeMap when the clock changes

A TimeMap MUST be emitted when a timing filter rewrites the clock. A preprocess that does not rewrite the clock MUST NOT be required to emit a TimeMap.

#### Scenario: Timing filter

- **WHEN** a timing filter such as `speed`, `trim-silence`, `trim`, or `chunk` rewrites the clock
- **THEN** preprocess emits a uniform TimeMap sidecar

#### Scenario: Clock unchanged

- **WHEN** no timing filter rewrites the clock
- **THEN** preprocess does not emit a TimeMap

### Requirement: Capabilities ignore preprocess

A capability MUST operate only on its own input and MUST NOT be told that preprocessing happened.

#### Scenario: Transcript on processed audio

- **WHEN** transcription reads prepared audio
- **THEN** the transcript is on the processed timeline
- **AND** the capability does not apply a TimeMap itself

### Requirement: Canonical remap

The executor MUST remap a timeline artifact from the processed clock to the original clock before registering it as canonical when that artifact depends on a TimeMap.

#### Scenario: Dependent transcript

- **WHEN** a transcript depends on a TimeMap
- **THEN** the executor remaps processed time to original time before canonical registration

### Requirement: First-cut remap scope

The done first cut of executor remap MUST cover segments, words, and SRT after transcribe and diarize.

#### Scenario: Transcribe or diarize output

- **WHEN** transcribe or diarize emits segments, words, or SRT that depend on a TimeMap
- **THEN** the executor remaps those timestamps
- **AND** ADR 0001 records that scope as the done first cut

### Requirement: Timeline artifact kinds

Timestamp-bearing artifacts MUST be the explicit kinds Transcript (segments, words, SRT, and VTT), SpeakerTimeline, Subtitle, Meeting, Chapters, and Bookmarks.

#### Scenario: Kind is explicit

- **WHEN** an artifact contains timestamps
- **THEN** it is one of those timeline kinds

### Requirement: Shared remap

The executor MUST remap timeline artifacts through TimeMap, and capabilities MUST NOT carry their own remap code.

#### Scenario: Diarization subtitles merge chapters

- **WHEN** diarization, subtitles, meeting merge, chapter markers, or a future timeline artifact depend on a TimeMap
- **THEN** the executor applies the same TimeMap remap
- **AND** the capability does not implement a private remap

### Requirement: Meeting planner DAGs

The meeting planner MUST build DAGs of participant branches plus merged diarize into `meeting-merge`, and ADR 0001 records those DAGs as partial.

#### Scenario: Partial planner DAGs

- **WHEN** a meeting Job is planned
- **THEN** the intended shape is participant branches, merged diarize, and `meeting-merge`
- **AND** that planner-DAG work is partial

### Requirement: Meeting merge stub

`use: meeting-merge` MUST remain a stub in `vd-pipeline`, with the real merge later.

#### Scenario: Merge step

- **WHEN** a Job uses `meeting-merge`
- **THEN** the step is the stub
- **AND** the real merge is not claimed as shipped

### Requirement: Postprocess first cut

The postprocess recipe graph MUST be treated as done at first cut, with recipe nodes run by `ExecutionRunner` under the same orchestration model as the executor.

#### Scenario: Pipeline then recipe

- **WHEN** canonical artifacts are derived further
- **THEN** the flow is pipeline DAG, then recipe graph, then execution graph
- **AND** ADR 0001 records the recipe graph as done at first cut

### Requirement: Executor scheduling

The executor MUST own DAG scheduling.

#### Scenario: Scheduler runs the graph

- **WHEN** a Job is executed
- **THEN** DAG scheduling is the executor's responsibility

### Requirement: Executor artifact resolution

The executor MUST own artifact resolution for the capability graph.

#### Scenario: Step inputs

- **WHEN** a capability step needs input artifacts
- **THEN** the executor resolves those artifacts

### Requirement: Executor dependency tracking

The executor MUST own dependency tracking.

#### Scenario: Needs recorded

- **WHEN** steps depend on earlier steps
- **THEN** the executor tracks those dependencies

### Requirement: Executor resource scheduling

The Runtime job worker MUST lease resource classes for Jobs it runs. There MUST NOT be a separate Resource Manager process.

#### Scenario: Worker lease

- **WHEN** the Runtime job worker starts a Job that needs resource classes
- **THEN** it leases those classes inside the worker
- **AND** no separate Resource Manager process is started

### Requirement: Executor TimeMap application

The executor MUST own TimeMap application.

#### Scenario: Remap is executor work

- **WHEN** a TimeMap applies to a timeline artifact
- **THEN** the executor applies it

### Requirement: Executor progress

The executor MUST own progress aggregation.

#### Scenario: Aggregated progress

- **WHEN** capability steps report progress
- **THEN** the executor aggregates that progress

### Requirement: Executor metrics

The executor MUST own metrics.

#### Scenario: Metrics collected

- **WHEN** a Job executes
- **THEN** metrics are the executor's responsibility

### Requirement: Executor registration

The executor MUST own artifact registration.

#### Scenario: Canonical registration

- **WHEN** a step produces an artifact
- **THEN** the executor registers it

### Requirement: Orchestration hidden from capabilities

Capabilities MUST remain unaware of orchestration.

#### Scenario: Domain work only

- **WHEN** a capability runs
- **THEN** it performs domain work
- **AND** it does not schedule the DAG, track foreign dependencies, or register canonical artifacts

### Requirement: Required artifact kinds

The platform MUST recognize the artifact kinds Audio, Transcript, SpeakerTimeline, Meeting, TimeMap, ExecutionPlan, RecipeResult, and DerivedArtifact.

#### Scenario: Audio kind

- **WHEN** an artifact is audio
- **THEN** its kind is Audio

#### Scenario: Transcript kind

- **WHEN** an artifact is a transcript
- **THEN** its kind is Transcript

#### Scenario: Speaker timeline kind

- **WHEN** an artifact is a speaker timeline
- **THEN** its kind is SpeakerTimeline

#### Scenario: Meeting kind

- **WHEN** an artifact is a meeting
- **THEN** its kind is Meeting

#### Scenario: TimeMap kind

- **WHEN** an artifact is a TimeMap
- **THEN** its kind is TimeMap

#### Scenario: Execution plan kind

- **WHEN** an artifact is an execution plan
- **THEN** its kind is ExecutionPlan

#### Scenario: Recipe result kind

- **WHEN** an artifact is a recipe result
- **THEN** its kind is RecipeResult

#### Scenario: Derived artifact kind

- **WHEN** an artifact is derived
- **THEN** its kind is DerivedArtifact

### Requirement: Stable capability interfaces

Capability interfaces MUST stay unchanged while `vd-meeting`, `vd-srv`, desktop UI, MCP, distributed execution, preprocessing chains, multiple timeline transforms, and nested recipe graphs are added.

#### Scenario: New consumer

- **WHEN** one of those consumers is added
- **THEN** capability interfaces stay the same

### Requirement: Runtime API clients

A Runtime API client MUST speak only the stable Runtime API.

#### Scenario: Documented clients

- **WHEN** the client is Desktop, Web, CLI `--via-srv`, REST, or gRPC
- **THEN** it speaks only the Runtime API

### Requirement: Runtime role

`vd-srv` MUST be the Runtime that turns a Domain Request into a Job and then schedules, manages resources, observes, and hosts lifecycle, worker pool, resource classes, queue, event and artifact store, health, transport, API, and scheduling.

#### Scenario: Background Docker or Kubernetes

- **WHEN** work runs in the background, in Docker, or on Kubernetes
- **THEN** `vd-srv` is the Runtime

#### Scenario: Implemented v1

- **WHEN** the Runtime binary is `vd-srv`
- **THEN** README records it as implemented v1
- **AND** its host path is queue, schedule, worker pool, and persist into the shared executor

### Requirement: Executor role

The shared executor in `vd-pipeline` MUST run the capability DAG and apply TimeMap.

#### Scenario: Execution host

- **WHEN** a Job runs
- **THEN** the shared executor executes the capability graph

### Requirement: Capability role

A capability MUST perform domain work, with documented examples `vd-gigaam`, `vd-preprocess`, and `vd-fix-*`.

#### Scenario: Domain tool

- **WHEN** a capability is invoked
- **THEN** it performs that domain work
- **AND** it is not the Runtime and not the executor

### Requirement: Job builders

`vd-pipeline` CLI, `vd-meeting`, Desktop, and HTTP MUST be able to construct a Job. `vd-mcp` MUST NOT construct a Job. It forwards Requests, and planners live in the Runtime.

#### Scenario: Builder produces a Job

- **WHEN** `vd-pipeline` CLI, `vd-meeting`, Desktop, or HTTP submits work
- **THEN** that builder constructs a Job

#### Scenario: Gateway forwards

- **WHEN** work arrives through `vd-mcp`
- **THEN** the gateway forwards the Request
- **AND** a planner in the Runtime builds the Job

### Requirement: Foreground pipeline

`vd-pipeline` MUST remain a Job builder and MUST host the executor for foreground `run` without a Runtime.

#### Scenario: Local run

- **WHEN** `vd-pipeline run` executes in the foreground without `vd-srv`
- **THEN** it may plan and run locally
- **AND** the shared executor still runs the capability DAG

### Requirement: Meeting planner does not execute

The meeting planner MUST plan a MeetingRequest into a Job and MUST NOT execute capability steps.

#### Scenario: Planner emits a Job

- **WHEN** the planner runs
- **THEN** it validates the Meeting Model, plans a capability DAG, and emits a Job
- **AND** it does not execute those steps

### Requirement: Meeting CLI can run locally

The `vd-meeting` CLI MUST be able to run a Job locally in the foreground by planning it and submitting it to the shared executor.

#### Scenario: Local run

- **WHEN** `vd-meeting run` is used without dry-run
- **THEN** it plans the Job and submits that Job to the shared executor in-process

#### Scenario: Dry run

- **WHEN** `vd-meeting plan` or `vd-meeting run --dry-run` is used
- **THEN** it prints the Job and does not execute it

### Requirement: MCP gateway

`vd-mcp` MUST only forward Requests and MUST NOT contain a Planner. Status is implemented (v0).

#### Scenario: Forwarded request

- **WHEN** a client calls the MCP gateway
- **THEN** `vd-mcp` forwards the Request to the Runtime
- **AND** planner implementations stay in the Runtime
- **AND** the gateway does not plan or execute the Job

### Requirement: Unit tool

`vd-unit` MUST remain TBD.

#### Scenario: Unspecified tool

- **WHEN** a client looks up `vd-unit`
- **THEN** README records its status as TBD
- **AND** no role is specified

### Requirement: Capability invocation

The Runtime MUST invoke capabilities through shared libraries where available, with a CLI subprocess fallback, and ADR 0001 records lib-first invoke as the target.

#### Scenario: Library available

- **WHEN** a shared library binder exists for a capability
- **THEN** the Runtime prefers that library

#### Scenario: Subprocess fallback

- **WHEN** a shared library is not available
- **THEN** the Runtime uses a CLI subprocess
- **AND** ADR 0001 records lib-first invoke as the target with subprocess fallback

### Requirement: Thin CLI wrappers

Capability CLI binaries MUST stay thin wrappers around the same `run()` entrypoint the Runtime calls.

#### Scenario: Same entrypoint

- **WHEN** a capability CLI and the Runtime invoke that capability
- **THEN** both call the same `run()` implementation

### Requirement: Process tools are graph builders

Process CLIs MUST be graph builders or executors and MUST NOT be a fixed cleanup pipeline.

#### Scenario: Graph not a fixed chain

- **WHEN** a process CLI runs
- **THEN** it builds or executes a graph
- **AND** it is not a single fixed cleanup sequence

### Requirement: Capability use names

A capability DAG step MUST select its action with `use`, which is an action name and not a binary name.

#### Scenario: Preprocess action

- **WHEN** `use` is `preprocess`
- **THEN** the action prepares media through a filter chain, plus a TimeMap when time changes
- **AND** the implementation is `vd-preprocess`

#### Scenario: Transcribe action

- **WHEN** `use` is `transcribe`
- **THEN** audio or video becomes a transcript, with segments, words, and SRT optional
- **AND** `engine: gigaam` is the default
- **AND** `whisper` is reserved

#### Scenario: Prepare context action

- **WHEN** `use` is `prepare-context`
- **THEN** the action builds project context
- **AND** the implementation is `vd-assets`

#### Scenario: Fix casing action

- **WHEN** `use` is `fix-casing`
- **THEN** the action is presentation
- **AND** the implementation is `vd-fix-casing`

#### Scenario: Fix ASR action

- **WHEN** `use` is `fix-asr`
- **THEN** the action is wording and ASR repair
- **AND** the implementation is `vd-fix-asr`

#### Scenario: Fix terms action

- **WHEN** `use` is `fix-terms`
- **THEN** the action is canonical terminology
- **AND** the implementation is `vd-fix-terms`

#### Scenario: Diarize action

- **WHEN** `use` is `diarize`
- **THEN** the action is a speaker timeline
- **AND** the implementation is `vd-diarize`

#### Scenario: Meeting merge action

- **WHEN** `use` is `meeting-merge`
- **THEN** the action is a Meeting artifact
- **AND** the implementation is a stub in `vd-pipeline`, with the real merge later

#### Scenario: Postprocess action

- **WHEN** `use` is `postprocess`
- **THEN** the action produces derived artifacts through recipe graphs
- **AND** the implementation is `vd-postprocess`

### Requirement: Pipeline ownership

`vd-pipeline` MUST own the shared Job executor, including the capability DAG, the artifact registry, TimeMap application, and progress and report output.

#### Scenario: Executor ownership

- **WHEN** a Job is executed by the platform executor
- **THEN** those concerns belong to `vd-pipeline`

### Requirement: Preprocess ownership

`vd-preprocess` MUST own the filter graph and media providers that produce prepared media and a TimeMap sidecar when time changes.

#### Scenario: Media providers

- **WHEN** media is prepared
- **THEN** `vd-preprocess` owns that filter graph and its providers

### Requirement: Assets ownership

`vd-assets` MUST own the project knowledge pack under `.voxdecoder/`.

#### Scenario: Knowledge pack

- **WHEN** project context is prepared
- **THEN** `vd-assets` writes that pack under `.voxdecoder/`

### Requirement: Diarize ownership

`vd-diarize` MUST own turning one audio input into an anonymous speaker timeline.

#### Scenario: One audio input

- **WHEN** diarization runs
- **THEN** one audio input becomes an anonymous speaker timeline

### Requirement: Postprocess ownership

`vd-postprocess` MUST own the recipe graph and `ExecutionRunner` that produce derived artifacts.

#### Scenario: Recipe execution

- **WHEN** derived artifacts are produced
- **THEN** `vd-postprocess` owns the recipe graph and `ExecutionRunner`

### Requirement: One image per process role

One Dockerfile MUST define images by process role: `voxdecoder/runtime` with tools and ENTRYPOINT `vd-srv serve` whose TCP listen is in CMD and overridable, and `voxdecoder/mcp` as an optional Transport client with no GPU.

#### Scenario: Runtime image entry

- **WHEN** the runtime image starts
- **THEN** ENTRYPOINT is `vd-srv serve`
- **AND** TCP listen stays in CMD and can be overridden

#### Scenario: MCP image

- **WHEN** the mcp image is used
- **THEN** it is an MCP Transport client only
- **AND** it is optional and has no GPU

#### Scenario: Section 15 status

- **WHEN** ADR 0001 records container status
- **THEN** that status is docs plus Dockerfile for `runtime` and `mcp`, including HEALTHCHECK and the `/data` and `/models` layout

### Requirement: Desktop has no container

Desktop MUST NOT use a production container and MUST reach the Runtime through a local Unix domain socket or named pipe.

#### Scenario: Local desktop attach

- **WHEN** Desktop talks to a local Runtime
- **THEN** it uses a Unix domain socket or a named pipe
- **AND** there is no Desktop container

### Requirement: Default project directory

The default project assets directory MUST be `.voxdecoder/`, containing `md/` and `terms.yml`.

#### Scenario: Default layout

- **WHEN** no project directory override is set
- **THEN** assets live in `.voxdecoder/md` and `.voxdecoder/terms.yml`

### Requirement: Project directory override

The project assets directory MUST be overridable by `$VD_PROJECT_DIR` or by `VD_PROJECT_DIR=` in `.voxdecoder/env` or `.env`.

#### Scenario: Environment variable

- **WHEN** `$VD_PROJECT_DIR` is set
- **THEN** that path is the project assets directory

#### Scenario: Env file

- **WHEN** `VD_PROJECT_DIR=` is set in `.voxdecoder/env` or `.env`
- **THEN** that value overrides the default project assets directory

### Requirement: Shared artifact library

`vd-artifact` MUST own artifact load, walk, and write, TimeMap and timeline remap, shared types, and platform paths.

#### Scenario: Timeline remap helper

- **WHEN** a tool loads, walks, writes, or remaps an artifact timeline
- **THEN** that behavior is the `vd-artifact` contract

### Requirement: Shared output flags

`vd-output` MUST own `-o`, `-d`, `--in-place`, `--overwrite`, and caller naming.

#### Scenario: Output selection

- **WHEN** a CLI selects an output path, a directory, in-place write, or overwrite
- **THEN** those flags follow the shared `vd-output` contract
- **AND** the caller supplies the name

### Requirement: Shared progress events

`vd-progress` MUST emit stderr progress events `start`, `phase`, `done`, and `error`.

#### Scenario: Start event

- **WHEN** progress starts
- **THEN** stderr receives `start`

#### Scenario: Phase event

- **WHEN** progress changes phase
- **THEN** stderr receives `phase`

#### Scenario: Done event

- **WHEN** progress completes
- **THEN** stderr receives `done`

#### Scenario: Error event

- **WHEN** progress fails
- **THEN** stderr receives `error`

### Requirement: Unified model status

The unified artifact model and its kinds MUST be the platform contract recorded by ADR 0001, whose implementation-table status for that model is this ADR.

#### Scenario: Documented model

- **WHEN** ADR 0001 records section 14 status
- **THEN** the status is this ADR for the docs and the artifact kinds
