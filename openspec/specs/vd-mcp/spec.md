# vd-mcp

## Purpose

Behavioral contract for the VoxDecoder MCP gateway (`vd-mcp`): tool forwarding into the Runtime API, doctors, transport, config, and the bundle boundary. Status is implemented (v0), matching the product README and ADR 0005. The gateway forwards Runtime requests. It does not plan or execute Jobs. Sources: `src/cli/manage/vd-mcp/cli.md`; `src/cli/manage/vd-mcp/README.md`; MCP-gateway parts of `docs/adr/0005-mcp-bundle-and-skill-distribution.md`.

## Requirements

### Requirement: Translate MCP invocations

`vd-mcp` SHALL translate MCP tool invocations into Runtime API requests.

#### Scenario: Forward a tool call

- **WHEN** an MCP host invokes a gateway tool
- **THEN** the gateway sends the corresponding Runtime API request

### Requirement: Never plans jobs

`vd-mcp` MUST NOT plan Jobs.

#### Scenario: Planning stays in the Runtime

- **WHEN** a Domain Request or Job is submitted through the gateway
- **THEN** planning is performed by the Runtime Planning API and not by code inside `vd-mcp`

### Requirement: Never executes jobs

`vd-mcp` MUST NOT execute Jobs or capability binaries.

#### Scenario: Execution stays in the Runtime

- **WHEN** a Job runs
- **THEN** execution is performed by the Runtime Executor and capabilities, not by the gateway

### Requirement: Never accesses capabilities directly

`vd-mcp` MUST NOT access capabilities directly.

#### Scenario: No direct capability calls

- **WHEN** work needs preprocess, transcribe, diarize, meeting, postprocess, or another capability
- **THEN** the gateway reaches that work only through the Runtime API

### Requirement: Sole dependency is the Runtime API

`vd-mcp` SHALL depend only on the Runtime API exposed by `vd-srv`.

#### Scenario: No other gateway dependency

- **WHEN** the gateway is built or operated
- **THEN** its only dependency is that Runtime API

### Requirement: Never depends on CLI binaries as an API

`vd-mcp` MUST NOT depend on CLI binaries as an API.

#### Scenario: CLI is not the gateway API

- **WHEN** the gateway serves MCP tools
- **THEN** it does not use CLI binaries as its API

### Requirement: Equal clients share one Runtime API

Every frontend in VoxDecoder (MCP, Desktop, CLI, REST, Web) SHALL communicate with the Runtime through exactly the same Runtime API.

#### Scenario: Same contract for every frontend

- **WHEN** MCP, Desktop, CLI, REST, or Web calls the Runtime
- **THEN** it uses that same Runtime API

### Requirement: No privileged frontend access

No frontend SHALL have privileged access to internal Runtime components.

#### Scenario: Gateway is not privileged

- **WHEN** `vd-mcp` calls the Runtime
- **THEN** it has no privileged access to internal Runtime components

### Requirement: Supported install hosts

The supported MCP install hosts SHALL be the union of hosts the docs name as install targets: Claude Desktop, Cursor, VS Code, OpenCode, Crush, Gemini CLI, and ChatGPT Desktop.

#### Scenario: Install host set

- **WHEN** `vdctl` installs or updates an MCP Bundle into an AI application
- **THEN** the supported hosts are Claude Desktop, Cursor, VS Code, OpenCode, Crush, Gemini CLI, and ChatGPT Desktop

### Requirement: Gateway is a Runtime client only

`vd-mcp` SHALL be a Runtime Client only between the MCP host and `vd-srv`.

#### Scenario: MCP host path

- **WHEN** an MCP host connects
- **THEN** the path is MCP host, then `vd-mcp` as Runtime Client only, then `vd-srv`

### Requirement: Runtime hosts planning execution and operator

`vd-srv` SHALL host the Planning API, the Execution API, and the Operator API, then the Executor.

#### Scenario: Runtime internals behind the API

- **WHEN** a request passes the Runtime API
- **THEN** `vd-srv` applies Planning, Execution, and Operator, and the Executor runs the Job through Planner, Job, Scheduler, Executor, and Capabilities

### Requirement: No planner inside the gateway

There SHALL be no Planner inside `vd-mcp`.

#### Scenario: MCP tool path

- **WHEN** an MCP tool is invoked
- **THEN** the path is MCP Tool, Request, Runtime Client, Runtime API, Planner inside the Runtime, Job, Scheduler, Executor, and Capabilities

### Requirement: Gateway forwards requests only

`vd-mcp` SHALL only forward Requests and Execution or Operator calls.

#### Scenario: Forwarding does not embed planners

- **WHEN** the gateway accepts a Domain Request or an Execution or Operator call
- **THEN** it forwards that call and does not embed a planner

### Requirement: Four-layer public contract

Clients (Desktop, CLI, MCP, REST, Web) SHALL cross a stable public Runtime API into `vd-srv` (Planning, Execution, Operator, Scheduler, Executor, with resource-class leases inside the job worker) and only then into capabilities.

#### Scenario: Capability layer

- **WHEN** the Runtime executes a Job
- **THEN** capabilities include preprocess, transcribe, diarize, meeting, postprocess, and further capabilities the README marks with an ellipsis

### Requirement: Clients depend only on the public API

Gateways, Desktop applications, CLI frontends, and future services MUST depend only on the Runtime API.

#### Scenario: Internal evolution

- **WHEN** capability implementations, Executors, or internal planners change
- **THEN** clients are unaffected unless the Runtime API itself changes

### Requirement: Runtime API is the public contract

The Runtime API MUST be the public contract between clients and the Runtime, with `vd-mcp` as one of its clients.

#### Scenario: Gateway is one client

- **WHEN** MCP traffic arrives
- **THEN** `vd-mcp` acts as a client of that public contract

### Requirement: Planning API accepts domain requests

The Planning API MUST accept Domain Requests so the Runtime can plan them into Jobs, with optional execution.

#### Scenario: Plan then optional execute

- **WHEN** a Domain Request is accepted
- **THEN** the Runtime plans a Job and may execute it as part of that Planning API flow

### Requirement: Domain request types

The Planning API SHALL accept `AudioRequest` and `MeetingRequest`.

#### Scenario: Named domain requests

- **WHEN** planning input is a Domain Request
- **THEN** the documented types are `AudioRequest` and `MeetingRequest`

### Requirement: Future domain request names

The product README SHALL name future Domain Requests `VideoRequest` and `PodcastRequest`.

#### Scenario: README future requests

- **WHEN** the README lists Domain Requests beyond audio and meeting
- **THEN** it names `VideoRequest` and `PodcastRequest`

### Requirement: Execution API current operations

The Execution API SHALL run and control Jobs with `submit`, `cancel`, `get`, `list`, and `subscribe`.

#### Scenario: Subscribe is an API operation

- **WHEN** the Execution API surface is read
- **THEN** `subscribe` is included, and the MCP tool tables do not list a `subscribe` tool

### Requirement: Future execution operations

`pause`, `resume`, `retry`, and `clone` MUST remain future Execution API operations on the same surface and are not MCP-specific.

#### Scenario: Not current MCP tools

- **WHEN** the current MCP tool tables are read
- **THEN** `pause`, `resume`, `retry`, and `clone` are absent and are documented as future Execution API operations

### Requirement: Operator API operations

The Operator API SHALL provide `health`, Runtime `doctor`, and `server_info` / discovery.

#### Scenario: Operator trio

- **WHEN** a client needs health, Runtime diagnosis, or discovery
- **THEN** it uses the Operator API operations `health`, `doctor`, and `server_info`

### Requirement: Illustrative wire method names

cli.md SHALL document illustrative wire methods `submit`, `cancel`, `subscribe`, `artifacts`, `health`, `doctor`, and `info`.

#### Scenario: Wire names beside tool names

- **WHEN** illustrative wire methods are compared with the MCP tool table
- **THEN** the wire list uses `artifacts` and `info` while the tool table uses `list_artifacts` and `server_info`

### Requirement: Documented MCP tool set

The documented MCP tool set SHALL be `process_audio`, `process_meeting`, `classify_meeting_inputs`, `submit_job`, `get_job`, `cancel_job`, `list_jobs`, `list_artifacts`, `health`, `doctor`, and `server_info`.

#### Scenario: Tool set

- **WHEN** the gateway tool registry is read
- **THEN** it lists that eleven-tool set, and each tool forwards a Runtime request

### Requirement: process_audio tool

`process_audio` SHALL accept an `AudioRequest` that the Runtime resolves into a Job.

#### Scenario: Audio domain request

- **WHEN** an MCP client calls `process_audio`
- **THEN** the gateway forwards an `AudioRequest` and the Runtime resolves it into a Job

### Requirement: process_meeting tool

`process_meeting` SHALL accept a `MeetingRequest` that the Runtime resolves into a Job.

#### Scenario: Meeting domain request

- **WHEN** an MCP client calls `process_meeting`
- **THEN** the gateway forwards a `MeetingRequest` and the Runtime resolves it into a Job

### Requirement: classify_meeting_inputs tool

`classify_meeting_inputs` SHALL forward candidate paths to the Runtime. The gateway MUST NOT classify those paths itself.

#### Scenario: Forward classification

- **WHEN** an MCP client calls `classify_meeting_inputs`
- **THEN** the gateway forwards the request to the Runtime and does not plan or execute a Job

### Requirement: Execute true plans and runs

The default `execute: true` MUST plan and execute the Job.

#### Scenario: Default and explicit true

- **WHEN** `execute` is omitted or set to true on `process_audio` or `process_meeting`
- **THEN** the Runtime plans the Domain Request and executes the Job

### Requirement: Execute false plans only

`execute: false` SHALL plan only and return the Job without running it.

#### Scenario: Plan only

- **WHEN** `execute` is false
- **THEN** the Runtime returns the planned Job and does not run it

### Requirement: Run false alias

`run: false` SHALL be an alias of `execute: false`.

#### Scenario: Alias

- **WHEN** a Domain Request sets `run: false`
- **THEN** it selects plan only, the same as `execute: false`

### Requirement: submit_job tool

`submit_job` SHALL submit a full Job.

#### Scenario: Already planned job

- **WHEN** an MCP client calls `submit_job`
- **THEN** the gateway submits that full Job to the Execution API

### Requirement: get_job tool

`get_job` SHALL return state, current node, progress, timings, and outputs.

#### Scenario: Job snapshot

- **WHEN** an MCP client calls `get_job`
- **THEN** the gateway returns state, current node, progress, timings, and outputs from the Execution API

### Requirement: cancel_job tool

`cancel_job` MUST cancel execution by JobId.

#### Scenario: Cancel by id

- **WHEN** an MCP client calls `cancel_job`
- **THEN** the gateway cancels that Job's execution by JobId

### Requirement: list_jobs tool

`list_jobs` SHALL list recent Jobs.

#### Scenario: Recent jobs

- **WHEN** an MCP client calls `list_jobs`
- **THEN** the gateway returns recent Jobs from the Execution API

### Requirement: list_artifacts tool

`list_artifacts` SHALL list artifacts for a Job.

#### Scenario: Artifacts for one job

- **WHEN** an MCP client calls `list_artifacts` for a Job
- **THEN** the gateway returns that Job's artifacts

### Requirement: health tool

`health` SHALL report Runtime health.

#### Scenario: Health

- **WHEN** an MCP client calls `health`
- **THEN** the gateway returns Runtime health from the Operator API

### Requirement: doctor tool is Runtime Doctor

The MCP tool `doctor` SHALL be the Runtime Doctor, distinct from Gateway Doctor.

#### Scenario: Runtime checks

- **WHEN** an MCP client calls `doctor`
- **THEN** it runs the Runtime Doctor (GPU, models, runners, CUDA/Metal, and resource classes), not `vd-mcp doctor`

### Requirement: server_info tool

`server_info` SHALL provide discovery for LLMs and Desktop UI.

#### Scenario: Discovery document

- **WHEN** an MCP client calls `server_info`
- **THEN** the document includes `runtime.version`, `runtime.api_version`, `runtime.transport`, `planners` (at least `audio` and `meeting`), `capabilities`, `models`, `runners`, and `resource_classes`

### Requirement: Process mode serve

`vd-mcp serve` SHALL run the MCP server for an IDE or Claude Desktop.

#### Scenario: Serve command

- **WHEN** the operator runs `vd-mcp serve`
- **THEN** the process serves MCP for an IDE or Claude Desktop

### Requirement: Process mode info

`vd-mcp info` SHALL report the connected Runtime, transport, versions, and latency.

#### Scenario: Info command

- **WHEN** the operator runs `vd-mcp info`
- **THEN** the gateway reports connected Runtime, transport, versions, and latency

### Requirement: Process mode ping

`vd-mcp ping` MUST check Runtime reachability without creating a Job.

#### Scenario: Ping creates no job

- **WHEN** the operator runs `vd-mcp ping`
- **THEN** the gateway checks reachability and does not create a Job

### Requirement: Process mode gateway doctor

`vd-mcp doctor` SHALL run Gateway Doctor for link, protocol, and compatibility.

#### Scenario: Doctor command

- **WHEN** the operator runs `vd-mcp doctor`
- **THEN** Gateway Doctor runs and is not the Runtime Doctor tool

### Requirement: Process mode config

`vd-mcp config` SHALL manage gateway defaults.

#### Scenario: Config subcommand

- **WHEN** the operator runs `vd-mcp config`
- **THEN** it manages gateway defaults

### Requirement: Bare invocation may insert serve

Bare `vd-mcp`, when launched as an MCP server, SHALL be permitted to insert `serve`.

#### Scenario: Insert serve

- **WHEN** bare `vd-mcp` is launched as an MCP server
- **THEN** it may insert the `serve` subcommand

### Requirement: Serve transport flag

`vd-mcp serve --transport` SHALL accept `auto`, `uds`, `pipe`, and `tcp`, with default `auto` or the environment value.

#### Scenario: Transport values

- **WHEN** `--transport` is omitted
- **THEN** the default is `auto` or the environment value, and the accepted values remain `auto`, `uds`, `pipe`, and `tcp`

### Requirement: Serve tcp flag

`vd-mcp serve --tcp` MUST set the Runtime TCP endpoint, defaulting to `VD_TCP`.

#### Scenario: Documented TCP example

- **WHEN** the operator runs `vd-mcp serve --transport tcp --tcp 127.0.0.1:7701`
- **THEN** the gateway uses that TCP endpoint, and the documented environment example remains `VD_TCP=runtime:7701`

### Requirement: Serve socket flag

`vd-mcp serve --socket` MUST set the Runtime UDS path, defaulting to `VD_SOCKET`.

#### Scenario: Documented UDS example

- **WHEN** the operator runs `vd-mcp serve --transport uds --socket /tmp/vd-srv.sock`
- **THEN** the gateway uses that socket, and the documented environment example remains `VD_SOCKET=/tmp/vd.sock`

### Requirement: Serve config flag

`vd-mcp serve --config` MUST select the gateway config file, defaulting to the platform path.

#### Scenario: Config path argument

- **WHEN** `--config` is omitted on `vd-mcp serve`
- **THEN** the gateway uses the platform config path

### Requirement: Transport environment variables

The gateway SHALL honor `VD_TRANSPORT`, `VD_TCP`, and `VD_SOCKET`.

#### Scenario: TCP and UDS environment examples

- **WHEN** `VD_TRANSPORT=tcp` and `VD_TCP=runtime:7701`, or `VD_TRANSPORT=uds` and `VD_SOCKET=/tmp/vd.sock`
- **THEN** those variables select the documented transport endpoints

### Requirement: MCP config environment variable

cli.md SHALL document `VD_MCP_CONFIG` as the gateway config file path.

#### Scenario: Config file override

- **WHEN** `VD_MCP_CONFIG` points at a config file
- **THEN** that path is the documented gateway config location from the CLI surface

### Requirement: Typical transport by context

Desktop SHALL typically use a Unix Domain Socket, Windows a Named Pipe, and containers or Kubernetes TCP.

#### Scenario: Context table

- **WHEN** the README transport table is applied
- **THEN** Desktop uses a Unix Domain Socket, Windows a Named Pipe, and containers or k8s use TCP

### Requirement: Domain request versus job

A Domain Request (`AudioRequest`, `MeetingRequest`, and further requests marked by ellipsis) MUST be planned by the Runtime Planning API, while a full Job document is already planned when the Execution API runs it.

#### Scenario: Who plans

- **WHEN** the input is an `AudioRequest` or `MeetingRequest`
- **THEN** the Runtime Planning API plans it

#### Scenario: Job already planned

- **WHEN** the input is a full Job document
- **THEN** the Execution API runs that already planned Job

### Requirement: Shared InputSource kinds

`InputSource` SHALL be the shared type with exactly one of `path`, `uri`, `url`, `artifact`, or `blob` for MCP, Desktop, CLI, REST, and Web.

#### Scenario: Documented kinds

- **WHEN** a client supplies media input
- **THEN** the field is `path`, `uri`, `url`, `artifact`, or `blob`, including the example `audio.path: /work/meeting.wav`

### Requirement: MCP progress events

The gateway SHALL stream these Runtime events as MCP progress: `JobQueued`, `JobStarted`, `NodeQueued`, `NodeStarted`, `NodePhaseChanged`, `NodeProgress`, `ArtifactProduced`, `ArtifactConsumed`, `NodeCompleted`, `JobCompleted`, `JobFailed`, and `JobCancelled`.

#### Scenario: Event meanings

- **WHEN** each event is reported
- **THEN** the meanings are `JobQueued` Accepted, `JobStarted` Execution began, `NodeQueued` Node waiting, `NodeStarted` Node running, `NodePhaseChanged` phase label (load / read / infer / save / …), `NodeProgress` numeric or structured progress, `ArtifactProduced` Artifact registered, `ArtifactConsumed` downstream node consumed an artifact (DAG trace), `NodeCompleted` Node OK, `JobCompleted` Success, `JobFailed` Failure, and `JobCancelled` Cancelled

### Requirement: Artifact DAG trace example

The documented artifact trace SHALL be `ArtifactProduced` (transcript), then `ArtifactConsumed` (meeting-merge), then `ArtifactProduced` (meeting).

#### Scenario: Meeting merge trace

- **WHEN** a transcript artifact is consumed by meeting-merge
- **THEN** the trace is transcript produced, meeting-merge consumed, meeting produced

### Requirement: Gateway owns protocol surface

`vd-mcp` SHALL own the MCP protocol, tool definitions as thin wrappers over the Planning, Execution, and Operator APIs, request validation and shaping for MCP, authentication if needed, the Runtime API client transport, response formatting, streaming Runtime events as MCP progress, and Gateway Doctor (`vd-mcp doctor`).

#### Scenario: Owned responsibilities

- **WHEN** gateway responsibilities are divided from `vd-srv`
- **THEN** the gateway keeps that protocol, shaping, auth-if-needed, transport client, formatting, progress streaming, and Gateway Doctor set

### Requirement: Runtime owns state and execution

Everything that plans, schedules, executes, or stores state SHALL belong to `vd-srv`.

#### Scenario: Stores stay in the Runtime

- **WHEN** Job, Event, or Artifact state is stored
- **THEN** `vd-srv` owns it

### Requirement: Never schedules or manages resources

`vd-mcp` MUST NOT schedule work or manage resources.

#### Scenario: No scheduler in the gateway

- **WHEN** work is scheduled or resources are managed
- **THEN** that work is not done by `vd-mcp`

### Requirement: Never owns stores

`vd-mcp` MUST NOT own Job, Event, or Artifact stores.

#### Scenario: No gateway stores

- **WHEN** jobs, events, or artifacts are persisted
- **THEN** the gateway does not own those stores

### Requirement: Gateway is stateless

`vd-mcp` MUST be stateless, with durable state in `vd-srv` and many gateways allowed to share one Runtime.

#### Scenario: Shared runtime

- **WHEN** more than one gateway is connected
- **THEN** each gateway is stateless and they may share one `vd-srv`

### Requirement: Runtime API error mapping

A Runtime API error SHALL become an MCP tool error.

#### Scenario: Error passthrough

- **WHEN** the Runtime API returns an error
- **THEN** the gateway surfaces it as an MCP tool error

### Requirement: Gateway doctor checks

`vd-mcp doctor` SHALL check transport, protocol / `api_version`, compatibility, authentication, and latency / reachability.

#### Scenario: Five gateway checks

- **WHEN** Gateway Doctor runs
- **THEN** it checks transport, protocol / `api_version`, compatibility, authentication, and latency / reachability

### Requirement: Runtime doctor checks

Runtime Doctor SHALL check GPU, models, runners, CUDA / Metal, and resource classes.

#### Scenario: Five runtime checks

- **WHEN** the `doctor` tool or the Runtime API equivalent runs
- **THEN** it checks GPU, models, runners, CUDA / Metal, and resource classes

### Requirement: Do not conflate doctors

Gateway Doctor and Runtime Doctor MUST NOT be conflated.

#### Scenario: Separate commands

- **WHEN** an operator needs link or protocol checks versus GPU or model checks
- **THEN** link, protocol, compatibility, authentication, and reachability use `vd-mcp doctor`, and GPU, models, runners, CUDA/Metal, and resource classes use the `doctor` tool

### Requirement: Config get set and path

`vd-mcp config get`, `vd-mcp config set`, and `vd-mcp config path` SHALL be the documented config commands.

#### Scenario: Transport get and set

- **WHEN** the operator runs `vd-mcp config get transport`, `vd-mcp config set transport tcp`, or `vd-mcp config path`
- **THEN** those commands read a setting, write a setting, and print the config path respectively

### Requirement: Config priority

Gateway setting resolution SHALL follow priority CLI, then env, then config file, then default.

#### Scenario: CLI wins

- **WHEN** a CLI flag, an environment variable, a config file, and a default all set the same setting
- **THEN** the CLI value wins, then env, then the config file, then the default

### Requirement: Optional image without GPU

The optional image `voxdecoder/mcp` SHALL NOT require a GPU.

#### Scenario: Image name

- **WHEN** the gateway is packaged as a container
- **THEN** the image name is `voxdecoder/mcp` and it does not use a GPU

### Requirement: Docker build target

The README SHALL document building that image with `docker build --target mcp`.

#### Scenario: Build target

- **WHEN** the image is built as the README describes
- **THEN** the command is `docker build --target mcp`

### Requirement: API compatibility boundary

New Runtime capabilities, new planners, new transports, and new Executors MUST NOT require Gateway changes unless the Runtime API changes.

#### Scenario: API-only coupling

- **WHEN** the Runtime adds a capability, planner, transport, or Executor without changing the Runtime API
- **THEN** the gateway does not require a change

### Requirement: New planners appear in server_info

New planners such as `video` and `podcast` SHALL appear in the Runtime and in `server_info.planners` without a Gateway redesign.

#### Scenario: Planner discovery

- **WHEN** the Runtime adds a planner and the Runtime API is unchanged
- **THEN** that planner shows up in `server_info.planners` and the gateway is not redesigned

### Requirement: Transport swap without MCP logic changes

Switching between UDS and TCP MUST NOT require MCP logic changes.

#### Scenario: UDS and TCP

- **WHEN** the Runtime transport changes between UDS and TCP
- **THEN** MCP logic stays unchanged

### Requirement: Interchangeable clients

Desktop, Web, CLI, MCP, and REST SHALL stay interchangeable clients.

#### Scenario: Same client role

- **WHEN** any of those frontends is used
- **THEN** it remains an interchangeable client of the Runtime API

### Requirement: Distributed runtimes need no gateway redesign

Distributed Runtimes SHALL NOT require a gateway redesign.

#### Scenario: Distribution

- **WHEN** the Runtime is distributed
- **THEN** the gateway does not need a redesign

### Requirement: vd-mcp is only the Runtime Gateway

ADR 0005 SHALL keep `vd-mcp` as only the Runtime Gateway, `vd-srv` as the Runtime, and `vdctl` as the owner of AI-application integration.

#### Scenario: Three roles

- **WHEN** install, gateway, and runtime duties are separated
- **THEN** `vdctl` installs MCP Bundles and Skills and verifies and updates them, `vd-mcp` is only the Runtime Gateway, and `vd-srv` is the Runtime

### Requirement: Gateway owns protocol and API client

`vd-mcp` SHALL own the MCP protocol and the Runtime API client.

#### Scenario: Owned pair

- **WHEN** ADR 0005's component table is applied
- **THEN** `vd-mcp` owns the MCP protocol and the Runtime API client

### Requirement: Gateway never installs itself

`vd-mcp` MUST NOT install itself.

#### Scenario: Install is vdctl

- **WHEN** the gateway or bundle is installed into an AI application
- **THEN** `vd-mcp` does not perform that install

### Requirement: Gateway never discovers skills

`vd-mcp` MUST NOT discover Skills.

#### Scenario: Skill discovery

- **WHEN** Skills are discovered or synchronized
- **THEN** `vd-mcp` does not discover them

### Requirement: Gateway never edits app config

`vd-mcp` MUST NOT edit AI-application configuration.

#### Scenario: Config edits

- **WHEN** an AI application's MCP configuration is written
- **THEN** `vd-mcp` does not edit it

### Requirement: Users never hand-edit MCP configuration

Users MUST NOT edit MCP configuration manually.

#### Scenario: Install and update write config

- **WHEN** MCP configuration is installed or updated
- **THEN** the user does not edit it by hand; `vdctl install` and `vdctl update` refresh binaries, Runtime, Skills, and the Bundle

### Requirement: Bundle is not the gateway

The MCP Bundle MUST be the installation package that points the AI client at `vd-mcp`, not the Runtime and not the Gateway.

#### Scenario: Bundle points at the gateway

- **WHEN** an AI client receives `voxdecoder.mcpb`
- **THEN** the bundle only points that client at `vd-mcp` and contains neither Runtime logic nor the Gateway itself

### Requirement: Bundle build path

`vdctl mcp build` SHALL produce `$VD_HOME/bundles/voxdecoder.mcpb` from `packaging/mcp/` (`manifest.json` and optional `icon.png`).

#### Scenario: Source and output

- **WHEN** the bundle is built
- **THEN** inputs are `packaging/mcp/manifest.json` and optional `icon.png`, and the output is `$VD_HOME/bundles/voxdecoder.mcpb`

### Requirement: Skills stay out of the bundle

Skills MUST NOT be Bundle contents.

#### Scenario: Separate skill tree

- **WHEN** the bundle is built
- **THEN** Skills remain platform assets under `$VD_HOME/skills/` (`vd-audio/`, `vd-meeting/`) and are not embedded in `voxdecoder.mcpb`

### Requirement: Gateway independent from installation

The Gateway SHALL be independent from installation.

#### Scenario: Install does not change gateway role

- **WHEN** `vdctl` installs or updates the bundle
- **THEN** the gateway remains only the Runtime Gateway and does not become the installer

### Requirement: Optional gateway process commands

`vdctl mcp start`, `vdctl mcp stop`, and `vdctl mcp restart` SHALL be the optional gateway process commands.

#### Scenario: Process lifecycle

- **WHEN** an operator starts, stops, or restarts the gateway process through `vdctl`
- **THEN** the commands are `vdctl mcp start`, `vdctl mcp stop`, and `vdctl mcp restart`

### Requirement: Verify gateway launch and runtime reachability

`vdctl mcp verify` SHALL check that the Bundle is present, the Gateway launches, and the Runtime is reachable.

#### Scenario: Gateway-related verify checks

- **WHEN** `vdctl mcp verify` runs
- **THEN** it checks Bundle present, Gateway launches, and Runtime reachable, along with the ADR's other checks that Skills are synchronized and applications are updated or MCP is registered

### Requirement: Runtime independent from AI applications

The Runtime SHALL be independent from AI applications.

#### Scenario: AI apps are not the Runtime

- **WHEN** Claude, Cursor, or another AI application is installed or removed
- **THEN** the Runtime remains independent of those applications

### Requirement: vd-srv never owns AI applications

`vd-srv` MUST NOT own AI applications.

#### Scenario: Runtime component boundary

- **WHEN** ADR 0005 assigns component ownership
- **THEN** `vd-srv` owns planning, scheduling, execution, artifacts, and events, and never owns AI applications

### Requirement: Installer adapters are not the gateway

`vdctl` MUST own the Bundle Builder and one installer adapter per AI application, not `vd-mcp`.

#### Scenario: Adapter knowledge limit

- **WHEN** an adapter is added for Claude, Cursor, ChatGPT, VS Code, OpenCode, Crush, Gemini CLI, or a further application
- **THEN** the adapter knows install location, Bundle or MCP registration, and verification, and nothing else, and a new application needs only a new adapter entry
