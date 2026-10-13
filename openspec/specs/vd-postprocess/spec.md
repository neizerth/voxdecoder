# vd-postprocess Specification

## Purpose

`vd-postprocess` is the universal recipe-graph executor. Named artifact inputs plus user recipes, with an optional runner override, become derived artifacts. The same binary and library serve the standalone CLI and `use: postprocess` on the shared Executor. The CLI does not know summary, tasks, jira, or decisions. Those are recipe files. Runner means who executes a graph node: an LLM, a local process, HTTP, or an MCP tool.

Status (cli.md): implemented (v0). Flags still accept `--provider` as an alias for `--runner` until the rename lands. Target: the recipe owns the default Runner and the graph; the Job only lists recipes and may override. Status (README): implemented (v0). Default runner is `stub` for CI and dry pipelines. OpenAI, Ollama, process, HTTP, and MCP are typed but not wired yet. Current code still uses the older `provider` field name; the target migrates that name to `runner` without changing the Job or recipe idea. v0 also ships a flatter recipe shape (`prompt` plus `provider` hints). Planned, not shipped: `vd-postprocess validate`, and the shorthand that inserts `run` when named `--input` or `--recipe` is passed without a subcommand.

Status (ADR 0022): Proposed. Decisions locked in (2026-08-08) — no code yet. Those locked decisions are requirements in this spec. They are not marked implemented. ADR 0022 non-decisions: no code, no crate, and no wizard copy is written yet.

Sources: `src/cli/process/vd-postprocess/cli.md`, `src/cli/process/vd-postprocess/README.md`, `docs/adr/0022-prompt-file-cloud-postprocess.md`.

Runner resolution, in every surface, is `CLI > Job > Config > Recipe`. ADR 0022 Decision 1’s parenthetical “on top of (or instead of, TBD) the original transcript” is settled by Decision 10: each chained step sees only the previous step’s output.

## Requirements

### Requirement: Recipe-graph executor
`vd-postprocess` MUST turn named `ArtifactRef` inputs plus user recipes, and an optional runner override, into derived artifacts.

#### Scenario: Both surfaces
- **WHEN** the user runs the CLI or the Executor schedules `use: postprocess`
- **THEN** the same binary and library run the recipe graph

#### Scenario: No built-in recipes
- **WHEN** the user expects a built-in summary, tasks, jira, or decisions mode
- **THEN** the tool has no such mode
- **AND** those names exist only as recipe files the user or company owns

#### Scenario: Illustrative packs
- **WHEN** different companies ship recipe packs on the same binary
- **THEN** the documented examples are `meeting-summary`, `engineering-rfc`, and `medical-report`
- **AND** the CLI stays unchanged and only the recipe pack changes

#### Scenario: MCP submits a step
- **WHEN** MCP or `vd-srv` requests postprocess
- **THEN** it submits a Job step
- **AND** it does not own a runner SDK and does not implement runner clients

### Requirement: Run command
`vd-postprocess run` SHALL apply one or more recipe graphs to named `ArtifactRef` inputs.

#### Scenario: Run
- **WHEN** the user invokes `vd-postprocess run` with at least one input and at least one recipe
- **THEN** those recipe graphs are applied

### Requirement: Config command
`vd-postprocess config` SHALL expose defaults such as runner and progress.

#### Scenario: Config command present
- **WHEN** the user needs runner or progress defaults
- **THEN** they use `vd-postprocess config`

### Requirement: Planned validate command
The planned `vd-postprocess validate` command SHALL check recipe documents without invoking a runner.

#### Scenario: Validate
- **WHEN** the planned `validate` command is invoked
- **THEN** recipe documents are checked and no runner is invoked

### Requirement: Planned run shorthand
The planned shorthand SHALL treat named `--input` or `--recipe` without a subcommand as `run`.

#### Scenario: Insert run
- **WHEN** the planned shorthand passes `--input` or `--recipe` without a subcommand
- **THEN** `run` is inserted

### Requirement: Runner resolution priority
Runner resolution MUST follow `CLI > Job > Config > Recipe` on every surface.

#### Scenario: Compact order
- **WHEN** CLI, Job, config, and the recipe default disagree
- **THEN** the CLI wins, then the Job, then config, then the recipe default

#### Scenario: Architecture order
- **WHEN** a run resolves a runner before building the ExecutionPlan
- **THEN** the order is CLI, then Job, then config, then recipe default

### Requirement: Node runner pin
A graph node that sets `runner` SHALL pin that node, and a node that omits `runner` inherits the resolved recipe default.

#### Scenario: Omitted runner
- **WHEN** a graph node omits `runner`
- **THEN** it inherits the recipe default after `CLI > Job > Config > Recipe`

#### Scenario: Explicit node runner
- **WHEN** a graph node sets its own `runner`
- **THEN** the Job or CLI house default does not replace that pin

### Requirement: Input flag
`--input` SHALL be a repeatable `name=path` or `name.artifact=…` `ArtifactRef`, supplied at least once.

#### Scenario: Name equals path
- **WHEN** the user passes `--input meeting=meeting.json`
- **THEN** the binding is `{ artifact: <path-or-id> }` for that name

#### Scenario: Explicit artifact form
- **WHEN** the user passes `--input transcript.artifact=out.txt` or `--input meeting.artifact=meeting.json`
- **THEN** the artifact field is set explicitly

#### Scenario: At least one
- **WHEN** `run` is invoked with no `--input` and no `-i` binding
- **THEN** the command fails because an input is required

### Requirement: Short input flag
`-i` SHALL be optional sugar for a single anonymous or default binding.

#### Scenario: One input convenience
- **WHEN** only one input is needed and the user passes `-i FILE`
- **THEN** that file maps to a default binding
- **AND** the binding is convenience, not the ArtifactRef model

### Requirement: Recipe flag
`--recipe` / `-r` SHALL be a repeatable recipe path, with at least one recipe present.

#### Scenario: Repeated recipes
- **WHEN** the user passes `--recipe ./summary.yaml` and `--recipe ./tasks.yaml`
- **THEN** both recipe paths are applied

#### Scenario: Missing recipe
- **WHEN** no `--recipe` is passed
- **THEN** the command fails

### Requirement: Output directory flag
`--output-dir` / `-d` SHALL be the base directory for relative recipe output paths, defaulting to the current working directory or recipe directories.

#### Scenario: Relative outputs
- **WHEN** a recipe output path is relative
- **THEN** it resolves under `--output-dir` when set
- **AND** otherwise under the current working directory or the recipe directories

### Requirement: Runner flag
`--runner` SHALL override the recipe default runner under the priority `CLI > Job > Config > Recipe`.

#### Scenario: Ollama override
- **WHEN** the user passes `--runner ollama` and `--model qwen3` for a recipe written for another backend
- **THEN** that invoke uses runner `ollama` and model `qwen3`
- **AND** the recipe body and graph stay the same

### Requirement: Provider alias
In v0, `--provider` MUST remain an alias of `--runner` until the rename lands.

#### Scenario: Alias accepted
- **WHEN** a v0 command passes `--provider`
- **THEN** it is read as `--runner`

### Requirement: Model flag
`--model` / `-m` SHALL set the model id when the runner needs one.

#### Scenario: Model
- **WHEN** the user passes `-m` or `--model`
- **THEN** that id is the model for a runner that needs one

### Requirement: Var flag
`--var` SHALL be repeatable `key=value` pairs that set recipe variables and do not set secrets.

#### Scenario: Variables
- **WHEN** the user passes `--var audience=Executives` and `--var language=Russian`
- **THEN** those keys override recipe variables
- **AND** they are not secret material

### Requirement: Dry-run flag
`--dry-run` SHALL emit the ExecutionPlan only, without invoking a runner.

#### Scenario: Plan then stop
- **WHEN** the user passes `--dry-run`
- **THEN** the ExecutionPlan is emitted and no `ExecutionRunner` is invoked

### Requirement: JSON flag
`--json` together with `--dry-run` SHALL emit the plan as JSON.

#### Scenario: Plan JSON
- **WHEN** the user passes `--dry-run --json`
- **THEN** stdout is the ExecutionPlan JSON
- **AND** the JSON shows resolved runners, bindings, output paths, and parallel groups rather than a vague provider call

### Requirement: Progress flag
`--progress` SHALL default to `text` and accept `text` or `json`.

#### Scenario: Text or JSON
- **WHEN** `--progress` is omitted
- **THEN** progress mode is `text`
- **AND** `--progress json` selects JSON

### Requirement: Quiet flag
`--quiet` / `-q` SHALL disable progress.

#### Scenario: Quiet
- **WHEN** the user passes `-q` or `--quiet`
- **THEN** progress is disabled

### Requirement: Overwrite flag
`--overwrite` SHALL replace existing derived files.

#### Scenario: Replace
- **WHEN** the user passes `--overwrite` and a derived file already exists
- **THEN** that file is replaced

### Requirement: No recipes error
An empty recipe list SHALL exit 2 with the message `error: no recipes specified`, without inventing a default pack.

#### Scenario: Documented failure
- **WHEN** the user runs `vd-postprocess run --input meeting=meeting.json` with no recipe
- **THEN** the process exits 2
- **AND** the error text is `error: no recipes specified`

### Requirement: Exit code 0
The process MUST exit 0 on success or on dry-run.

#### Scenario: Success
- **WHEN** execution finishes successfully
- **THEN** the exit code is 0

#### Scenario: Dry-run success
- **WHEN** `--dry-run` prints the plan
- **THEN** the exit code is 0

### Requirement: Exit code 1
The process MUST exit 1 for runner failure, I/O failure, or schema validation failure.

#### Scenario: Runner or schema
- **WHEN** a runner fails, I/O fails, or schema validation fails
- **THEN** the exit code is 1

### Requirement: Exit code 2
The process MUST exit 2 when no recipes were given, a recipe is bad, or options are bad.

#### Scenario: Bad recipe or options
- **WHEN** recipes are missing, a recipe is invalid, or options are invalid
- **THEN** the exit code is 2

### Requirement: Exit code 3
The process MUST exit 3 when a required input artifact is missing.

#### Scenario: Missing artifact
- **WHEN** a recipe requires an input artifact that was not bound
- **THEN** the exit code is 3

### Requirement: Behavior order
A run MUST parse flags or Job options into a request of named `ArtifactRef` or InputRef inputs, reject an empty recipe list, load recipes, resolve runners, expand `foreach` when implemented, validate inputs, build the ExecutionPlan, and either print that plan or execute it.

#### Scenario: Dry-run stops after the plan
- **WHEN** `--dry-run` is set after the plan is built
- **THEN** the plan is printed and the process exits 0 without invoking `ExecutionRunner`

#### Scenario: Execute the plan
- **WHEN** the run is not a dry-run
- **THEN** nodes are scheduled, each node calls `ExecutionRunner.execute`, and `ArtifactOutput` values are registered

#### Scenario: Final code
- **WHEN** execution finishes
- **THEN** the process exits 0 or the runner, I/O, or validation code

### Requirement: Job step shape
A `use: postprocess` step SHALL name recipes under `options.recipes`, may pass `options.runner` and `options.variables`, and bind inputs as `ArtifactRef` objects.

#### Scenario: Recipes and variables
- **WHEN** a step lists `options.recipes` and `options.variables`
- **THEN** those recipes run with those variables
- **AND** an omitted runner leaves resolution to `CLI > Job > Config > Recipe`

#### Scenario: One-off runner override
- **WHEN** a step sets `runner: { type: ollama, model: qwen3 }`
- **THEN** that Job-level override applies to that invoke

#### Scenario: Named artifact inputs
- **WHEN** a step binds `transcript`, `meeting`, `context`, or `glossary`
- **THEN** each binding is an object with `artifact`
- **AND** a bare id string is not the input model

### Requirement: Several recipes per step
One postprocess step MUST be allowed to list several recipes, and independent recipes SHOULD be split across steps for clearer ids and better parallelism.

#### Scenario: Fan-out preferred
- **WHEN** summary, tasks, and jira recipes are independent
- **THEN** the preferred shape is one `use: postprocess` step per recipe
- **AND** a single step may still list several recipes

### Requirement: Recipe owns the runner
The recipe SHALL own the default runner, while the Job only selects recipes and optionally overrides that runner.

#### Scenario: Portable pack
- **WHEN** a recipe file moves between projects
- **THEN** the Job does not need to change to keep that recipe’s default runner
- **AND** the Job still only says which recipes to run

### Requirement: Recipe document blocks
A recipe document MUST be user-owned YAML or JSON with the blocks `id` and `name` for identity and UX, `runner` for the default `ExecutionRunner`, `inputs` for declared slots, `variables` for non-secret defaults, `secrets` for secret refs, `outputs` for the named derived-artifact map, and `graph` for execution nodes.

#### Scenario: Graph always present
- **WHEN** a recipe has a single node
- **THEN** that node still lives under `graph`
- **AND** the document is a portable execution graph, not only a prompt

#### Scenario: Sketch version
- **WHEN** the documented target sketch is used
- **THEN** the sketch includes `version: 1`

### Requirement: Recipe inputs
Recipe `inputs` MUST declare the slots the pack expects from the Job, including a `required` flag.

#### Scenario: Required slot
- **WHEN** an input is declared `required: true`
- **THEN** a missing binding is a missing required input
- **AND** `required: false` marks an optional slot

### Requirement: Variables versus secrets
`variables` SHALL hold plain non-secret defaults that are safe to log and show in dry-run, while `secrets` hold refs only.

#### Scenario: Override variables
- **WHEN** `--var` or Job `variables` sets `language`, `audience`, or `company`
- **THEN** those values override recipe variable defaults
- **AND** they may appear in a dry-run

#### Scenario: Secret refs
- **WHEN** a recipe declares `secrets`
- **THEN** values are refs such as `env:JIRA_TOKEN`
- **AND** later forms include `vault://` and `file:`
- **AND** plain literals are avoided in packs
- **AND** secrets are never mixed into `variables`
- **AND** secrets are not echoed in progress or the plan by default
- **AND** secret material stays in the environment or vault

### Requirement: Recipe outputs
Recipe and node `outputs` MUST be a map whose key is the logical name, with `artifact` as the Job artifact id, `type` as the coarse kind, and optional `path`, `mime`, and `schema`.

#### Scenario: Output fields
- **WHEN** an output is declared
- **THEN** `artifact` is the stable handle for downstream steps
- **AND** `type` is a coarse kind such as `markdown`, `json`, or `csv`
- **AND** `path` is an optional fixed relative path
- **AND** `mime` is optional
- **AND** `schema` is an optional JSON Schema or similar

#### Scenario: Path default
- **WHEN** `path` is omitted
- **THEN** the path is derived from the artifact id and type

### Requirement: Undeclared outputs
CLI and Job SHALL leave outputs to the recipe, and the plan registers that declared set.

#### Scenario: Recipe owns the set
- **WHEN** a plan is built
- **THEN** registered outputs are those the recipe declared

### Requirement: Graph node fields
Every graph node MUST have an `id` unique in the graph, an explicit or inherited runner, optional `needs`, an InputRef `inputs` map, `outputs`, and a runner-specific body such as `prompt` or `command`.

#### Scenario: Node id
- **WHEN** two nodes share an id in one graph
- **THEN** the graph is invalid

#### Scenario: Body
- **WHEN** a node is an LLM or process step
- **THEN** its body is runner-specific, such as `prompt` or `command`

### Requirement: Needs and parallelism
Nodes without `needs` SHALL execute in parallel, and nodes with `needs` wait until the listed upstream nodes complete.

#### Scenario: Independent nodes
- **WHEN** `summarize`, `tasks`, and `jira` omit `needs`
- **THEN** they execute in parallel

#### Scenario: Join node
- **WHEN** `pack` sets `needs: [summarize, tasks, jira]`
- **THEN** `pack` waits until those three nodes complete

### Requirement: Unified InputRef
InputRef MUST use one syntax everywhere: `{ artifact: … }` for an artifact id or path, with optional `format`, `selector`, and `segments`, or `{ from: node.output }` for an upstream node output.

#### Scenario: Artifact form
- **WHEN** an input is `{ artifact: transcript }` or includes `format: markdown`
- **THEN** it binds that artifact
- **AND** `format` is an optional projection

#### Scenario: From form
- **WHEN** an input is `{ from: extract.entities }` or `{ from: summarize.summary }`
- **THEN** it binds that upstream node’s named output

#### Scenario: No edge syntax
- **WHEN** a graph connects nodes
- **THEN** the connection is an InputRef `from` entry
- **AND** there is no separate edge syntax

#### Scenario: Two layers
- **WHEN** a recipe declares inputs and a node declares inputs
- **THEN** recipe-level inputs are what the pack expects from the Job
- **AND** node-level inputs bind those slots and/or upstream outputs

### Requirement: Foreach reserved
`foreach` SHALL stay reserved until implemented, with the documented sketch expanding one node template into N planned nodes and dry-run showing the expanded ExecutionPlan nodes.

#### Scenario: Reserved sketch
- **WHEN** the reserved sketch is read
- **THEN** a node may set `foreach` with `artifact: participants/*` or a binding name
- **AND** prompt text may use `item.id` and `item.transcript`
- **AND** an output artifact may be `note-{{ item.id }}`
- **AND** the exact shape hardens at implementation
- **AND** a planned node id may be suffixed when foreach expands

### Requirement: ExecutionPlan object
The ExecutionPlan SHALL be built before any invoke, be what `--dry-run` emits, and be what execute consumes, with `nodes` and `outputs`.

#### Scenario: Plan is the run
- **WHEN** a run executes
- **THEN** it consumes the ExecutionPlan rather than a side log

### Requirement: ExecutionNode fields
Each plan node MUST include a unique `id`, a fully resolved `runner`, `needs`, `inputs` as a map of InputRef values, a `body`, and `outputs`.

#### Scenario: Resolved node
- **WHEN** the plan is emitted
- **THEN** each node’s runner is fully resolved
- **AND** `body` is one of prompt, command, HTTP, MCP, or a further runner body
- **AND** foreach may suffix `id` so it stays unique in the plan

### Requirement: ArtifactOutput fields
Each planned `ArtifactOutput` MUST include `artifact`, `type`, and `path`, plus optional `mime` and `schema`.

#### Scenario: Output record
- **WHEN** the plan lists an output
- **THEN** it carries the artifact id, the type such as markdown or json, and a path
- **AND** mime and schema are optional

### Requirement: InputRef plan forms
A plan InputRef MUST be either an artifact reference (`artifact`, optional `format`, and the documented selector and segments) or a `from` reference (`node` and `output`).

#### Scenario: Artifact or from
- **WHEN** a plan input is stored
- **THEN** it is an artifact form or a from-node form

### Requirement: ExecutionRunner contract
Product name Runner MUST map to the `ExecutionRunner` contract: `execute` takes a node and a run context and returns a node result or a postprocess error.

#### Scenario: Invoke
- **WHEN** a planned node runs
- **THEN** its resolved runner’s `execute` is called with that node and the run context

### Requirement: LLM runner family
The LLM runner family MUST include `openai`, `anthropic`, `gemini`, `ollama`, `qwen`, and `gigachat`.

#### Scenario: LLM types
- **WHEN** a runner type is an LLM type
- **THEN** the documented type strings include `openai`, `anthropic`, `gemini`, `ollama`, `qwen`, and `gigachat`

### Requirement: Process runner family
The process runner family MUST map `process`, `python`, and `bash` to `ProcessRunner`.

#### Scenario: Process types
- **WHEN** `runner.type` is `process`, `python`, or `bash`
- **THEN** the implementation family is `ProcessRunner`
- **AND** a process runner may carry `command`

### Requirement: Service runner family
The service runner family SHALL map `http` to `HttpRunner`, `mcp` to `McpRunner`, and `grpc` to that same service family.

#### Scenario: Service types
- **WHEN** `runner.type` is `http`, `grpc`, or `mcp`
- **THEN** it belongs to the service family
- **AND** an MCP runner may carry `tool`, such as `jira.create`

### Requirement: Future runner family
Future runner types MUST reserve `wasm` and `plugin`.

#### Scenario: Reserved future types
- **WHEN** the catalog lists future families
- **THEN** the documented types include `wasm` and `plugin`

### Requirement: Stub runner
CI runner type `stub` SHALL map to `StubRunner`, and v0 defaults the runner to `stub`.

#### Scenario: CI default
- **WHEN** a CI or dry pipeline uses the v0 default runner
- **THEN** the runner type is `stub`

### Requirement: v0 unwired runners
v0 SHALL leave OpenAI, Ollama, process, HTTP, and MCP runners typed but not wired, while the registry recognizes `openai`, `anthropic`, `gemini`, `ollama`, `qwen`, and `gigachat` and returns `Unavailable` for every recognized type except `stub`.

#### Scenario: Unavailable types
- **WHEN** v0 validates a non-stub recognized runner type
- **THEN** the result is `Unavailable`
- **AND** OpenAI, Ollama, process, HTTP, and MCP stay unwired

### Requirement: RunnerSpec fields
`RunnerSpec` MUST carry `type`, `model`, `command`, `temperature`, `url`, `tool`, and `options`.

#### Scenario: Spec fields
- **WHEN** a runner is specified
- **THEN** it may set those RunnerSpec fields
- **AND** the documented OpenAI sketch may set `temperature: 0.2` and `model: gpt-5`

### Requirement: Naming migration
New APIs and product docs MUST say Runner and `ExecutionRunner`, while older flags may still say `provider` or `ExecutionProvider` until renamed, for the same concept.

#### Scenario: Same concept
- **WHEN** v0 still shows a provider name
- **THEN** it denotes the runner
- **AND** config key `provider.type` is the v0 alias of `runner.type`

### Requirement: Config subcommands
`vd-postprocess config` MUST support `list`, `get`, `set`, and `path`.

#### Scenario: Runner type commands
- **WHEN** the user runs `vd-postprocess config list`, `vd-postprocess config get runner.type`, `vd-postprocess config set runner.type ollama`, or `vd-postprocess config path`
- **THEN** config is listed, `runner.type` is read or set, or the config path is shown

### Requirement: Config key runner.type
`runner.type` SHALL be the config layer in `CLI > Job > Config > Recipe`, with `provider.type` as its v0 alias and no separate default beyond that layer.

#### Scenario: Config layer
- **WHEN** CLI and Job omit a runner and config sets `runner.type`
- **THEN** that config value beats the recipe default

### Requirement: Config key runner.model
`runner.model` SHALL be the default model when a runner needs one.

#### Scenario: Default model
- **WHEN** config sets `runner.model` and the resolved runner needs a model
- **THEN** that model is the default

### Requirement: Config key progress
Config key `progress` MUST default to `text`.

#### Scenario: Progress default
- **WHEN** `progress` is unset in config
- **THEN** the progress mode is `text`

### Requirement: Config file location
Config MUST be read from `$VD_POSTPROCESS_CONFIG` or the platform config directory.

#### Scenario: Location
- **WHEN** the CLI loads postprocess defaults
- **THEN** it uses `$VD_POSTPROCESS_CONFIG` when set
- **AND** otherwise the platform config directory

### Requirement: Secrets not stored in packs
Recipe packs SHALL reference secrets through `secrets` plus the environment or vault, and not commit plain secret values.

#### Scenario: Refs only in packs
- **WHEN** a pack needs a token
- **THEN** it stores a ref, not a plain value

### Requirement: CLI matches capability
CLI flags and Job `options` MUST express the same postprocess options.

#### Scenario: Same request
- **WHEN** recipes, runner override, and variables are given as flags or as Job options
- **THEN** both surfaces build the same kind of request

### Requirement: Normal DAG capability
`postprocess` MUST be a normal DAG node with the same scheduling as every other capability, not a step glued to the end of a pipeline.

#### Scenario: Fan-out
- **WHEN** one transcript feeds summary, tasks, and jira postprocess steps
- **THEN** those steps share inputs and run concurrently when ready
- **AND** no special Executor rule applies

#### Scenario: Placement
- **WHEN** a planner places postprocess
- **THEN** a linear tail after `fix-*` is allowed
- **AND** a meeting Job may place it after `meeting-merge` or in parallel with other branches
- **AND** `vd-meeting` does not hard-code summary or tasks

### Requirement: Boundaries
`vd-postprocess` MUST load recipes, plan the graph, invoke runners, and write or register derived artifacts.

#### Scenario: Owns the graph
- **WHEN** a postprocess step runs
- **THEN** this component loads recipes, builds the plan, invokes runners, and registers derived artifacts

### Requirement: Never owns product modes
`vd-postprocess` SHALL ship no built-in summary, tasks, or jira recipes, invent no recipes when none were given, assume not every runner is an LLM, keep the default runner on the recipe, leave the Meeting Model and diarization alone, and not replace `fix-*`.

#### Scenario: Empty stays empty
- **WHEN** no recipes were given
- **THEN** the tool errors instead of inventing a pack

#### Scenario: Portable default
- **WHEN** a recipe is valid
- **THEN** its default runner travels with the recipe
- **AND** the Job is not the only place that default exists

### Requirement: Platform model
The process layer MUST be three executors: `vd-preprocess` runs a filter graph over media, `vd-pipeline` runs a capability DAG, and `vd-postprocess` runs a recipe graph over artifacts.

#### Scenario: Levels
- **WHEN** the platform model is described
- **THEN** builders are the `vd-pipeline` CLI, `vd-meeting`, MCP, and `vd-srv`
- **AND** capabilities are `preprocess`, `transcribe`, `prepare-context`, `fix-*`, `diarize`, `meeting-merge`, and `postprocess`
- **AND** one Job Executor runs that capability DAG for CLI, MCP, and `vd-srv`
- **AND** artifacts are the only data exchange between steps

#### Scenario: Twin leaves
- **WHEN** the leaf executors are compared
- **THEN** preprocess’s unit of work is a filter run by a media provider
- **AND** postprocess’s unit of work is a recipe-graph node run by an `ExecutionRunner`
- **AND** a later product feature is a new capability or artifact type, not a fourth unrelated executor

### Requirement: Terminology
Inside a recipe the spec SHALL say graph and nodes, and reserve the word Workflow for Job DAGs and planners.

#### Scenario: Recipe wording
- **WHEN** a recipe’s internals are named
- **THEN** they are a graph of nodes
- **AND** Recipe is the product name

### Requirement: Proposed prompt folder
The proposed prompt-file flow MUST read prompt files from a `prompts/` folder next to the audio, with no `.prompt.md` suffix.

#### Scenario: Folder scopes intent
- **WHEN** prompt files are discovered
- **THEN** they are read from `prompts/`
- **AND** a file is not required to use a `.prompt.md` suffix

### Requirement: Proposed prompt filenames
A proposed prompt file SHALL be named `<name>.<provider>.md` or `<n>.<provider>.md`, with a non-default credential label adding a third dot segment such as `1.openai.personal.md`.

#### Scenario: Unnumbered name
- **WHEN** a prompt file has no leading step number
- **THEN** its name form is `<name>.<provider>.md`

#### Scenario: Numbered name
- **WHEN** a prompt file is part of a chain
- **THEN** its name form is `<n>.<provider>.md`

#### Scenario: Credential label
- **WHEN** the filename includes a third dot segment
- **THEN** that segment selects a credential label
- **AND** omitting it selects `default`

### Requirement: Proposed numbered chain order
Numbered prompt files SHALL run as a pipeline in numeric order, with leading zeros equivalent (`01.claude.md` equals `1.claude.md`) and numeric sort so `2` comes before `10`.

#### Scenario: Numeric order
- **WHEN** `prompts/` contains `1.chatgpt.md`, `2.claude.md`, and `10` with the same pattern
- **THEN** they run in numeric order
- **AND** `2` is before `10`
- **AND** `01.claude.md` is the same step number as `1.claude.md`

### Requirement: Proposed chain input
Each numbered step MUST see only the previous step’s output, with the first step reading the raw transcript, as in raw text, then the first provider, then the next provider, then the final text.

#### Scenario: Previous output only
- **WHEN** the chain is raw text, then OpenAI, then Claude
- **THEN** OpenAI reads the raw transcript
- **AND** Claude reads OpenAI’s output and not the raw transcript again

### Requirement: Proposed unnumbered parallel prompts
Unnumbered prompt files MUST run independently in parallel, one against the raw transcript, each producing its own output.

#### Scenario: Parallel outputs
- **WHEN** unnumbered prompt files are present
- **THEN** each runs on the raw transcript
- **AND** they do not wait on each other
- **AND** Decision 1’s documented output examples are `meeting.chatgpt.md` and `meeting.claude.md`
- **AND** Decision 9’s documented output form is `<name>.<provider>.md`, such as `summary.gigachat.md`

### Requirement: Proposed numbered and unnumbered coexist
A `prompts/` folder SHALL be allowed to hold a numbered chain and unnumbered files at the same time, with the two groups not interacting.

#### Scenario: Both groups
- **WHEN** `1.openai.md`, `2.claude.md`, and `summary.gigachat.md` are all present
- **THEN** the chain runs raw, then OpenAI, then Claude, then `out.md`
- **AND** `summary.gigachat.md` runs on its own against the raw transcript
- **AND** there is no merge and no implied order between the groups

### Requirement: Proposed outputs are not prompts
Generated outputs MUST NOT be picked up as prompt-file inputs on a re-run, because outputs and prompts live in different folders.

#### Scenario: Re-run
- **WHEN** a later run discovers prompt files
- **THEN** it reads `prompts/`
- **AND** it does not treat generated outputs as prompt inputs

### Requirement: Proposed duplicate step numbers
Two prompt files that share a leading step number SHALL fail planning with the message `duplicate step number 1 — rename one file` for step 1, without guessing an order or running those files in parallel.

#### Scenario: Duplicate 1
- **WHEN** `1.openai.md` and `1.claude.md` are both present
- **THEN** planning fails
- **AND** the message is `duplicate step number 1 — rename one file`

### Requirement: Proposed cloud config layering
Cloud provider config MUST use git-style layering: global `~/.config/voxdecoder/config.json` or the per-OS equivalent, and local `voxdecoder.config.json` next to `.voxdecoder/`, with the local file overriding the same-named global key.

#### Scenario: Local wins
- **WHEN** the same key exists in the global file and in `voxdecoder.config.json`
- **THEN** the local value overrides the global value

#### Scenario: Gitignored credentials
- **WHEN** the local config file is created
- **THEN** it is gitignored by default because it holds credentials

### Requirement: Proposed providers key
Custom and built-in provider registration MUST live under one `providers` key whose entry shape is `model`, `url`, `options`, and `credentials`, reusing `RunnerSpec`.

#### Scenario: Entry shape
- **WHEN** `providers` contains a type
- **THEN** that entry may set `model`, `url`, `options`, and `credentials`
- **AND** there is no separate top-level secrets key for these credentials

#### Scenario: Custom or built-in name
- **WHEN** the type name is a custom endpoint or a built-in name such as `openai`, `anthropic`, or `gigachat`
- **THEN** a built-in name overrides that provider’s model, url, or credentials without redefining the whole provider
- **AND** a custom name is a self-hosted endpoint or proxy

### Requirement: Proposed credential labels
Each provider type MUST support multiple credentials as named labels in `credentials`, including `default`.

#### Scenario: Two accounts
- **WHEN** `credentials` contains `default` and another label
- **THEN** both are available for that provider type
- **AND** a prompt filename’s third segment selects the non-default label

### Requirement: Proposed credential resolution
Credential lookup MUST prefer environment variable `VOXDECODER_<TYPE>_API_KEY` for the default slot only, then `providers.<type>.credentials.<label>` or `default` from the local config, then the global config.

#### Scenario: Environment default slot
- **WHEN** `VOXDECODER_<TYPE>_API_KEY` is set
- **THEN** it supplies the default-slot secret
- **AND** there is no environment variable per credential label

#### Scenario: File label
- **WHEN** the environment variable is not used for the selected label
- **THEN** the label is read from local `voxdecoder.config.json` and then from the global file

### Requirement: Proposed credentials are not logged
Credential values MUST NOT be echoed in logs or progress output.

#### Scenario: Silent secrets
- **WHEN** a cloud run logs progress
- **THEN** credential values are omitted

### Requirement: Proposed wired cloud providers
The proposed wiring SHALL implement real HTTP request and response handling for OpenAI, Anthropic, and GigaChat, and leave `gemini`, `qwen`, and `ollama` as `Unavailable` until requested.

#### Scenario: Three real providers
- **WHEN** the proposed cloud postprocess is built
- **THEN** `openai`, `anthropic`, and `gigachat` perform real HTTP
- **AND** `gemini`, `qwen`, and `ollama` stay `Unavailable`

### Requirement: Proposed egress consent
Before a cloud run, the wizard SHALL say explicitly that the transcript will be sent to the named provider, using the form `this will send the transcript to OpenAI`, and not ask only `run postprocessing?`.

#### Scenario: Named provider
- **WHEN** the wizard is about to send a transcript to OpenAI
- **THEN** it states `this will send the transcript to OpenAI`
- **AND** consent is required before the run

### Requirement: Proposed reuse of vd-postprocess
The proposed cloud pass SHALL reuse `vd-postprocess` directly, add no new binary or capability, and keep `vd-fix-ai` Ollama-only.

#### Scenario: Glue in front
- **WHEN** prompt files are discovered and consent is collected
- **THEN** that glue sits in front of `vd-postprocess`, likely in the `vd-audio` CLI, in the same way materials and named contexts are discovered
- **AND** `vd-fix-ai` is not extended for cloud providers

### Requirement: Output directory scope
User-visible finals MUST go to `out/`. Cloud provider scratch MAY use `.voxdecoder/work/`.

#### Scenario: User-visible finals
- **WHEN** a run writes a user-visible final
- **THEN** that final is written under `out/`

#### Scenario: Cloud provider scratch
- **WHEN** a cloud provider needs scratch files
- **THEN** those scratch files may use `.voxdecoder/work/`
