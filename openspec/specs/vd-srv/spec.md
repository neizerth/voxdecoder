# vd-srv

## Purpose

`vd-srv` is the VoxDecoder Runtime: it accepts Jobs, schedules work, limits resources, persists state, and exposes progress through the shared Executor. The Runtime API is the public contract. Clients depend on that API. This spec encodes the named sources only. Image-build commands in `docs/runtime.md` are omitted. Container process behavior from that note is included.

Status lines, quoted:

- `src/cli/manage/vd-srv/cli.md`: "Status: implemented (v1)."
- `src/cli/manage/vd-srv/README.md`: "Status: implemented (v1)."
- `src/cli/manage/vd-srv/TRANSPORT.md`: "Status: implemented (control plane)." Windows transport is TCP `127.0.0.1:7701`. Named Pipe is not shipped.
- `docs/runtime.md`: "Status: living note"
- `docs/adr/0006-http-transport-for-runtime-api.md`: "Status: Accepted"
- `docs/adr/0007-runtime-api-transports.md`: "Status: Accepted"
- `docs/adr/0015-http-job-artifacts-endpoint.md`: "Status: Implemented — `GET /jobs/{id}/artifacts` forwards to `artifact.list`, documented in OpenAPI"

Current contract:

- A Runtime worker runs one whole Job (`run_job`). The Executor inside that Job schedules nodes. Per-node worker dispatch is not shipped.
- Resource-class leases exist on that job run. There is no separate Resource Manager process.
- Windows transport today is TCP `127.0.0.1:7701`. Named Pipe is not shipped.
- HTTP REST, SSE, and OpenAPI exist and are off by default. A WebSocket bridge is not shipped.
- The artifact JSON field is `kind`.
- `GET /jobs/{id}/artifacts` is shipped.
- Retention defaults are artifacts `30d`, logs `14d`, and events forever.
- Shipped event kinds are `JobQueued`, `JobStarted`, `JobWaitingResources`, `NodeStarted`, `NodeCompleted`, `NodeFailed`, `ArtifactProduced`, `JobFinished`, `JobCompleted`, `JobFailed`, and `JobCancelled`.

Host `--tcp` defaults off. The documented combined example uses `--tcp 127.0.0.1:7700` with HTTP `127.0.0.1:7701` and gRPC `127.0.0.1:7702`. Container default CMD is `--transport tcp --tcp 0.0.0.0:7701 --data-dir /data/srv`. HTTP, when enabled, binds `127.0.0.1:7701`. On Windows, auto transport is TCP `127.0.0.1:7701`.

Sources:

- `src/cli/manage/vd-srv/cli.md`
- `src/cli/manage/vd-srv/README.md`
- `src/cli/manage/vd-srv/TRANSPORT.md`
- `docs/runtime.md`
- `docs/adr/0006-http-transport-for-runtime-api.md`
- `docs/adr/0007-runtime-api-transports.md`
- `docs/adr/0015-http-job-artifacts-endpoint.md`

## Requirements

### Requirement: Runtime execution engine
`vd-srv` MUST be the Runtime that accepts Jobs, schedules DAG nodes, limits resources, persists state, and exposes progress through the shared Executor.

#### Scenario: Core rule
- **WHEN** work runs in durable mode
- **THEN** `vd-srv` accepts the Job, schedules it, limits resources, persists state, and exposes progress
- **AND** it is not another pipeline implementation

### Requirement: Single shared Executor
A Runtime worker MUST run one whole Job through `run_job`, leaving node scheduling to the Executor inside that Job, with no per-node worker dispatch.

#### Scenario: One job per worker
- **WHEN** a Job runs
- **THEN** one worker runs that whole Job through `run_job`
- **AND** the Executor inside the Job schedules its nodes

### Requirement: Runtime API is the public contract
Desktop, Web UI, CLI, REST, gRPC, and `vd-mcp` MUST depend only on the Runtime API.

#### Scenario: Clients
- **WHEN** a frontend submits, cancels, or observes work
- **THEN** it uses the Runtime API
- **AND** planners and capabilities may change behind that API

#### Scenario: MCP forwards requests
- **WHEN** `vd-mcp` handles a Request
- **THEN** it forwards the Request and does not host Planners

### Requirement: Runtime role table
The runtime.md role table MUST assign the platform CLI, Runtime API clients, the Runtime, the Executor, and capabilities the jobs that table states.

#### Scenario: Platform CLI
- **WHEN** `vdctl` manages the installation
- **THEN** it performs service lifecycle, platform doctor, assets, config, and info, and does not execute Jobs

#### Scenario: Runtime API clients
- **WHEN** `vd-mcp`, Desktop, Web UI, CLI `--via-srv`, REST, or gRPC talks to a durable Runtime
- **THEN** it speaks only the Runtime API
- **AND** `vdctl` uses that API for Operator observe

#### Scenario: Runtime owns planning
- **WHEN** a Domain Request is planned for durable execution
- **THEN** `vd-srv` plans it into a Job and schedules it

#### Scenario: Capability invocation
- **WHEN** the Runtime invokes a capability
- **THEN** it uses the shared library where that library exists
- **AND** it falls back to a CLI subprocess for standalone tools and Desktop-local workflows

#### Scenario: Same entrypoint
- **WHEN** `vd-gigaam` or `vd-srv` runs a capability that has a shared `run()`
- **THEN** both call that same implementation

### Requirement: v1 workers are job granularity
A worker MUST receive one whole Job through `run_job`. The control plane is JSON-RPC 2.0 over a transport abstraction, with UDS primary, TCP optional, and a filesystem Job Store.

#### Scenario: Whole job
- **WHEN** a worker is assigned work
- **THEN** it receives the full Job through `run_job`
- **AND** the control plane is JSON-RPC 2.0 over a transport abstraction, UDS primary and TCP optional, with a filesystem Job Store

### Requirement: Public submission unit is a Job
The public unit of submission MUST remain a Job, accepted from a file or from stdin.

#### Scenario: File or stdin
- **WHEN** a client submits work
- **THEN** the payload is a Job document from a path or from stdin, including piped JSON

### Requirement: Runnable node rule
The Executor inside a Job MUST schedule that Job's nodes on the job run, using resource-class leases there, without per-node worker dispatch or a separate Resource Manager process.

#### Scenario: Lease on the job run
- **WHEN** the Executor schedules a node inside a Job
- **THEN** the node needs complete dependencies and a resource-class lease on that job run

#### Scenario: No separate manager
- **WHEN** a Job is running
- **THEN** resource-class leases are held on that job run and there is no separate Resource Manager process

### Requirement: Capability-agnostic scheduler
The Scheduler MUST ignore capability names and meeting `purposes` and `role: room`, which never reach `vd-srv`.

#### Scenario: Names are opaque
- **WHEN** the Scheduler places a node
- **THEN** it knows resources, dependencies, priority, and retry, and does not know `transcribe`, `fix`, `meeting`, or `summary`

#### Scenario: Planner already resolved roles
- **WHEN** a meeting Job arrives
- **THEN** only the planned DAG is visible
- **AND** multi-track parallelism is ordinary DAG parallelism

### Requirement: Local-first
Scheduling and orchestration MUST stay local, with no cloud infrastructure required.

#### Scenario: Optional online capability
- **WHEN** a Job uses an online provider
- **THEN** that use is inside a capability such as `postprocess`

### Requirement: Restart keeps Jobs
A server restart MUST NOT lose Jobs.

#### Scenario: Durable store
- **WHEN** the server restarts
- **THEN** Jobs remain in the Job Store

### Requirement: Job Store is source of truth
The Job Store MUST be the source of truth for every Job, so queue, progress, history, and observability derive from it and the Event Store.

#### Scenario: Stored fields
- **WHEN** a Job is stored
- **THEN** the store holds the Job document, resolved DAG, priority, restart policy, state, timestamps, retries, exit codes, and per-node state

#### Scenario: Filesystem default
- **WHEN** no other backend is selected
- **THEN** the Job Store backend is the filesystem

#### Scenario: Future backends
- **WHEN** README backends are applied
- **THEN** SQLite and PostgreSQL are future backends

### Requirement: Event Store is append-only
Events MUST be immutable and append-only, so replay, audit, `watch`, `events --follow`, and projection rebuilds are possible. The only shipped kinds are `JobQueued`, `JobStarted`, `JobWaitingResources`, `NodeStarted`, `NodeCompleted`, `NodeFailed`, `ArtifactProduced`, `JobFinished`, `JobCompleted`, `JobFailed`, and `JobCancelled`.

#### Scenario: Shipped event kinds
- **WHEN** the Event Store records an event
- **THEN** its kind is one of `JobQueued`, `JobStarted`, `JobWaitingResources`, `NodeStarted`, `NodeCompleted`, `NodeFailed`, `ArtifactProduced`, `JobFinished`, `JobCompleted`, `JobFailed`, or `JobCancelled`

### Requirement: Artifact Store record
The Artifact Store MUST track each Job's produced artifacts in that Job's `artifacts.json`.

#### Scenario: Artifact fields
- **WHEN** an artifact record is stored
- **THEN** the fields are id, path, kind, producer, and timestamps

#### Scenario: CLI listing
- **WHEN** an operator lists artifacts
- **THEN** the command is `vd-srv artifacts <id>`

### Requirement: Queue buckets stay distinct
Queue views MUST keep `Queued`, `WaitingDependencies`, `WaitingResources`, `Ready`, `Running`, `Completed`, `Failed`, and `Cancelled` as distinct buckets rather than one pending bucket.

#### Scenario: Queued
- **WHEN** a node or Job is accepted and not yet considered
- **THEN** it is in `Queued`

#### Scenario: WaitingDependencies
- **WHEN** upstream work is incomplete
- **THEN** it is in `WaitingDependencies`

#### Scenario: WaitingResources
- **WHEN** dependencies are satisfied and Resource Classes are unavailable
- **THEN** it is in `WaitingResources`

#### Scenario: Ready
- **WHEN** a node is runnable and waiting for a Worker
- **THEN** it is in `Ready`

#### Scenario: Running
- **WHEN** work is on a Worker
- **THEN** it is in `Running`

#### Scenario: Terminal recent
- **WHEN** work is `Completed`, `Failed`, or `Cancelled`
- **THEN** it appears in that terminal bucket for the recent window

### Requirement: Node statuses
A node MUST use the statuses `Pending`, `WaitingDependencies`, `WaitingResources`, `Ready`, `Running`, `Completed`, `Failed`, `Cancelled`, and `Skipped`.

#### Scenario: Status set
- **WHEN** node state is reported
- **THEN** it is one of those statuses
- **AND** those statuses power `explain`, `watch`, and queue breakdowns

### Requirement: Job lifecycle
A Job MUST move through `Submitted`, `Queued`, and `Running`, and then reach `Completed`, `Failed`, or `Cancelled`.

#### Scenario: Running means non-terminal nodes
- **WHEN** any node is not terminal
- **THEN** the Job is `Running`
- **AND** fine-grained waiting stays on nodes and surfaces in `queue` and `explain`

### Requirement: Priority
Job priority MUST be `low`, `normal`, `high`, or further values, with the exact enum left TBD.

#### Scenario: Document or flag
- **WHEN** priority is set
- **THEN** it may be the document field or `vd-srv submit --priority`
- **AND** the documented comment is `low | normal | high | … (exact enum TBD)`

#### Scenario: Preference
- **WHEN** ready nodes are otherwise equal
- **THEN** the Scheduler prefers the higher priority

#### Scenario: Flag overrides document
- **WHEN** `--priority` is set on submit
- **THEN** it overrides the document

### Requirement: Restart policy
Each Job's restart policy MUST be `never`, `resume`, or `retry`, with `resume` as the preferred default.

#### Scenario: never
- **WHEN** policy is `never` and the server restarts or a worker crashes
- **THEN** unfinished nodes are left failed or cancelled

#### Scenario: resume
- **WHEN** policy is `resume` and the server restarts or a worker crashes
- **THEN** unfinished nodes continue

#### Scenario: retry
- **WHEN** policy is `retry` and the server restarts or a worker crashes
- **THEN** failed or incomplete nodes re-run from scratch

#### Scenario: Idempotent capabilities
- **WHEN** `resume` or `retry` is used
- **THEN** capabilities should be idempotent whenever practical, because that is required for safe resume and retry

### Requirement: Retention
Server-wide retention MUST default to artifacts `30d`, logs `14d`, and events `forever`.

#### Scenario: Defaults
- **WHEN** retention is left unset
- **THEN** the server-wide defaults are artifacts `30d`, logs `14d`, and events `forever`

#### Scenario: Per-job later
- **WHEN** per-Job retention is described
- **THEN** it is "optional per-Job overrides later"

### Requirement: Timing fields
Timings MUST keep Job fields `queued_at`, `started_at`, `finished_at`, `job_total_ms`, and `queue_wait_ms`, plus node fields `step_run_ms`, `step_wait_ms`, `resource_wait_ms`, and `dependency_wait_ms`.

#### Scenario: Wait metrics stay separate
- **WHEN** wait is reported
- **THEN** `queue_wait_ms`, `resource_wait_ms`, and `dependency_wait_ms` stay separate fields

#### Scenario: Live channel has no durable timings
- **WHEN** progress is shown on `watch` or stderr
- **THEN** that live UI has no durable timings
- **AND** that live UI is named `vd-progress`

#### Scenario: Persisted channels
- **WHEN** timestamps are persisted
- **THEN** they are on `events`, `metrics.json`, `timeline.json`, and `job info`

### Requirement: Worker pool
A Runtime worker MUST run one whole Job through `run_job`. Whether workers are processes or threads stays TBD. Per-node worker dispatch is not shipped.

#### Scenario: Whole job
- **WHEN** a worker runs
- **THEN** it runs one whole Job through `run_job`
- **AND** the implementation is processes or threads, marked TBD

### Requirement: Resource classes
Resource Class capacities MUST come from config `resource_classes` as a name-to-capacity map, not only from CLI one-offs.

#### Scenario: Documented example
- **WHEN** the documented example is used
- **THEN** `cuda_gpu` capacity is 2, `metal_gpu` capacity is 1, `cpu` capacity is 12, and `ram` capacity is `64GB`

#### Scenario: Later classes
- **WHEN** classes such as `license`, `network`, `huggingface`, or `llm` are added
- **THEN** they use the same model and do not change the Scheduler

#### Scenario: Waiting
- **WHEN** a node declares a requirement that cannot be leased
- **THEN** it sits in `WaitingResources`

### Requirement: Config precedence
Configuration MUST resolve as CLI flags, then `VD_SRV_*` environment, then the config file, then defaults.

#### Scenario: Order
- **WHEN** the same setting is present in a flag, the environment, and the config file
- **THEN** the CLI flag wins, then `VD_SRV_*`, then the file, then the default

### Requirement: First-class config keys
First-class config keys MUST be `workers`, `resource_classes`, `transport`, `socket`, `tcp`, `http`, `retention`, `history`, and `log_level`. Named Pipe is not a shipped transport.

#### Scenario: cli.md set
- **WHEN** server config is read
- **THEN** those keys are first-class
- **AND** shipped `transport` values are `auto`, `uds`, and `tcp`

#### Scenario: history and log level
- **WHEN** `history` or `log_level` is set
- **THEN** `history` is how many terminal Jobs to keep indexed
- **AND** `log_level` is server log verbosity

#### Scenario: pipe not shipped
- **WHEN** Windows transport is selected
- **THEN** Named Pipe is not shipped and the transport is TCP `127.0.0.1:7701`

### Requirement: HTTP listener off by default
HTTP REST MUST be an implemented listener that stays disabled by default. A WebSocket bridge is not shipped.

#### Scenario: Implemented listener
- **WHEN** HTTP is configured
- **THEN** it is enabled with `--http 127.0.0.1:7701` or `[http] enabled = true`
- **AND** the default is off

#### Scenario: No WebSocket bridge
- **WHEN** HTTP is enabled
- **THEN** the listener is HTTP REST, SSE, and OpenAPI, and a WebSocket bridge is not shipped

### Requirement: Serve flags
`vd-srv serve` MUST honor the documented flag defaults.

#### Scenario: data-dir
- **WHEN** `--data-dir` is omitted
- **THEN** the default is the platform data dir

#### Scenario: socket
- **WHEN** `--socket` is omitted
- **THEN** the socket path is under the data dir

#### Scenario: tcp off
- **WHEN** `--tcp` is omitted on a Linux or macOS host serve
- **THEN** TCP is off
- **AND** when primary transport is a Unix socket, passing `--tcp` adds a secondary listener

#### Scenario: Windows auto
- **WHEN** transport is `auto` on Windows
- **THEN** the transport is TCP `127.0.0.1:7701`

#### Scenario: http and grpc off
- **WHEN** `--http` and `--grpc` are omitted
- **THEN** both listeners are off

#### Scenario: transport auto
- **WHEN** `--transport` is omitted
- **THEN** the default is `auto`
- **AND** the shipped values are `auto`, `uds`, and `tcp`. Named Pipe is not shipped

#### Scenario: workers
- **WHEN** `--workers` is omitted
- **THEN** the default is the config value or `1`

#### Scenario: foreground
- **WHEN** `--foreground` is omitted
- **THEN** the default is on, and the process stays attached

#### Scenario: Combined example
- **WHEN** the documented combined serve line is used
- **THEN** it is `--tcp 127.0.0.1:7700 --http 127.0.0.1:7701 --grpc 127.0.0.1:7702`

### Requirement: JSON-RPC control plane
The IPC and TCP control plane MUST be newline-framed JSON-RPC 2.0 for every client on every OS.

#### Scenario: Request shape
- **WHEN** a client sends a request
- **THEN** the object has `id`, `method`, and `params`
- **AND** the documented example method is `job.submit`

#### Scenario: Response shape
- **WHEN** the server answers a request
- **THEN** the object has `id` and `result`

#### Scenario: Error shape
- **WHEN** the server returns an error
- **THEN** the object has `id` and `error`, and `error` has `code` and `message`
- **AND** the source does not enumerate `code` values

#### Scenario: Notification shape
- **WHEN** the server emits a notification
- **THEN** the object has `method` and `params` and has no `id`
- **AND** the shape example method is `job.progress`

### Requirement: One connection
A client MUST use one long-lived connection for requests, responses, progress notifications, events, cancellation, and subscriptions.

#### Scenario: No extra sockets
- **WHEN** a client submits, lists, cancels, and receives events
- **THEN** those share one connection
- **AND** no additional sockets are required

#### Scenario: Reconnect
- **WHEN** the client loses the connection or the server restarts
- **THEN** the client is expected to reconnect, resubscribe, and continue observing Jobs
- **AND** Jobs stay in the Job Store with no client attached

### Requirement: Transport abstraction
The RPC layer MUST use one transport abstraction (`UnixSocketTransport`, `TcpTransport`) instead of depending on one specific transport. Named Pipe is not shipped.

#### Scenario: Named implementations
- **WHEN** the transport abstraction is applied
- **THEN** the shipped implementations are `UnixSocketTransport` and `TcpTransport`

#### Scenario: Shared SDK
- **WHEN** a frontend talks to the server
- **THEN** it uses the shared client SDK
- **AND** applications do not implement transports themselves

### Requirement: Automatic transport selection
Automatic transport selection MUST use a Unix domain socket on Linux and macOS, and TCP `127.0.0.1:7701` on Windows. Named Pipe is not shipped.

#### Scenario: Linux and macOS
- **WHEN** transport is `auto` on Linux or macOS
- **THEN** the transport is a Unix domain socket

#### Scenario: Windows
- **WHEN** transport is `auto` on Windows
- **THEN** the transport is TCP `127.0.0.1:7701`

#### Scenario: Overrides
- **WHEN** the operator overrides transport
- **THEN** the shipped values are `--transport uds` and `--transport tcp`
- **AND** config may set `transport.type` to `auto`

#### Scenario: Native clients
- **WHEN** Desktop, `vd-pipeline`, `vd-meeting`, or `vd-mcp` connects with defaults
- **THEN** they use auto transport: a Unix domain socket on Linux and macOS, and TCP `127.0.0.1:7701` on Windows

### Requirement: Local IPC security
Local IPC MUST rely on operating-system security without requiring authentication by default.

#### Scenario: No default auth
- **WHEN** a client uses local IPC
- **THEN** authentication is not required by default

#### Scenario: TCP auth
- **WHEN** TCP is enabled
- **THEN** authentication and authorization are transport-specific and outside the local IPC contract

### Requirement: JSON-RPC methods
The transport MUST expose `server.ping`, `server.health`, `server.version`, `job.submit`, `job.cancel`, `job.pause`, `job.resume`, `job.status`, `job.list`, `queue.status`, `worker.list`, `artifact.list`, `artifact.info`, `subscribe`, and `unsubscribe`.

#### Scenario: server.ping
- **WHEN** the client calls `server.ping`
- **THEN** that core method is available on the RPC surface

#### Scenario: server.health
- **WHEN** the client calls `server.health`
- **THEN** that core method is available on the RPC surface

#### Scenario: server.version
- **WHEN** the client calls `server.version`
- **THEN** that core method is available on the RPC surface

#### Scenario: job.submit
- **WHEN** the client calls `job.submit`
- **THEN** that core method is available on the RPC surface

#### Scenario: job.cancel
- **WHEN** the client calls `job.cancel`
- **THEN** that core method is available on the RPC surface

#### Scenario: job.pause
- **WHEN** the client calls `job.pause`
- **THEN** that method is in the TRANSPORT core method list

#### Scenario: job.resume
- **WHEN** the client calls `job.resume`
- **THEN** that method is in the TRANSPORT core method list

#### Scenario: job.status
- **WHEN** the client calls `job.status`
- **THEN** that core method is available on the RPC surface

#### Scenario: job.list
- **WHEN** the client calls `job.list`
- **THEN** that core method is available on the RPC surface

#### Scenario: queue.status
- **WHEN** the client calls `queue.status`
- **THEN** that core method is available on the RPC surface

#### Scenario: worker.list
- **WHEN** the client calls `worker.list`
- **THEN** that core method is available on the RPC surface

#### Scenario: artifact.list
- **WHEN** the client calls `artifact.list`
- **THEN** that core method is available on the RPC surface

#### Scenario: artifact.info
- **WHEN** the client calls `artifact.info`
- **THEN** that core method is available on the RPC surface

#### Scenario: subscribe
- **WHEN** the client calls `subscribe`
- **THEN** that core method is available on the RPC surface

#### Scenario: unsubscribe
- **WHEN** the client calls `unsubscribe`
- **THEN** that core method is available on the RPC surface

### Requirement: JSON-RPC notifications
The server MUST emit only the shipped event kinds `JobQueued`, `JobStarted`, `JobWaitingResources`, `NodeStarted`, `NodeCompleted`, `NodeFailed`, `ArtifactProduced`, `JobFinished`, `JobCompleted`, `JobFailed`, and `JobCancelled`.

#### Scenario: Shipped kinds
- **WHEN** the server emits a job or node notification
- **THEN** the kind is one of those shipped event kinds

### Requirement: HTTP is the same API
HTTP MUST stay a thin transport of the Planning, Execution, and Operator APIs, with no Runtime logic of its own.

#### Scenario: Thin adapter
- **WHEN** an HTTP request arrives
- **THEN** it is forwarded to the same Planning, Execution, or Operator API as JSON-RPC
- **AND** changing transport does not change Runtime semantics

#### Scenario: HTTP non-goals
- **WHEN** HTTP is implemented
- **THEN** it does not implement scheduling, own Job state, bypass Runtime APIs, expose capability internals, or become a parallel implementation

### Requirement: HTTP disabled by default
HTTP MUST stay disabled unless `--http` or `[http] enabled = true` is set, with default bind `127.0.0.1:7701`.

#### Scenario: Disabled
- **WHEN** HTTP is not configured
- **THEN** the listener is disabled

#### Scenario: Enable
- **WHEN** the operator passes `--http 127.0.0.1:7701` or sets `http.enabled` true and `http.bind` to `127.0.0.1:7701`
- **THEN** the HTTP listener starts on that bind

#### Scenario: Localhost only
- **WHEN** HTTP uses the default security posture
- **THEN** it binds `127.0.0.1` only
- **AND** remote access requires explicit configuration

#### Scenario: Auth out of scope
- **WHEN** HTTP v1 is used
- **THEN** authentication is out of scope

### Requirement: HTTP planning and execution routes
The HTTP transport MUST expose `POST /planning/audio`, `POST /planning/meeting`, `POST /jobs`, `GET /jobs`, `GET /jobs/:id`, `POST /jobs/:id/cancel`, and live SSE at `GET /jobs/:id/events`.

#### Scenario: POST /planning/audio
- **WHEN** a client calls `POST /planning/audio`
- **THEN** the call maps to the Planning API

#### Scenario: POST /planning/meeting
- **WHEN** a client calls `POST /planning/meeting`
- **THEN** the call maps to the Planning API

#### Scenario: POST /jobs
- **WHEN** a client calls `POST /jobs`
- **THEN** the call maps to job submit

#### Scenario: GET /jobs
- **WHEN** a client calls `GET /jobs`
- **THEN** the call maps to job list

#### Scenario: GET /jobs/:id
- **WHEN** a client calls `GET /jobs/:id` or `GET /jobs/{id}`
- **THEN** both spellings are that job-detail route

#### Scenario: POST /jobs/:id/cancel
- **WHEN** a client calls `POST /jobs/:id/cancel` or `POST /jobs/{id}/cancel`
- **THEN** the call maps to job cancel

#### Scenario: GET /jobs/:id/events
- **WHEN** a client calls `GET /jobs/:id/events` or `GET /jobs/{id}/events`
- **THEN** the response is a Server-Sent Events stream of the Runtime event model

### Requirement: HTTP operator and discovery routes
The HTTP transport MUST expose `GET /health`, `GET /ready`, `GET /live`, `GET /doctor`, and `GET /server_info`.

#### Scenario: GET /health
- **WHEN** a client calls `GET /health`
- **THEN** the route is the Operator health endpoint

#### Scenario: GET /ready
- **WHEN** a client calls `GET /ready`
- **THEN** the route is the readiness endpoint used by Kubernetes, Docker, and reverse proxies

#### Scenario: GET /live
- **WHEN** a client calls `GET /live`
- **THEN** cli.md and ADR 0007 include this liveness route
- **AND** ADR 0006's Operator mapping list does not name it

#### Scenario: GET /doctor
- **WHEN** a client calls `GET /doctor`
- **THEN** the route is the Operator doctor endpoint

#### Scenario: GET /server_info
- **WHEN** a client calls `GET /server_info`
- **THEN** it advertises runtime version, available transports, capabilities, models, and runners

### Requirement: HTTP future job routes
`POST /jobs/:id/retry`, `POST /jobs/:id/clone`, `POST /jobs/:id/pause`, and `POST /jobs/:id/resume` MUST stay labeled Future.

#### Scenario: Future
- **WHEN** ADR 0006's Future section is applied
- **THEN** those four routes are future and are not part of the current HTTP mapping

### Requirement: SSE is canonical HTTP events
SSE MUST be the canonical HTTP event transport, so observing Job progress does not require polling.

#### Scenario: ADR 0006 same model
- **WHEN** ADR 0006 describes SSE
- **THEN** `GET /jobs/:id/events` produces the same event model as the Runtime transport, illustrated by `JobQueued`, `JobStarted`, and `NodeStarted`

#### Scenario: SSE event kinds
- **WHEN** a client reads `GET /jobs/:id/events`
- **THEN** the stream uses the shipped event kinds, including `JobQueued`, `JobStarted`, `NodeStarted`, `ArtifactProduced`, `NodeCompleted`, and `JobCompleted`

### Requirement: OpenAPI document
HTTP MUST expose generated OpenAPI at `GET /openapi.json` and `GET /openapi.yaml`, and a documentation UI at `/docs` or `/swagger`.

#### Scenario: cli.md routes
- **WHEN** cli.md's operator route list is applied
- **THEN** it includes `GET /openapi.json` and `GET /docs`

#### Scenario: ADR 0007 routes
- **WHEN** ADR 0007 is applied
- **THEN** it also includes `GET /openapi.yaml` and `/swagger`
- **AND** the documentation UI implementation is configurable

#### Scenario: Generated
- **WHEN** OpenAPI is published
- **THEN** it is generated from the Runtime API implementation and is not a separately maintained document

### Requirement: gRPC optional transport
gRPC MUST stay disabled by default, with bind `127.0.0.1:7702` when enabled unless another bind is configured.

#### Scenario: Disabled
- **WHEN** gRPC is not configured
- **THEN** it is off
- **AND** neither HTTP nor gRPC is enabled automatically

#### Scenario: Enable
- **WHEN** the operator passes `--grpc 127.0.0.1:7702` or sets `grpc.enabled` true and `grpc.bind` to `127.0.0.1:7702`
- **THEN** the gRPC listener starts

#### Scenario: Services
- **WHEN** gRPC is enabled
- **THEN** the services are `PlanningService`, `ExecutionService`, `OperatorService`, and `EventService`
- **AND** `OperatorService` includes Health

### Requirement: gRPC typed observe
gRPC observe MUST return `JobView` from `GetJob`, `ListJobs`, and `CancelJob`, a stream of `Event` from `WatchJob`, and `HealthResponse` from `Health` and `Ready`.

#### Scenario: JobView
- **WHEN** `ExecutionService.GetJob`, `ListJobs`, or `CancelJob` returns
- **THEN** the payload is `JobView` with status, progress, and nodes, and not the full Job DAG

#### Scenario: WatchJob
- **WHEN** `EventService.WatchJob` streams
- **THEN** each `Event` has a `oneof` payload
- **AND** example payloads use shipped event kinds such as `JobStarted`, `NodeCompleted`, and `JobFailed`

#### Scenario: HealthResponse
- **WHEN** `OperatorService.Health` or `Ready` returns
- **THEN** the payload is `HealthResponse`

#### Scenario: JsonBody remains
- **WHEN** Planning or `SubmitJob` is called
- **THEN** those RPCs stay `JsonBody` until the Job document is modeled in proto

#### Scenario: No UI yet
- **WHEN** ADR 0007 describes the TypeScript client
- **THEN** it says that client is codegen and has no UI yet

### Requirement: Health on every transport
Every Runtime transport MUST expose health with identical Engine semantics: `server.health`, `GET /health`, and `OperatorService.Health`.

#### Scenario: Three surfaces
- **WHEN** a client checks health on JSON-RPC, HTTP, or gRPC
- **THEN** the method is `server.health`, `GET /health`, or `OperatorService.Health`

### Requirement: server_info transports
`server_info` MUST report transport availability so clients discover transports instead of assuming them.

#### Scenario: Example document
- **WHEN** the ADR 0007 example is applied
- **THEN** it includes `runtime.version`, `runtime.api_version`, `transports.http.enabled`, `transports.http.endpoint`, `transports.grpc.enabled`, and `transports.grpc.endpoint`
- **AND** the example values are version `1.0`, api version `1`, HTTP endpoint `http://127.0.0.1:7701`, and gRPC endpoint `grpc://127.0.0.1:7702`

### Requirement: Kubernetes probes
Kubernetes probes MUST use `GET /live` and `GET /ready` with no custom probe protocol.

#### Scenario: Standard probes
- **WHEN** an orchestrator probes the Runtime
- **THEN** liveness is `GET /live` and readiness is `GET /ready`

### Requirement: MCP is not a Runtime transport
MCP MUST stay an external protocol that `vd-mcp` translates into Runtime API calls, without talking to Executors directly.

#### Scenario: Client only
- **WHEN** an MCP client calls a tool
- **THEN** `vd-mcp` translates it into Runtime API calls
- **AND** MCP is not a Runtime transport

### Requirement: Identical transport semantics
Every Runtime transport MUST expose the same Planning, Execution, Operator, and Event semantics.

#### Scenario: No transport-specific behavior
- **WHEN** the same operation is sent over JSON-RPC, HTTP, or gRPC
- **THEN** Runtime behavior is identical
- **AND** the Runtime does not keep separate HTTP and gRPC feature sets or a proprietary TCP protocol

### Requirement: HTTP job artifacts
`GET /jobs/{id}/artifacts` MUST forward to `artifact.list` with `{ "id": "<job id>" }` and return that method's JSON payload.

#### Scenario: Implemented status
- **WHEN** ADR 0015 status is applied
- **THEN** the route is shipped and documented in OpenAPI

#### Scenario: Request
- **WHEN** a client calls `GET /jobs/{id}/artifacts`
- **THEN** there is no request body
- **AND** `id` is the same Job id as `GET /jobs/{id}`

#### Scenario: Response
- **WHEN** the Job exists
- **THEN** the status is `200` and the body is the `artifact.list` JSON array of artifact entries
- **AND** the documented fields are `id`, `path`, and optional `kind` and `producer`

#### Scenario: Example entry
- **WHEN** the ADR 0015 example is applied
- **THEN** an entry can contain `id` `meeting.md`, a `path` under the Job artifacts directory, `kind` `markdown`, and `producer` `vd-meeting`

#### Scenario: Job not found
- **WHEN** the Job does not exist
- **THEN** the status is `4xx` with a body `{"error": …}`
- **AND** the mapping matches `GET /jobs/{id}`

#### Scenario: Store failure
- **WHEN** the engine or store fails
- **THEN** the response uses the existing HTTP error mapping for Runtime RPC errors

#### Scenario: No byte download
- **WHEN** a client wants file bytes
- **THEN** this route does not download them
- **AND** there is no `GET /artifacts/{id}/content` and no static file server

#### Scenario: Parity surfaces
- **WHEN** artifacts are listed for the same Job
- **THEN** JSON-RPC `artifact.list`, MCP `list_artifacts`, CLI `vd-srv artifacts <id>`, and this HTTP route share the Artifact Store listing semantics

#### Scenario: Auth and bind
- **WHEN** this route is called
- **THEN** auth matches other HTTP Runtime routes, is out of scope for v1, and the default bind is `127.0.0.1`

### Requirement: Stop command
`vd-srv stop` MUST stop the server.

#### Scenario: Stop
- **WHEN** `vd-srv stop` runs
- **THEN** it stops the server

### Requirement: Ping health and doctor
`vd-srv ping`, `vd-srv health`, and `vd-srv doctor` MUST report reachability, deep health, and the runtime-environment checks named in cli.md.

#### Scenario: ping
- **WHEN** `vd-srv ping` runs
- **THEN** it checks reachability

#### Scenario: health
- **WHEN** `vd-srv health` runs
- **THEN** it reports deep health

#### Scenario: doctor checks
- **WHEN** `vd-srv doctor` runs
- **THEN** it covers CUDA, Metal, Python, pyannote, GigaAM, Ollama, API keys, HF token, and child binaries

### Requirement: Submit command
`vd-srv submit` MUST accept a YAML or JSON path or `-` for stdin, plus `--priority`, `--restart`, `--wait`, `--progress`, and `--json`.

#### Scenario: Path or stdin
- **WHEN** the Job argument is a file path or `-`
- **THEN** a path is read as YAML or JSON and `-` reads stdin
- **AND** the documented pipes are `vd-pipeline run --dry-run --json`, `vd-meeting plan --json`, and `cat job.json`

#### Scenario: priority
- **WHEN** `--priority` is set
- **THEN** the documented values are `low`, `normal`, and `high`, with the exact enum TBD

#### Scenario: restart
- **WHEN** `--restart` is set
- **THEN** the values are `never`, `resume`, and `retry`
- **AND** the flag is an optional override

#### Scenario: wait and progress
- **WHEN** `--wait` is set
- **THEN** submit blocks until a terminal state
- **AND** `--progress` with `--wait` writes `text` or `json` on stderr

#### Scenario: json
- **WHEN** `--json` is set
- **THEN** the Job id or final status is printed as JSON

### Requirement: Submit target exit codes
Submit target exit codes MUST be `0` for success, `1` for failed, `2` for usage, `3` for server unreachable, and `4` for cancelled.

#### Scenario: Target label
- **WHEN** cli.md's exit-code line is applied
- **THEN** those codes are labeled "target"

#### Scenario: 0
- **WHEN** submit succeeds
- **THEN** the target exit code is `0`

#### Scenario: 1
- **WHEN** submit fails
- **THEN** the target exit code is `1`

#### Scenario: 2
- **WHEN** usage is invalid
- **THEN** the target exit code is `2`

#### Scenario: 3
- **WHEN** the server is unreachable
- **THEN** the target exit code is `3`

#### Scenario: 4
- **WHEN** the Job is cancelled
- **THEN** the target exit code is `4`

### Requirement: Cancel queue and jobs
`vd-srv cancel <id>`, `vd-srv queue`, and `vd-srv jobs` MUST cancel a Job, show node buckets, and list Jobs, with `jobs` accepting `--status`.

#### Scenario: cancel
- **WHEN** `vd-srv cancel <id>` runs
- **THEN** that Job is cancelled

#### Scenario: queue
- **WHEN** `vd-srv queue` runs
- **THEN** it shows the buckets `Queued`, `WaitingDependencies`, `WaitingResources`, `Ready`, `Running`, `Completed`, `Failed`, and `Cancelled`

#### Scenario: jobs status examples
- **WHEN** `vd-srv jobs --status` is used as documented
- **THEN** the documented example values are `running` and `waiting-resources`

### Requirement: Job info
`vd-srv job info <id>` MUST show nodes, statuses, timings, outputs, errors, and paths under `jobs/<id>/`, and accept `--json`.

#### Scenario: Detail
- **WHEN** `vd-srv job info <id>` runs
- **THEN** it shows nodes, statuses, timings, outputs, errors, and paths under `jobs/<id>/`

#### Scenario: JSON
- **WHEN** `vd-srv job info <id> --json` runs
- **THEN** that detail is printed as JSON

### Requirement: Watch
`vd-srv watch <id>` MUST follow the Job from the Event Store, accept `--json`, and show parallel ready nodes together.

#### Scenario: Event store
- **WHEN** `vd-srv watch <id>` runs
- **THEN** it subscribes to the same Event Store stream MCP and HTTP use

#### Scenario: Parallel nodes
- **WHEN** a multi-track meeting Job has several ready nodes
- **THEN** `watch` and `top` show those nodes together

#### Scenario: JSON
- **WHEN** `vd-srv watch <id> --json` runs
- **THEN** the follow output is JSON

### Requirement: Events and logs
`vd-srv events <id>` and `vd-srv logs <id>` MUST print their streams, with `events` accepting `--follow` and `--json` and `logs` accepting `--follow` and `--stderr`.

#### Scenario: events
- **WHEN** `vd-srv events <id>` runs
- **THEN** it prints events
- **AND** operators are not required to open `events.ndjson` by hand

#### Scenario: events follow and json
- **WHEN** `--follow` or `--json` is passed to `events`
- **THEN** `--follow` follows the stream and `--json` prints JSON

#### Scenario: logs
- **WHEN** `vd-srv logs <id>` runs
- **THEN** it provides docker-style access to `stdout.log` and `stderr.log`

#### Scenario: logs follow and stderr
- **WHEN** `--follow` or `--stderr` is passed to `logs`
- **THEN** `--follow` follows the logs and `--stderr` selects stderr

### Requirement: Artifacts timeline trace explain
`vd-srv artifacts`, `timeline`, `trace`, and `explain` MUST show the artifact listing, per-node timings, the DAG, and the wait reason.

#### Scenario: artifacts
- **WHEN** `vd-srv artifacts <id>` runs
- **THEN** it prints a human listing from `artifacts.json`
- **AND** the documented sample names are `meeting.json`, `meeting.srt`, `summary.md`, and `tasks.md`

#### Scenario: timeline
- **WHEN** `vd-srv timeline <id>` runs
- **THEN** it shows per-node timings

#### Scenario: trace
- **WHEN** `vd-srv trace <id>` runs
- **THEN** it shows the DAG execution view

#### Scenario: explain resources
- **WHEN** the wait is resources
- **THEN** the documented form is `WaitingResources: metal_gpu (0 free / 1 capacity)`

#### Scenario: explain dependencies
- **WHEN** the wait is dependencies
- **THEN** the documented form is `WaitingDependencies: node "bob.text" incomplete`

### Requirement: Top workers metrics profile
`vd-srv top`, `workers`, `worker info <n>`, `metrics`, and `profile` MUST expose the documented live and aggregate views.

#### Scenario: top
- **WHEN** `vd-srv top` runs
- **THEN** it shows CPU, GPU, memory, queue bucket counts, worker busy and idle counts, and Jobs

#### Scenario: workers
- **WHEN** `vd-srv workers` runs
- **THEN** it shows the worker table

#### Scenario: worker info
- **WHEN** `vd-srv worker info <n>` runs
- **THEN** it shows that worker's status, node, Job, and start time
- **AND** the documented sample is worker `3`, status `Running`, node `transcribe`, Job `abc123`, started `12:34:01`

#### Scenario: metrics
- **WHEN** `vd-srv metrics` runs
- **THEN** the documented illustrative names are `jobs_total`, `jobs_running`, `jobs_failed`, `queue_depth`, `workers_busy`, `workers_idle`, `cpu_usage`, `memory_usage`, `gpu_usage`, `disk_usage`, `queue_wait_ms`, `resource_wait_ms`, `dependency_wait_ms`, `step_wait_ms`, `step_run_ms`, and `job_total_ms`
- **AND** Resource Class saturation is leased versus capacity

#### Scenario: profile
- **WHEN** `vd-srv profile` runs
- **THEN** it shows aggregated time share

### Requirement: Config command
`vd-srv config` MUST provide `list`, `get`, `set`, and `path`.

#### Scenario: Verbs
- **WHEN** server config is managed from the CLI
- **THEN** the commands are `vd-srv config list`, `vd-srv config get`, `vd-srv config set`, and `vd-srv config path`
- **AND** the documented examples are `vd-srv config get workers` and `vd-srv config set workers 2`

### Requirement: Job directory layout
Each Job directory `jobs/<job-id>/` MUST be able to hold `artifacts.json`, `events.ndjson`, `stdout.log`, `stderr.log`, `metrics.json`, and `timeline.json`.

#### Scenario: Files
- **WHEN** a Job is persisted
- **THEN** those files are the documented logging layout
- **AND** operators use the `logs`, `events`, and `artifacts` commands while the files remain the durable backend

### Requirement: Other CLIs submit the same Job
`vd-pipeline` and `vd-meeting` MUST be able to pipe a JSON Job into `vd-srv submit -`, on the same Job schema and event stream as every other frontend.

#### Scenario: pipeline pipe
- **WHEN** `vd-pipeline run --dry-run --json` is piped to `vd-srv submit -`
- **THEN** that is the documented submit path
- **AND** `vd-pipeline run` remains the foreground one-shot path

#### Scenario: meeting pipe
- **WHEN** `vd-meeting plan --json` or `vd-meeting run --dry-run --json` is piped to `vd-srv submit -`
- **THEN** that is the documented submit path

#### Scenario: via srv later
- **WHEN** cli.md describes a direct Runtime flag
- **THEN** it says optional `--via srv` later

#### Scenario: via-srv spelling
- **WHEN** README or `docs/runtime.md` names that flag
- **THEN** they write `--via-srv`

#### Scenario: MCP observe
- **WHEN** `vd-mcp` uses the Runtime
- **THEN** it submits and uses `watch` or the event stream

### Requirement: Platform behavior
Behavior MUST be identical on Windows, Linux, and macOS, with no platform-specific services required. Windows transport is TCP `127.0.0.1:7701`. Named Pipe is not shipped.

#### Scenario: Same behavior
- **WHEN** README platform support is applied
- **THEN** behavior is identical on Windows, Linux, and macOS
- **AND** no platform-specific service is required

### Requirement: Container process
Production images MUST run `vd-srv serve` as PID 1 in `voxdecoder/runtime` and `vd-mcp` as a gateway that does not execute Jobs in `voxdecoder/mcp`.

#### Scenario: Runtime image
- **WHEN** the runtime container starts
- **THEN** PID 1 is `vd-srv serve`
- **AND** the image also carries the capability tools and libraries

#### Scenario: MCP image
- **WHEN** the MCP container is deployed
- **THEN** it is a lightweight gateway to the Runtime API
- **AND** it does not execute Jobs, does not need a GPU, and may be omitted

#### Scenario: No vdctl image
- **WHEN** images are chosen
- **THEN** there is no `voxdecoder/vdctl` production image
- **AND** `docker run` of `voxdecoder/runtime` replaces `vdctl up` inside containers

#### Scenario: Native start
- **WHEN** the Runtime starts on a host
- **THEN** `vdctl up` spawns `vd-srv` or attaches if it is already up

### Requirement: Container command and health
The runtime image MUST default to `--transport tcp --tcp 0.0.0.0:7701 --data-dir /data/srv`, leave `--workers` unhardcoded, and healthcheck with `vd-srv ping`.

#### Scenario: Default CMD
- **WHEN** the container starts with no extra arguments
- **THEN** the command is `--transport tcp --tcp 0.0.0.0:7701 --data-dir /data/srv`

#### Scenario: Workers
- **WHEN** `--workers` is not passed
- **THEN** the server default and Resource Classes apply
- **AND** `--workers N` overrides that

#### Scenario: Entrypoint
- **WHEN** the operator overrides listen arguments
- **THEN** the entrypoint stays `vd-srv serve`
- **AND** the documented override example is `--transport uds --socket /data/srv/vd-srv.sock`

#### Scenario: Healthcheck
- **WHEN** the image healthcheck runs
- **THEN** it runs `vd-srv ping` using config from `VD_SRV_CONFIG`

### Requirement: Container environment and layout
The runtime process MUST honor the documented environment defaults and data layout.

#### Scenario: VD_MODELS_DIR
- **WHEN** `VD_MODELS_DIR` is unset
- **THEN** the default is `/models`

#### Scenario: VD_GIGAAM_MODELS_DIR
- **WHEN** `VD_GIGAAM_MODELS_DIR` is unset
- **THEN** the default is `/models/gigaam`
- **AND** it is also derived from `VD_MODELS_DIR`

#### Scenario: VD_SRV_CONFIG
- **WHEN** `VD_SRV_CONFIG` is unset
- **THEN** the default is `/etc/voxdecoder/runtime.toml`

#### Scenario: VD_SRV_DATA
- **WHEN** `VD_SRV_DATA` is unset
- **THEN** the default is `/data/srv`, the durable Runtime state

#### Scenario: VD_PROJECT_DIR
- **WHEN** `VD_PROJECT_DIR` is unset in the image
- **THEN** the default is `/data/project`

#### Scenario: Layout
- **WHEN** the image layout is used
- **THEN** `/models` holds `gigaam/`, `diarize/`, and `postprocess/`
- **AND** `/data` holds `srv/`, `cache/`, `jobs/`, `artifacts/`, `logs/`, and `project/`
- **AND** `/work` is scratch for mounted workspaces

#### Scenario: Documented run
- **WHEN** the documented `docker run` example is used
- **THEN** it publishes port `7701`, mounts models read-only at `/models`, and mounts a data volume at `/data`

### Requirement: MCP container transport
The MCP container MUST speak the Runtime transport, not HTTP, using `VD_TRANSPORT` with `VD_TCP` or `VD_SOCKET`.

#### Scenario: TCP
- **WHEN** the documented TCP settings are used
- **THEN** `VD_TRANSPORT` is `tcp` and `VD_TCP` is `runtime:7701`

#### Scenario: UDS
- **WHEN** the documented socket settings are used
- **THEN** `VD_TRANSPORT` is `uds` and `VD_SOCKET` is `/tmp/vd.sock`

### Requirement: Scale keeps the Job model
Local, Docker, and Kubernetes Runtimes MUST keep the same Job model, with Kubernetes scaling by identical Runtime replicas.

#### Scenario: Unchanged Job model
- **WHEN** the same Job runs on a local Runtime, a Docker Runtime, or a Kubernetes Runtime
- **THEN** the Job model is unchanged

#### Scenario: Replicas
- **WHEN** Kubernetes scales the Runtime
- **THEN** it adds identical `voxdecoder/runtime` replicas
- **AND** an MCP Deployment is optional and only for IDE clients that need it

### Requirement: Transport non-goals
The transport layer MUST NOT define Job schema, Executor behavior, capability scheduling, artifact formats, the Meeting Model, LLM providers, or HTTP REST API semantics.

#### Scenario: Owned elsewhere
- **WHEN** TRANSPORT.md non-goals are applied
- **THEN** those topics belong to their own subsystems
- **AND** HTTP REST semantics are specified by ADR 0006, ADR 0007, and ADR 0015 rather than by the transport layer

### Requirement: Future runtime extensions
Distributed workers, remote Executors, more Resource Classes, scheduled Jobs, a web dashboard, Prometheus and OpenTelemetry, distributed artifact storage, and event replay tools MUST stay future extensions that do not change the Job contract.

#### Scenario: Future
- **WHEN** README future extensions are applied
- **THEN** those items are future and the Job contract stays the same

### Requirement: GUI is future
A future GUI MUST be served the same way as CLI, MCP, and HTTP.

#### Scenario: Same runtime
- **WHEN** README describes the long-running Runtime
- **THEN** the job run, its resource-class leases, and the Event Store serve CLI, MCP, HTTP, and a future GUI the same way
