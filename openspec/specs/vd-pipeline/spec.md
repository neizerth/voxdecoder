# vd-pipeline Specification

## Purpose

`vd-pipeline` is the universal Job Executor: one DAG of capabilities and named artifacts for the CLI, `vd-meeting`, `vd-srv`, and MCP. Builders only build or submit a Job. The Executor schedules it. Callers depend on the Job document, not on how a capability is implemented.

Status: implemented. `vd-audio` exists and is the Runtime entrypoint. `vd-pipeline run` remains the direct local executor.

Default stage files go to `out/` next to the input (ADR 0023). The resume cache is `$VD_HOME/cache/{key}`. `.voxdecoder/work/` is not the default stage folder.

The default audio capability order is `preprocess`, `transcribe`, `prepare-context`, `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, `fix-layout`, then an optional raw snapshot, then optional `fix-ai`.

Sources: `src/cli/process/vd-pipeline/cli.md`, `docs/adr/0017-job-scoped-workspaces-and-interactive-local-run.md`, `docs/adr/0023-transparent-output-layout.md`.

## Requirements

### Requirement: Universal Job Executor
The product MUST be one Job Executor that runs a DAG of capabilities and named artifacts for the CLI, `vd-meeting`, `vd-srv`, and MCP.

#### Scenario: Builders only produce a Job
- **WHEN** the CLI, a Job file, `vd-meeting`, MCP, or `vd-srv` starts work
- **THEN** it only builds or submits a Job document
- **AND** the Executor runs that Job without depending on which builder authored it

#### Scenario: Layer roles
- **WHEN** a run is described by layer
- **THEN** Job builders (`vd-pipeline` CLI, `vd-meeting`, MCP, `vd-srv`) map UX or domain input to a Job document
- **AND** the Job is a YAML or JSON DAG of capabilities plus named artifacts
- **AND** the Executor schedules ready steps, binds capabilities, and registers artifacts

### Requirement: No separate standard-mode runtime
`vd-pipeline -i meeting.ogg` MUST only build the default linear Job and then run the same Executor.

#### Scenario: Shorthand still uses the Executor
- **WHEN** the user runs `vd-pipeline -i FILE`
- **THEN** that command is equivalent to `vd-pipeline run -i FILE`
- **AND** there is no second runtime beside the Job graph

### Requirement: Meeting jobs use the same Executor
`vd-meeting` MUST only build a meeting DAG Job and submit it to this Executor.

#### Scenario: Larger meeting DAG
- **WHEN** `vd-meeting` builds N track cleanups in parallel with diarize and then meeting-merge
- **THEN** it submits that Job to this Executor

### Requirement: Run command
`vd-pipeline run` SHALL build or load a Job and then execute it.

#### Scenario: Run with an input
- **WHEN** the user runs `vd-pipeline run -i meeting.ogg`
- **THEN** the CLI builds or loads the Job and the Executor runs it

### Requirement: Config command
`vd-pipeline config` SHALL expose Executor and CLI defaults.

#### Scenario: Config overview
- **WHEN** the user needs Executor or CLI defaults
- **THEN** they use the `vd-pipeline config` command

### Requirement: Binary name
The installed binary MUST remain named `vd-pipeline`.

#### Scenario: Product name versus binary name
- **WHEN** a user invokes the Executor from a shell
- **THEN** the command name is `vd-pipeline`
- **AND** the product being invoked is the Executor

### Requirement: Input flag
`--input` / `-i` SHALL map an audio or video path to Job `input.audio` and be required unless a Job file is given.

#### Scenario: Required without a Job file
- **WHEN** `vd-pipeline run` is invoked without a Job file and without `-i` / `--input`
- **THEN** the CLI fails because input is missing

#### Scenario: Flag mapping
- **WHEN** the user passes `-i meeting.ogg` or `--input meeting.ogg`
- **THEN** the Job’s `input.audio` is `meeting.ogg`

### Requirement: ASR engine flag
`--asr` SHALL set `steps[transcribe].options.engine` and default to `gigaam`.

#### Scenario: Default engine
- **WHEN** `--asr` is omitted on a CLI-built Job
- **THEN** the transcribe engine is `gigaam`

#### Scenario: Explicit engine
- **WHEN** the user passes `--asr gigaam`
- **THEN** `steps[transcribe].options.engine` is `gigaam`

### Requirement: ASR value gigaam
`--asr gigaam` MUST select capability `use: transcribe` with `options.engine: gigaam`.

#### Scenario: Gigaam mapping
- **WHEN** the CLI builds a Job with `--asr gigaam`
- **THEN** the transcribe step uses `transcribe` and `engine: gigaam`

### Requirement: ASR value whisper reserved
`--asr whisper` MUST select `use: transcribe` with `engine: whisper` and exit 2 until whisper is available.

#### Scenario: Reserved engine
- **WHEN** the user selects whisper before that engine exists
- **THEN** the process exits 2

### Requirement: Model flag
`--model` / `-m` SHALL set `steps[transcribe].options.model` when the flag is present.

#### Scenario: Model passed through
- **WHEN** the user passes `-m v3_e2e_ctc` or `--model v3_e2e_ctc`
- **THEN** `steps[transcribe].options.model` is `v3_e2e_ctc`

### Requirement: Device flag
`--device` SHALL set `steps[transcribe].options.device` to `cpu`, `metal`, `cuda`, or `auto`, limited to what the ASR binary accepts.

#### Scenario: Device values
- **WHEN** the user passes `--device metal`
- **THEN** `steps[transcribe].options.device` is `metal`
- **AND** accepted device tokens are `cpu`, `metal`, `cuda`, and `auto`

### Requirement: Flash flag
`--flash` SHALL default off and, when set, set `steps[transcribe].options.flash` for CUDA / non-mac `vd-gigaam` only.

#### Scenario: Omitted flash
- **WHEN** `--flash` is omitted
- **THEN** flash stays off and the live default Job includes flash only if the flag was set

#### Scenario: Flash set
- **WHEN** the user sets `--flash` on CUDA or non-mac `vd-gigaam`
- **THEN** `steps[transcribe].options.flash` is set

### Requirement: Docs flag
`--docs` SHALL set Job `context.docs` for the always-on `prepare-context` step, defaulting to `.` when the flag is omitted and context-folder detection does not apply.

#### Scenario: Explicit docs root
- **WHEN** the user passes `--docs ./docs`
- **THEN** Job `context.docs` is `./docs`

#### Scenario: Documented default
- **WHEN** `--docs` is omitted and no `context/` folder is auto-detected
- **THEN** `context.docs` is `.`

### Requirement: Output directory flag
`--output-dir` / `-d` SHALL set Job `output.dir`.

#### Scenario: Output dir mapping
- **WHEN** the user passes `-d` or `--output-dir`
- **THEN** the Job’s `output.dir` is that path
- **AND** the target default Job includes `output.dir` only if `-d` was set

### Requirement: Working directory flag
`--working-dir` SHALL set Job `working_dir`, default to the current working directory, and resolve relative paths from that directory.

#### Scenario: Default working directory
- **WHEN** `--working-dir` is omitted
- **THEN** `working_dir` is the current working directory

#### Scenario: Explicit working directory
- **WHEN** the user passes `--working-dir`
- **THEN** Job `working_dir` is that path and relative paths resolve there

### Requirement: Dry-run flag
`--dry-run` SHALL print the resolved Job and exit without execution.

#### Scenario: No execution
- **WHEN** the user passes `--dry-run` on a Job that passes validation
- **THEN** the resolved Job is printed and the Executor does not run steps

### Requirement: JSON flag
`--json` together with `--dry-run` SHALL write the Job document to stdout.

#### Scenario: JSON requires dry-run
- **WHEN** the user passes `--dry-run --json`
- **THEN** the Job document is written to stdout using the Job schema

### Requirement: Progress flag
`--progress` SHALL default to `text` and accept `text` or `json` on stderr as UI-only progress with no timings.

#### Scenario: Default text progress
- **WHEN** `--progress` is omitted and quiet is not set
- **THEN** progress is `text` on stderr

#### Scenario: JSON progress
- **WHEN** the user passes `--progress=json` or `--progress json`
- **THEN** progress events are JSON on stderr
- **AND** progress carries no timings

### Requirement: Quiet flag
`--quiet` / `-q` SHALL disable progress.

#### Scenario: Quiet
- **WHEN** the user passes `-q` or `--quiet`
- **THEN** progress is disabled

### Requirement: Continue on error flag
`--continue-on-error` SHALL default off and, when set, keep going after a failed step.

#### Scenario: Default stops
- **WHEN** `--continue-on-error` is omitted
- **THEN** the Executor stops on a failed step

#### Scenario: Flag keeps going
- **WHEN** `--continue-on-error` is set
- **THEN** later steps still run after a failed step

### Requirement: Overwrite flag
`--overwrite` SHALL be the default for steps that support overwrite when the flag is set.

#### Scenario: Overwrite passed
- **WHEN** the user passes `--overwrite`
- **THEN** steps that support overwrite use that default

### Requirement: Report flag
`--report` SHALL write ExecutionReport JSON to the given path.

#### Scenario: Report path
- **WHEN** the user runs `vd-pipeline run job.yaml --report report.json`
- **THEN** ExecutionReport JSON is written to `report.json`

### Requirement: Report directory flag
`--report-dir` SHALL write `report.json` and `resolved-job.json` into the given directory.

#### Scenario: Report directory contents
- **WHEN** the user runs `vd-pipeline run job.yaml --report-dir ./out`
- **THEN** `./out/report.json` and `./out/resolved-job.json` are written

### Requirement: Report flags exclusive of each other and of dry-run
`--report` and `--report-dir` MUST be mutually exclusive and require a real run rather than `--dry-run`.

#### Scenario: Both report flags
- **WHEN** a command passes both `--report` and `--report-dir`
- **THEN** the combination is rejected

#### Scenario: Report on dry-run
- **WHEN** `--report` or `--report-dir` is combined with `--dry-run`
- **THEN** the combination is rejected because those flags require a real run

### Requirement: Max parallel flag
`--max-parallel` SHALL cap concurrent ready steps and default to the config value or `1`.

#### Scenario: Default concurrency
- **WHEN** `--max-parallel` is omitted and config does not override it
- **THEN** the cap is `1`

#### Scenario: Explicit cap
- **WHEN** the user passes `--max-parallel`
- **THEN** that value caps concurrent ready steps

### Requirement: Job file input
A Job file MUST be accepted as `.yaml`, `.yml`, or `.json`, including via `-f` / `--file`.

#### Scenario: Positional Job file
- **WHEN** the user runs `vd-pipeline run job.yaml`
- **THEN** the Job is loaded from that file

#### Scenario: File flag
- **WHEN** the user passes `-f` or `--file` with a Job path
- **THEN** the Job is loaded from that path

### Requirement: Job file and input are exclusive
A Job file combined with `-i` MUST be rejected with exit 2.

#### Scenario: Mixed sources
- **WHEN** a command passes both a Job file and `-i`
- **THEN** the process exits 2

### Requirement: Single Job schema
Files, `--dry-run --json`, builders such as `vd-meeting`, and MCP SHALL share one Job schema, with JSON the same tree as YAML.

#### Scenario: One document shape
- **WHEN** a Job is loaded from YAML, loaded from JSON, or printed by `--dry-run --json`
- **THEN** it uses schema version `1` and the same workflow tree

### Requirement: Workflow tree
`steps` MUST be a workflow tree whose entries are capability leaves (`use`) or control nodes (`sequence` / `parallel`).

#### Scenario: Capability leaf wire shape
- **WHEN** a step is a capability
- **THEN** its wire shape is an object with `use` and the step fields

#### Scenario: Sequence wire shape
- **WHEN** a node is a sequence
- **THEN** its wire shape is `{ sequence: [ …nodes ] }`

#### Scenario: Parallel wire shape
- **WHEN** a node is a parallel node
- **THEN** its wire shape is `{ parallel: [ …nodes ] }`

### Requirement: Implicit sequence
A flat list of capability leaves MUST remain valid as an implicit root sequence.

#### Scenario: Flat list
- **WHEN** `steps` is a flat list of `use` leaves
- **THEN** the Executor treats that list as a sequence

### Requirement: Recursive workflow walk
The Executor MUST walk the workflow tree recursively.

#### Scenario: Nested control nodes
- **WHEN** a sequence or parallel node contains further nodes
- **THEN** the Executor walks those children recursively

### Requirement: Parallel batching
A `parallel` node MUST run its children in batches of `max_parallel`.

#### Scenario: Batch size
- **WHEN** a parallel node has more ready children than `max_parallel`
- **THEN** those children run in batches of at most `max_parallel`

### Requirement: Job version field
`version` MUST be present and equal schema version `1`.

#### Scenario: Version present
- **WHEN** a Job document is valid
- **THEN** `version` is `1`

### Requirement: Job name field
`name` SHALL be an optional Job label.

#### Scenario: Name omitted
- **WHEN** a Job omits `name`
- **THEN** the Job is still valid

#### Scenario: Name set
- **WHEN** a Job sets `name`
- **THEN** that string is the Job label

### Requirement: Job working_dir field
`working_dir` SHALL be the optional base for relative paths.

#### Scenario: Relative paths
- **WHEN** `working_dir` is set
- **THEN** relative paths in the Job resolve from it

### Requirement: Job input field
`input` SHALL be optional Job-level inputs, including `audio`.

#### Scenario: Audio input
- **WHEN** a Job sets `input.audio`
- **THEN** that path is the Job-level audio input

### Requirement: Job context field
`context` SHALL be optional shared context, including `docs` and `assets`.

#### Scenario: Context keys
- **WHEN** a Job sets `context`
- **THEN** it may carry `docs`, `assets`, and further shared context

### Requirement: Job output field
`output` SHALL be optional output policy, including `dir`.

#### Scenario: Output dir field
- **WHEN** a Job sets `output.dir`
- **THEN** that path is the Job output directory policy

### Requirement: Job continue_on_error field
Job `continue_on_error` SHALL mean the same thing as the CLI `--continue-on-error` flag.

#### Scenario: Field defaults false in the schema example
- **WHEN** a Job sets `continue_on_error: false`
- **THEN** the Executor uses the same stop-on-error policy as the CLI flag default

### Requirement: Job max_parallel field
Job `max_parallel` SHALL be the maximum number of concurrent ready steps.

#### Scenario: Field present
- **WHEN** a Job sets `max_parallel`
- **THEN** that value limits concurrent ready steps, including parallel-branch fan-out

### Requirement: Job resources field
`resources` SHALL be optional caps per resource group, including `gpu`, `cpu`, and `io`.

#### Scenario: Resource caps
- **WHEN** a Job sets `resources`
- **THEN** those caps apply to the named resource groups (`gpu`, `cpu`, `io`, and further groups)

### Requirement: Job steps field
`steps` MUST be present, with list order as declaration order and edges taken from `inputs` and `depends`.

#### Scenario: Declaration order
- **WHEN** a Job lists steps
- **THEN** the list order is declaration order
- **AND** execution edges come from `inputs` and `depends`, not from list order alone

### Requirement: Step use field
Step `use` MUST be present and name the capability.

#### Scenario: Missing use
- **WHEN** a capability leaf omits `use`
- **THEN** the Job is invalid

### Requirement: Step id field
Step `id` SHALL optionally register that step’s primary output as a named artifact.

#### Scenario: Id registers the primary artifact
- **WHEN** a step sets `id`
- **THEN** the primary output is registered under that artifact id

### Requirement: Step name field
Step `name` SHALL be an optional human label that is omitted when unset and is never used for wiring.

#### Scenario: Name is not an artifact id
- **WHEN** a later step needs the previous output
- **THEN** it references `id`
- **AND** it does not reference `name`

#### Scenario: Unset name omitted
- **WHEN** a step has no human label
- **THEN** `name` is omitted rather than sent as an empty label

### Requirement: Step inputs field
`inputs` SHALL be a list of artifact ids or filesystem paths.

#### Scenario: List of refs
- **WHEN** a step sets `inputs`
- **THEN** each entry is an artifact id or a filesystem path

### Requirement: Artifact reference classification
A reference SHALL be a filesystem path when it contains a path separator or a known media or document extension (`wav`, `mp3`, `txt`, and further extensions), and otherwise an artifact id, including ids such as `alice.transcript` and `room.prepared`.

#### Scenario: Path by separator or extension
- **WHEN** an input token contains a path separator or a known media or document extension
- **THEN** it resolves as a filesystem path

#### Scenario: Dotted artifact id
- **WHEN** an input token is `alice.transcript` or `room.prepared`
- **THEN** it stays an artifact id

### Requirement: Step input sugar
`input` SHALL be sugar for a single-entry `inputs` list.

#### Scenario: Single input sugar
- **WHEN** a step sets `input`
- **THEN** that value is the sole entry of `inputs`

### Requirement: Step outputs field
`outputs` SHALL be a map of extra artifact name to path, and the implementation MAY fill paths.

#### Scenario: Extra names
- **WHEN** a step sets `outputs`
- **THEN** each map key is an additional artifact name
- **AND** the implementation may fill in the paths

### Requirement: Step output sugar
`output` SHALL be sugar or an explicit path for the primary output.

#### Scenario: Primary output path
- **WHEN** a step sets `output`
- **THEN** that value is the primary output path

### Requirement: Step produces field
`produces` SHALL list published artifact names, falling back to `id` and `outputs` when omitted.

#### Scenario: Explicit produces
- **WHEN** a step sets `produces`
- **THEN** those names are the published artifacts

#### Scenario: Produces omitted
- **WHEN** a step omits `produces`
- **THEN** publication falls back to `id` and `outputs`

### Requirement: Step consumes field
`consumes` SHALL list required artifact names, falling back to `inputs` or linear sugar when omitted.

#### Scenario: Explicit consumes
- **WHEN** a step sets `consumes`
- **THEN** those artifact names are required

#### Scenario: Consumes omitted
- **WHEN** a step omits `consumes`
- **THEN** required artifacts fall back to `inputs` or the linear-chain sugar

### Requirement: Step depends field
`depends` SHALL list extra step ids that must finish first, as ordering without data.

#### Scenario: Ordering edge
- **WHEN** a step sets `depends: [step-x]`
- **THEN** it waits until the step with id `step-x` completes
- **AND** that wait does not by itself pass an artifact

### Requirement: Step skip field
`skip: true` SHALL skip that step.

#### Scenario: Skip
- **WHEN** a step sets `skip: true`
- **THEN** the step is skipped

### Requirement: Step resource field
`resource` SHALL name the resource group for that step, including `gpu`, `cpu`, and `io`.

#### Scenario: Step resource group
- **WHEN** a step sets `resource`
- **THEN** the step uses that resource group when leasing a slot

### Requirement: Step options field
`options` SHALL hold implementation-specific knobs only.

#### Scenario: Knobs stay in options
- **WHEN** a capability needs engine, model, device, filters, or other implementation knobs
- **THEN** those knobs are under `options`
- **AND** reserved step fields (`id`, `name`, `inputs`, `outputs`, `depends`, and the other step fields) stay free of those knobs

### Requirement: Linear chain input default
Omitting `inputs` and `input` on a linear chain MUST bind the step to the previous step’s primary output.

#### Scenario: Compat sugar
- **WHEN** a flat linear chain omits `inputs` and `input` on a later step
- **THEN** that step consumes the previous step’s primary output

### Requirement: Use names an action
`use` MUST name an action, not a binary.

#### Scenario: Callers submit the action
- **WHEN** a builder adds a step
- **THEN** it sets `use` to a capability name
- **AND** the bound binary is an implementation detail of that action

### Requirement: Capability preprocess
`use: preprocess` MUST mean media to prepared media through a filter chain and media providers, bound to `vd-preprocess`.

#### Scenario: Binding
- **WHEN** a step sets `use: preprocess`
- **THEN** the Executor binds it to `vd-preprocess`

### Requirement: Capability transcribe gigaam
`use: transcribe` with `engine: gigaam` SHALL mean audio or video to a transcript, bound to `vd-gigaam`, with `gigaam` as the default engine.

#### Scenario: Default transcribe binding
- **WHEN** a transcribe step uses engine `gigaam` or omits the engine on the CLI default path
- **THEN** the Executor binds it to `vd-gigaam`

### Requirement: Capability transcribe whisper
`use: transcribe` with `engine: whisper` MUST be reserved for `vd-whisper` until that engine exists.

#### Scenario: Whisper binding reserved
- **WHEN** a transcribe step sets `engine: whisper` before the implementation exists
- **THEN** the step is rejected with exit 2

### Requirement: Capability prepare-context
`use: prepare-context` MUST mean building project context (`.voxdecoder`), bound to `vd-assets`.

#### Scenario: Context binding
- **WHEN** a step sets `use: prepare-context`
- **THEN** the Executor binds it to `vd-assets`

### Requirement: Capability fix-casing
`use: fix-casing` MUST mean presentation cleanup, bound to `vd-fix-casing`.

#### Scenario: Casing binding
- **WHEN** a step sets `use: fix-casing`
- **THEN** the Executor binds it to `vd-fix-casing`

### Requirement: Capability fix-asr
`use: fix-asr` MUST mean wording and ASR repair, bound to `vd-fix-asr`.

#### Scenario: ASR-fix binding
- **WHEN** a step sets `use: fix-asr`
- **THEN** the Executor binds it to `vd-fix-asr`

### Requirement: Capability fix-terms
`use: fix-terms` MUST mean canonical terminology, bound to `vd-fix-terms`.

#### Scenario: Terms binding
- **WHEN** a step sets `use: fix-terms`
- **THEN** the Executor binds it to `vd-fix-terms`

### Requirement: Capability fix-layout
`use: fix-layout` MUST mean paragraph and block layout, bound to `vd-fix-layout`.

#### Scenario: Layout binding
- **WHEN** a step sets `use: fix-layout`
- **THEN** the Executor binds it to `vd-fix-layout`

### Requirement: Capability diarize
`use: diarize` MUST mean who spoke when, bound to `vd-diarize`, with artifact kind `timeline`.

#### Scenario: Diarize binding
- **WHEN** a step sets `use: diarize`
- **THEN** the Executor binds it to `vd-diarize`
- **AND** the artifact kind for this capability is `timeline`

#### Scenario: Epic 4 stub contract
- **WHEN** Epic 4’s diarize contract is applied
- **THEN** real backends remain TBD and the stub binder stays

### Requirement: Capability meeting-merge
`use: meeting-merge` SHALL mean an in-process merge stub that builds a Meeting Artifact from transcripts plus a timeline, writes `meeting.json`, and stays a stub until alignment lands.

#### Scenario: Stub output
- **WHEN** a meeting-merge step runs before real alignment exists
- **THEN** the in-process stub writes `meeting.json`
- **AND** the artifact kind is `meeting`

#### Scenario: Alignment still TBD
- **WHEN** Epic 5’s contract is applied
- **THEN** alignment strategies remain TBD

### Requirement: Capability postprocess
`use: postprocess` MUST mean derived artifacts through user recipes and an execution provider, bound to `vd-postprocess`, with default runner `stub` and LLM or process backends TBD.

#### Scenario: Postprocess binding
- **WHEN** a step sets `use: postprocess`
- **THEN** the Executor binds it to `vd-postprocess`
- **AND** the artifact kind is `derived`
- **AND** Epic 7 leaves providers TBD

### Requirement: Capability meeting export
Meeting export MUST stay a stub contract with artifact kind `meeting` and multi-format export TBD.

#### Scenario: Epic 6
- **WHEN** Epic 6’s contract is applied
- **THEN** multi-format meeting export remains TBD
- **AND** the artifact kind is `meeting`

### Requirement: Preprocess is a normal DAG node
`preprocess` MUST be a normal DAG node that default single-file builders place before `transcribe`, while meeting Jobs MAY attach a different chain per branch.

#### Scenario: Default placement
- **WHEN** a default single-file Job includes preprocess
- **THEN** that step is placed before `transcribe`

#### Scenario: Per-branch meeting chains
- **WHEN** a meeting Job prepares media
- **THEN** it may use one chain on participant tracks and another on the room branch
- **AND** the documented room example for diarize is normalize-only, while participant tracks may include speed

### Requirement: Target default Job shape
The CLI default Job MUST put `preprocess` first with `provider: ffmpeg` and filters `trim-silence` then `normalize`, then `transcribe` consuming `prepared`, then `prepare-context`, `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, and `fix-layout`, then an optional raw snapshot, then optional `fix-ai`.

#### Scenario: Target head
- **WHEN** the target default Job is built from `-i`, `--docs`, and `-d`
- **THEN** `input.audio` is the `-i` path
- **AND** `context.docs` is present for `--docs`
- **AND** `output.dir` is present for `-d`
- **AND** the first step is `use: preprocess`, `id: prepared`, `input: audio`, `provider: ffmpeg`, filters `trim-silence` and `normalize`
- **AND** `transcribe` consumes `prepared`

### Requirement: Live default Job shape
The live CLI default Job MUST run `preprocess`, then `transcribe` (`id: transcript`, engine from `--asr`, model from `-m`, device from `--device`, flash only if set), then `prepare-context`, then `fix-casing` with `input: transcript`, then `fix-asr`, `fix-disfluency`, `fix-terms`, and `fix-layout`, then an optional raw snapshot, then optional `fix-ai`.

#### Scenario: Live chain
- **WHEN** the CLI builds the default audio Job from `-i`
- **THEN** the steps are preprocess, transcribe, prepare-context, fix-casing, fix-asr, fix-disfluency, fix-terms, and fix-layout, then an optional raw snapshot, then optional fix-ai
- **AND** `prepare-context` runs, using `--docs` or `.`

#### Scenario: Same Job as a file
- **WHEN** the user runs `vd-pipeline run -i meeting.ogg` or the same flags with `--asr`, `-m`, and `--docs`
- **THEN** the CLI builds that default audio Job and submits it to the Executor

### Requirement: Empty docs root continues
When the resolved docs root has no text, Office, or PDF sources, prepare-context SHALL write an empty `.voxdecoder/` and the fix steps still run.

#### Scenario: Empty project context
- **WHEN** `context.docs` contains no text, Office, or PDF sources
- **THEN** the binder writes an empty `.voxdecoder/`
- **AND** `fix-*` steps still run

### Requirement: Unknown option key
An unknown `options` key for the implementation MUST exit 2.

#### Scenario: Unknown knob
- **WHEN** a step’s `options` contain a key that implementation does not accept
- **THEN** the process exits 2

### Requirement: Reserved capability gate
A reserved capability used before its implementation exists MUST exit 2.

#### Scenario: Reserved use
- **WHEN** a Job uses a capability that is still reserved
- **THEN** the process exits 2

### Requirement: Resolve before execute
The Executor MUST resolve `working_dir`, normalize singular `input` to `inputs`, and validate artifacts and the DAG, including rejecting cycles, before execution.

#### Scenario: Normalize and validate
- **WHEN** a builder has produced a Job
- **THEN** `working_dir` is resolved
- **AND** singular `input` is normalized to `inputs`
- **AND** artifacts and the DAG are validated

### Requirement: Cycle rejection
Cycles in `inputs` or `depends` MUST exit 2.

#### Scenario: Cyclic graph
- **WHEN** artifact inputs or `depends` edges form a cycle
- **THEN** the process exits 2

### Requirement: Reserved gate before dry-run exit
Reserved engines and capabilities MUST be gated before `--dry-run` can exit 0.

#### Scenario: Valid dry-run
- **WHEN** a Job passes the reserved-engine and reserved-capability gates and `--dry-run` is set
- **THEN** the Job is printed and the process exits 0

### Requirement: Schedule ready steps
The Executor MUST schedule ready steps in parallel within `max_parallel` and free resource slots, emit progress, and stop unless `continue_on_error` is set.

#### Scenario: Independent steps
- **WHEN** two steps are ready and neither waits on the other’s artifacts, `depends`, or a taken resource slot
- **THEN** they may run concurrently up to `max_parallel` and free resource slots

#### Scenario: Input edge
- **WHEN** a step has `inputs: [a, b]`
- **THEN** it waits until artifacts `a` and `b` exist

### Requirement: Run completion exit
A finished execution MUST exit 0 or the failing step’s code.

#### Scenario: Success exit
- **WHEN** execution finishes without a failing step
- **THEN** the process exits 0

#### Scenario: Failing step code
- **WHEN** a step fails and its code is used as the process result
- **THEN** the process exits with that failing step’s code

### Requirement: Exit code 0
The process MUST exit 0 on success or on a dry-run that passed validation.

#### Scenario: Success or dry-run
- **WHEN** the run succeeds or a valid dry-run finishes
- **THEN** the exit code is 0

### Requirement: Exit code 1
The process MUST exit 1 when a step fails or the Executor hits an I/O error.

#### Scenario: Step failure or executor I/O
- **WHEN** a step fails or the Executor reports I/O failure
- **THEN** the exit code is 1

### Requirement: Exit code 2
The process MUST exit 2 for a bad Job, an unknown capability, a cycle, a reserved engine, a reserved capability, or a CLI-plus-Job-file mix.

#### Scenario: Bad Job or unknown capability
- **WHEN** the Job is invalid or names an unknown capability
- **THEN** the exit code is 2

#### Scenario: Cycle or reserved feature
- **WHEN** the DAG has a cycle or uses a reserved engine or capability
- **THEN** the exit code is 2

#### Scenario: CLI and file mix
- **WHEN** a Job file is combined with `-i`
- **THEN** the exit code is 2

### Requirement: Exit code 3
The process MUST exit 3 when input is missing, the Job file is unreadable, or `-i` is missing.

#### Scenario: Missing or unreadable input
- **WHEN** input is missing, `-i` is missing, or the Job file cannot be read
- **THEN** the exit code is 3

### Requirement: Propagated implementation exit
An implementation exit code of 4 or greater MUST be propagated.

#### Scenario: Code at least 4
- **WHEN** a capability implementation exits with a code of 4 or greater
- **THEN** that code is the process exit code

### Requirement: Dry-run text listing
Text dry-run output MUST list steps with `id`, `inputs`, and engines.

#### Scenario: Text dry-run
- **WHEN** the user passes `--dry-run` without `--json`
- **THEN** the text lists each step’s `id`, `inputs`, and engines

### Requirement: Dry-run JSON document
`--dry-run --json` MUST emit the Job document in the same schema.

#### Scenario: JSON dry-run schema
- **WHEN** the user passes `--dry-run --json`
- **THEN** stdout is the Job document in the shared schema

### Requirement: Progress identity
Progress MUST always show which step is current, the index out of total (or running out of total for a DAG), and how far the current capability has gotten.

#### Scenario: Step position
- **WHEN** progress is emitted for a linear Job
- **THEN** it shows the current step and index out of total

#### Scenario: DAG position
- **WHEN** progress is emitted for a DAG
- **THEN** it shows running out of total and how far the current capability has gotten

### Requirement: Progress event sequence
Progress events on stderr MUST follow `start`, then zero or more `phase`, then `done` or `error`.

#### Scenario: Event order
- **WHEN** a step reports progress
- **THEN** stderr receives `start`, then any `phase` events, then `done` or `error`

### Requirement: Progress step field
Progress field `step` MUST be the capability `use` name.

#### Scenario: Step field
- **WHEN** a progress event includes `step`
- **THEN** the value is the capability `use` name

### Requirement: Progress id field
Progress field `id` SHALL be the artifact id when set and be omitted when unset.

#### Scenario: Id omitted
- **WHEN** the current step has no artifact id
- **THEN** the progress event omits `id`

### Requirement: Progress name field
Progress field `name` SHALL be the human label when set and be omitted when unset.

#### Scenario: Name omitted
- **WHEN** the current step has no human label
- **THEN** the progress event omits `name`

### Requirement: Progress path field
Progress field `path` MUST be the filesystem path.

#### Scenario: Path field
- **WHEN** a progress event includes `path`
- **THEN** the value is a filesystem path

### Requirement: Progress statuses
Progress status MUST be one of `pending`, `running`, `done`, `skipped`, or `failed`.

#### Scenario: Status tokens
- **WHEN** a step’s progress status is reported
- **THEN** it is `pending`, `running`, `done`, `skipped`, or `failed`

### Requirement: Progress has no timings
Progress SHALL be UI only and omit `duration_ms`.

#### Scenario: Timings stay in the report
- **WHEN** a progress event is emitted
- **THEN** it has no `duration_ms`
- **AND** timings belong to the Execution Report

### Requirement: Branch progress quiet
Branch progress SHALL stay quiet while the parent report still collects leaf timings.

#### Scenario: Parallel branches
- **WHEN** a parallel branch runs
- **THEN** branch progress stays quiet
- **AND** the parent Execution Report still collects that leaf’s timings

### Requirement: Execution report MVP shape
An Execution Report MUST be durable profiling and audit JSON, separate from progress, with `version` 1, `job`, `status`, `started_at`, `finished_at`, `duration_ms`, and `steps`.

#### Scenario: Top-level fields
- **WHEN** `--report` or `--report-dir` writes a report
- **THEN** the JSON includes `version` 1, `job`, `status`, `started_at`, `finished_at`, `duration_ms`, and `steps`

#### Scenario: Example status
- **WHEN** the documented MVP success shape is written
- **THEN** `status` may be `ok` as in the documented example

### Requirement: Execution report step fields
Each MVP report step MUST include `id`, `capability`, `status`, `started_at`, `finished_at`, `duration_ms`, `backend`, `model`, `inputs`, and `outputs`.

#### Scenario: Step object
- **WHEN** a step is recorded in the MVP report
- **THEN** the object includes `id`, `capability`, `status`, `started_at`, `finished_at`, `duration_ms`, `backend`, and `model`

#### Scenario: Step input and output sizes
- **WHEN** a report step lists inputs or outputs
- **THEN** each entry has `path` and `bytes`

### Requirement: Report phases reserved
Report field `phases` MUST stay reserved and empty until child tools feed phase telemetry.

#### Scenario: Empty phases
- **WHEN** child tools have not fed phase telemetry
- **THEN** `phases` is empty

### Requirement: Report written on step failure
When `--report` or `--report-dir` is set, the Execution Report MUST still be written if a step fails.

#### Scenario: Failure still audited
- **WHEN** a step fails and a report flag was set
- **THEN** the report file is still written

### Requirement: Extended report timings
The Epic 8 Execution Report MUST include per-step `queued_at`, `started_at`, and `finished_at`, plus `critical_path_ms` as the maximum leaf duration and `parallel_efficiency` as `work_sum / wall`.

#### Scenario: Queue and efficiency fields
- **WHEN** an extended report is written
- **THEN** each step includes `queued_at`, `started_at`, and `finished_at`
- **AND** `critical_path_ms` is the maximum leaf duration
- **AND** `parallel_efficiency` is `work_sum / wall`

#### Scenario: Full DAG critical path is follow-up
- **WHEN** `critical_path_ms` is reported
- **THEN** it is the max leaf duration
- **AND** a full critical path over the workflow DAG remains follow-up work

### Requirement: Resource lease around each leaf
Resource classes from `Job.resources` and `Step.resource` SHALL be leased around each leaf invoke so a contended accelerator serializes leaves even when branches fan out.

#### Scenario: Lease scope
- **WHEN** a leaf runs
- **THEN** its resource class is leased around that invoke

#### Scenario: Contended accelerator
- **WHEN** two branches want the same contended accelerator
- **THEN** those leaves serialize even though the branches fan out

### Requirement: macOS metal_gpu default
A macOS Job SHALL honor a `metal_gpu: 1` lease, and a macOS meeting Job declares that lease so parallel ASR does not open multiple Metal contexts.

#### Scenario: Default lease example
- **WHEN** resource defaults are applied on macOS
- **THEN** a default such as `metal_gpu: 1` is the documented accelerator lease

#### Scenario: Meeting planner on macOS
- **WHEN** a macOS meeting Job is emitted and Epic 3’s planner defaults apply
- **THEN** the Job declares `metal_gpu: 1`

### Requirement: Artifact registry scaffold
The Epic 2 artifact registry MUST support named insert, wildcard `prefix/*`, and merge across parallel branches, with capability default artifact-kind hints including `transcript`, `timeline`, and `meeting`.

#### Scenario: Named insert and wildcard
- **WHEN** the scaffolded registry stores artifacts
- **THEN** it inserts by name and accepts wildcard `prefix/*`

#### Scenario: Parallel merge
- **WHEN** parallel branches publish artifacts
- **THEN** the registry merges them

#### Scenario: Kind hints
- **WHEN** a capability publishes a default kind
- **THEN** the documented hints include `transcript`, `timeline`, and `meeting`

### Requirement: Meeting planner tree
The Epic 3 `vd-meeting` planner SHALL emit a workflow tree with optional `prepare-context`, parallel transcript branches when there are multiple text sources, then diarize and merge leaves, defaulting `max_parallel` to 4 when unset.

#### Scenario: Parallel transcripts
- **WHEN** a meeting Job has multiple text sources
- **THEN** the planner emits parallel transcript branches
- **AND** diarize and merge leaves follow

#### Scenario: Optional prepare-context
- **WHEN** the planner includes project context
- **THEN** `prepare-context` is optional in that tree

#### Scenario: Meeting concurrency default
- **WHEN** a meeting Job leaves `max_parallel` unset
- **THEN** the planner default is 4
- **AND** this default is the meeting planner’s, separate from the CLI config default of 1

### Requirement: Epic preprocess contract
Epic 3b `preprocess` SHALL use artifact kind `media` / prepared as a filter chain that is the default Job head and is attachable per branch in meetings.

#### Scenario: Prepared media kind
- **WHEN** Epic 3b’s preprocess contract is applied
- **THEN** the artifact kind is `media` / prepared
- **AND** the step is a filter chain at the default Job head or on a selected meeting branch

### Requirement: Named artifact map
`id` SHALL register the primary artifact, and `outputs` registers additional names when those outputs are produced.

#### Scenario: Primary and extra names
- **WHEN** a transcribe step sets `id: transcript` and a prepare-context step sets `outputs` for `terms` and `md`
- **THEN** `transcript` is the primary artifact
- **AND** `terms` and `md` are additional names registered when produced

#### Scenario: Documented prepare-context paths
- **WHEN** the documented named-artifact example registers prepare-context outputs
- **THEN** `terms` maps to `.voxdecoder/terms.yml` and `md` maps to `.voxdecoder/md`

### Requirement: Consumers use artifact names
Paths SHALL be resolved under `working_dir`, with downstream steps referencing artifact names rather than hard-coded filesystem paths.

#### Scenario: Name wiring
- **WHEN** `fix-casing` consumes the transcript
- **THEN** it references the artifact name `transcript`
- **AND** the path itself is resolved under `working_dir`

### Requirement: Linear cleanup remains a DAG
A classic linear cleanup Job MUST remain a valid DAG with a single chain.

#### Scenario: One chain
- **WHEN** a Job is a single chain of steps
- **THEN** the Executor accepts it as a DAG

### Requirement: Domain logic stays in implementations
The Executor MUST leave ASR, context, fix, diarize, and merge domain logic to the capability implementations.

#### Scenario: Executor only schedules
- **WHEN** the Executor runs a Job
- **THEN** it schedules, binds, and registers artifacts
- **AND** it does not own ASR, context, fix, diarize, or merge domain logic

### Requirement: Reserved work stays honest
The Executor SHALL refuse to treat `whisper` as working before it exists and keep `meeting-merge` a stub until alignment lands.

#### Scenario: No pretend success
- **WHEN** whisper is unimplemented or meeting-merge alignment has not landed
- **THEN** the Executor does not report that work as a finished real implementation

### Requirement: Executor is not the queue
The Executor SHALL remain the shared run engine and leave queuing to `vd-srv`, which submits Jobs.

#### Scenario: Queue boundary
- **WHEN** a Runtime queue runs work
- **THEN** `vd-srv` submits a Job
- **AND** this Executor runs it and does not replace the queue

### Requirement: Callers share Job JSON
CLI and `vd-meeting` SHALL be Job builders, while MCP and `vd-srv` submit the same Job JSON.

#### Scenario: Same document
- **WHEN** MCP or `vd-srv` submits work
- **THEN** the payload is the same Job JSON the CLI and `vd-meeting` build

### Requirement: Config subcommands
`vd-pipeline config` MUST support `list`, `get`, `set`, and `path`.

#### Scenario: List and path
- **WHEN** the user runs `vd-pipeline config list` or `vd-pipeline config path`
- **THEN** the command lists defaults or shows the config location

#### Scenario: Get and set
- **WHEN** the user runs `vd-pipeline config get progress`, `vd-pipeline config set progress json`, `vd-pipeline config set asr gigaam`, or `vd-pipeline config set max_parallel 2`
- **THEN** the named key is read or written

### Requirement: Config key progress
Config key `progress` SHALL default to `text` and select the progress mode.

#### Scenario: Progress key
- **WHEN** `progress` is unset in config
- **THEN** the default progress mode is `text`

### Requirement: Config key asr
Config key `asr` SHALL default to `gigaam` as the default transcribe engine for CLI-built Jobs.

#### Scenario: ASR key
- **WHEN** `asr` is unset in config
- **THEN** the default transcribe engine for CLI-built Jobs is `gigaam`

### Requirement: Config key continue_on_error
Config key `continue_on_error` MUST default to `off`.

#### Scenario: Stop-on-error default
- **WHEN** `continue_on_error` is unset in config
- **THEN** the default is `off`

### Requirement: Config key max_parallel
Config key `max_parallel` SHALL default to `1` as the default concurrency for ready steps.

#### Scenario: Concurrency key
- **WHEN** `max_parallel` is unset in config
- **THEN** the default concurrency is `1`

### Requirement: Config file location
Config MUST be read from `$VD_PIPELINE_CONFIG` or the platform config directory.

#### Scenario: Location
- **WHEN** the CLI loads Executor defaults
- **THEN** it uses `$VD_PIPELINE_CONFIG` when that variable is set
- **AND** otherwise it uses the platform config directory

### Requirement: Config priority
Effective settings MUST follow the priority CLI, then Job top-level, then config, then default.

#### Scenario: CLI wins
- **WHEN** a CLI flag, a Job top-level field, a config key, and a built-in default disagree
- **THEN** the CLI flag wins, then the Job top-level field, then config, then the default

### Requirement: Intermediate cache root
Default stage files MUST go to `out/` next to the input, with resume data at `$VD_HOME/cache/{key}`, and `.voxdecoder/work/` is not the default stage folder.

#### Scenario: Cache location
- **WHEN** the Executor writes default stage files
- **THEN** they go to `out/` next to the input
- **AND** resume data is stored at `$VD_HOME/cache/{key}`
- **AND** `.voxdecoder/work/` is not the default stage folder

#### Scenario: Platform data root
- **WHEN** `$VD_HOME` is resolved
- **THEN** it is the platform data root (OS project-data directory, overridable with `VD_HOME`)
- **AND** `cache/` is a sibling of `models/`, `skills/`, and `bundles/`
- **AND** the cache is not the install or bin directory

#### Scenario: Shared by local CLI and Runtime
- **WHEN** a local CLI run or `vd-srv` resolves the cache
- **THEN** both use this same `$VD_HOME/cache/` root

### Requirement: Intermediate kinds include TimeMap sidecars
Job intermediates MUST include `*.prepared.*` files, transcripts, `.fixed.*` files, diarization JSON, and TimeMap sidecars.

#### Scenario: Sidecar class
- **WHEN** a run stores the documented intermediate kinds
- **THEN** the cache slot may contain `*.prepared.*`, transcripts, `.fixed.*`, diarization JSON, and TimeMap sidecars

### Requirement: Single-input cache key
A single-input audio or `vd-pipeline` Job MUST key the cache by a BLAKE3 hash of the full resolved input file.

#### Scenario: Same bytes share a slot
- **WHEN** two audio runs use byte-identical file content, regardless of project, path, or time
- **THEN** they use the same `$VD_HOME/cache/{hash}/` slot

### Requirement: Meeting cache key
A multi-input meeting Job MUST key the cache by that run’s `job_id`, not by a fingerprint of the request.

#### Scenario: Job id slot
- **WHEN** a meeting Job runs
- **THEN** its intermediates use `$VD_HOME/cache/{job_id}/`

### Requirement: Job id format
Job id SHALL be the existing Runtime job id under the Runtime, and for local `vd-meeting run` with no Runtime the CLI mints `job-{nanos:x}-{pid:x}` with the same generator.

#### Scenario: Local id
- **WHEN** a local meeting run has no Runtime job id
- **THEN** the CLI mints `job-{nanos:x}-{pid:x}`

#### Scenario: Runtime id
- **WHEN** the Job runs under `vd-srv`
- **THEN** `job_id` is that Runtime job’s existing id
- **AND** callers do not receive a second identifier

### Requirement: Resume by job id
Re-running a meeting with the same `job_id` SHALL reuse completed step outputs from `$VD_HOME/cache/{job_id}/` and re-run only missing steps.

#### Scenario: Interrupted meeting
- **WHEN** a meeting is submitted again with the original `job_id`
- **THEN** completed step outputs in that cache slot are reused
- **AND** only missing steps run

### Requirement: Audio cache reuse
Re-running audio on the same file content MUST find the already warm hash slot and reuse completed intermediates.

#### Scenario: Second audio run
- **WHEN** the same resolved input bytes are processed again
- **THEN** the existing hash slot supplies completed intermediates

### Requirement: Startup leftover choice
Before any real run, the cache key SHALL be resolved and, when `$VD_HOME/cache/{key}/` already has artifacts, the user is offered the existing overwrite-versus-continue choice.

#### Scenario: Prior artifacts
- **WHEN** a real run is about to start and the cache slot already holds artifacts
- **THEN** the user gets the overwrite-versus-continue choice used for prior-run leftovers
- **AND** the lookup is the cache key itself

### Requirement: No cache manifest
Cache lookup MUST use the key alone, with no manifest file to keep in sync.

#### Scenario: Key is the lookup
- **WHEN** audio is resumed by hash or a meeting is resumed by `job_id`
- **THEN** no separate manifest is required

### Requirement: Final deliverable paths
When `output.dir` is omitted, final deliverables MUST land in `out/` next to the input, including `meeting_*.md`, `meeting_*.json`, fixed transcripts, and `.clean.md` siblings.

#### Scenario: Deliverables stay put
- **WHEN** a Job completes and `output.dir` is omitted
- **THEN** `meeting_*.md`, `meeting_*.json`, fixed transcripts, and `.clean.md` siblings are written in `out/` next to the input

### Requirement: Cache retains a final copy
The cache MUST retain a copy of the final artifact as one of the DAG outputs.

#### Scenario: Recoverable copy
- **WHEN** a DAG output is the final artifact
- **THEN** the cache slot keeps a copy of that output

### Requirement: Project assets stay in dot-voxdecoder
`.voxdecoder/` SHALL remain the persistent project-asset directory for `md/`, `terms.yml`, and `asr-dictionary.yml`. `.voxdecoder/work/` is not the default stage folder.

#### Scenario: Assets are not cache entries
- **WHEN** project knowledge assets are stored
- **THEN** they stay in `.voxdecoder/` (`md/`, `terms.yml`, `asr-dictionary.yml`)
- **AND** `.voxdecoder/work/` is not the default stage folder

### Requirement: Cross-project cache reuse
Byte-identical input from another project on the same machine MUST be allowed to satisfy a later run from the shared cache.

#### Scenario: Shared machine cache
- **WHEN** an unrelated project processes the same audio bytes
- **THEN** the later run may be served intermediates from that shared cache slot

### Requirement: Lost meeting job id starts fresh
If the caller does not supply the original meeting `job_id`, the interrupted cache slot SHALL stay undiscovered by any fallback search and processing starts fresh.

#### Scenario: Missing id
- **WHEN** a meeting resume lacks the original `job_id`
- **THEN** no input-set search finds the old slot
- **AND** processing starts fresh

### Requirement: Atomic cache publish
Concurrent writers of the same cache key SHALL publish by writing `{key}.tmp-{pid}/` and renaming into place, so a crashed writer’s partial entry stays invisible at the final path and resume does not trust it as complete.

#### Scenario: Two writers
- **WHEN** two processes write the same cache key
- **THEN** each writes under a distinct `{key}.tmp-{pid}/` directory and renames into place
- **AND** the final path is not a partially written file

#### Scenario: Crash before publish
- **WHEN** a writer crashes before the rename
- **THEN** the orphaned `.tmp-{pid}` entry is invisible at the final cache path

### Requirement: vdctl is not a Job runner
`vdctl` SHALL stay a platform manager with non-commands `run`, `submit`, `transcribe`, `pipeline`, and `service`, and without a new `run` or `submit` verb.

#### Scenario: Golden Rule
- **WHEN** an operation is classified
- **THEN** platform modification belongs to `vdctl`
- **AND** processing user data belongs to the Runtime

#### Scenario: Surface unchanged
- **WHEN** this cache and interactive work is added
- **THEN** it is added on `vd-meeting` and `vd-pipeline`
- **AND** the `vdctl` command surface stays unchanged

### Requirement: vdctl api stays a debug passthrough
`vdctl api <method>` SHALL remain an operator passthrough for debug and status only, including `job.status`, and not a supported way to start Jobs.

#### Scenario: No start-job passthrough
- **WHEN** an operator calls `vdctl api`
- **THEN** it stays a debug or status passthrough
- **AND** it does not grow filename heuristics, a confirmation flow, or a polling loop for this feature

### Requirement: Meeting interactive auto-enable
`vd-meeting run` MUST auto-enable `--interactive` on a TTY when no `--input` flags are given and a directory or glob is passed.

#### Scenario: Directory on a TTY
- **WHEN** the user runs `vd-meeting run ./recordings/` on a TTY without `--input`
- **THEN** interactive mode turns on without requiring the user to pass `--interactive`

### Requirement: Meeting non-interactive path unchanged
`vd-meeting run` MUST skip the wizard and keep today’s non-interactive behavior when `--input role=…` is explicit, when stdin is piped or not a TTY, or when `--json` is set.

#### Scenario: Explicit inputs
- **WHEN** the user passes `--input role=…,path=…`
- **THEN** the wizard is skipped

#### Scenario: Non-TTY or JSON
- **WHEN** the command is piped, not on a TTY, or passed `--json`
- **THEN** the wizard is skipped and behavior matches the non-interactive command

### Requirement: Meeting candidate classification
Interactive meeting classification MUST list candidate media in the given directory and, per file, strip timestamp-looking tokens and extra whitespace from the basename, propose `role: room` for a mix or merged token, and otherwise propose `role: participant` with the cleaned name as the participant id and gender inferred from the given name where confident.

#### Scenario: Room versus participant
- **WHEN** a basename matches a mix or merged token
- **THEN** the proposal is `role: room`
- **AND** any other file is proposed as `role: participant` with the cleaned name and a gender when inference is confident

### Requirement: Mix token table
Mix or merged detection MUST recognize `mix`, `mixed`, `merged`, `all`, `room`, `full`, `combined`, `common`, `overall`, `together`, `весь`, `общ`, `микс`, `слит`, and `полный`.

#### Scenario: Token match
- **WHEN** a basename contains one of those mix or merged tokens
- **THEN** classification proposes a mix or room role

### Requirement: Interactive confirmation menu
The meeting wizard SHALL print the proposed classification as a table and prompt to accept all, edit an entry, or drop an entry through a numbered-menu readline loop on the terminal, not through MCP `AskUserQuestion`.

#### Scenario: Terminal menu
- **WHEN** the proposals are ready on a terminal
- **THEN** the user can accept all, edit one entry, or drop one entry
- **AND** the prompt is a plain numbered menu

#### Scenario: Menu label and edit text
- **WHEN** an entry is shown or edited
- **THEN** the menu label form is `{role} {name} [{gender}]`
- **AND** a manual override accepts the text form `role=…,name=…,gender=…`

### Requirement: Diarize on mix default
When a room or mix file is accepted, the wizard SHALL default to diarize-on-mix, offer an explicit `[Y/n]` opt-out, and then continue to the existing confirm-and-run flow.

#### Scenario: Opt out of diarize
- **WHEN** a room or mix file was accepted
- **THEN** diarize-on-mix is the default
- **AND** the user can decline with the `[Y/n]` prompt
- **AND** the wizard then enters the existing confirm-and-run flow

### Requirement: Shared classification implementation
Filename, gender, and mix heuristics MUST live in one shared I/O-free implementation used by the meeting wizard, covering basename noise stripping, mix-token checks, gender inference, and input classification (`strip_basename_noise`, `is_mix_token`, `infer_gender`, `classify_inputs`).

#### Scenario: Wizard calls the shared implementation
- **WHEN** `vd-meeting --interactive` classifies files
- **THEN** it calls that shared implementation in-process
- **AND** the CLI does not keep a second copy of the heuristic rules

### Requirement: Classify Runtime method and MCP tool
The Runtime SHALL expose `plan.classify` on the shared classifier, with MCP gatewaying it as `classify_meeting_inputs` and without inventing classification logic.

#### Scenario: Gateway only
- **WHEN** an agent needs meeting input classification
- **THEN** it calls MCP tool `classify_meeting_inputs`
- **AND** that tool calls Runtime `plan.classify`
- **AND** the gateway does not reimplement the heuristics

### Requirement: Skill uses the classify tool
The meeting skill MUST call `classify_meeting_inputs` and confirm the result with the user, instead of re-deriving the filename, gender, and mix tables from prose.

#### Scenario: Tool then confirm
- **WHEN** the skill classifies meeting inputs
- **THEN** it calls `classify_meeting_inputs`
- **AND** it presents the suggestions for user confirmation

### Requirement: Pipeline interactive confirmation
`vd-pipeline run -i` SHALL accept a file or directory for a lighter interactive confirmation of the inferred name, speed, and output path, without mix or participant classification.

#### Scenario: Single-track confirmation
- **WHEN** interactive confirmation runs for `vd-pipeline run -i`
- **THEN** the user can confirm or edit the inferred name, speed, and output path
- **AND** the prompt does not classify mix versus participant

#### Scenario: Runtime entrypoint
- **WHEN** a user wants the Runtime entrypoint for audio
- **THEN** that entrypoint is `vd-audio`, and `vd-pipeline run` remains the direct local executor

### Requirement: Pipeline interactive wiring
When `vd-pipeline run` is interactive, is not a dry-run, and has an input, it SHALL classify that single input and confirm or edit it before building the default Job, leaving the non-interactive path unchanged.

#### Scenario: Confirm before the default Job
- **WHEN** interactive mode is on, dry-run is off, and an input is present
- **THEN** the single input is classified and confirmed or edited before the default Job is built

#### Scenario: Dry-run does not read stdin
- **WHEN** the user passes `--interactive` together with `--dry-run`
- **THEN** the command finishes without reading interactive stdin

#### Scenario: Non-interactive unchanged
- **WHEN** interactive mode is off
- **THEN** Job building matches the non-interactive path

### Requirement: Interactive flags conflict
`vd-pipeline run` MUST reject combining `--interactive` with `--non-interactive`.

#### Scenario: Both flags
- **WHEN** a command passes both `--interactive` and `--non-interactive`
- **THEN** the combination is rejected

### Requirement: Context folder auto-detection
When `--docs` or `--context` is omitted, both interactive and non-interactive runs MUST resolve context in order: `{media_dir}/context/` if it exists, then `{project_dir}/context/` if it exists and differs from `{media_dir}`, otherwise `.`.

#### Scenario: Media context directory
- **WHEN** `{media_dir}/context/` exists and the user did not pass `--docs` or `--context`
- **THEN** that directory is the context root

#### Scenario: Project context directory
- **WHEN** `{media_dir}/context/` is absent and `{project_dir}/context/` exists and differs from `{media_dir}`
- **THEN** `{project_dir}/context/` is the context root

#### Scenario: Fallback dot
- **WHEN** neither context directory exists
- **THEN** the context root is `.`
- **AND** a script with no `context/` folder keeps that same fallback

### Requirement: Context detection is not prompted
Context-folder detection MUST apply with no prompt gating it.

#### Scenario: Convention without a prompt
- **WHEN** a `context/` folder matches the resolution order
- **THEN** it is selected without asking the user first

### Requirement: Context auto-detect stderr
A non-interactive run that auto-detects `context/` MUST print one stderr line, documented as `using context: ./context (auto-detected)`.

#### Scenario: Visible selection
- **WHEN** a non-interactive run selects `context/` by convention
- **THEN** stderr includes `using context: ./context (auto-detected)`

### Requirement: Explicit docs override detection
An explicit `--docs` or `--context` MUST override context-folder auto-detection.

#### Scenario: Flag wins
- **WHEN** the user passes `--docs` or `--context`
- **THEN** that path is used
- **AND** auto-detection does not replace it

### Requirement: Meeting wizard context offer
When the meeting wizard finds a context directory, it MUST offer to add it as `role: context` with a separate yes/no question.

#### Scenario: Offer context role
- **WHEN** interactive meeting classification finds a context directory
- **THEN** the wizard asks separately whether to add it as `role: context`

### Requirement: Skills document the context convention
The accompanying-documents sections of `skills/vd-meeting/skill.md` and `skills/vd-audio/skill.md` MUST mention the `context/` convention.

#### Scenario: Agents and CLI share the default
- **WHEN** those skills describe accompanying documents
- **THEN** they mention the `context/` folder convention

### Requirement: Prune command
`vd-pipeline prune` SHALL accept `--older-than <duration>`, `--keep-recent <n>`, and `--dry-run`, with `vd-meeting prune` as an alias.

#### Scenario: Flags
- **WHEN** the user runs `vd-pipeline prune` or `vd-meeting prune`
- **THEN** the command accepts `--older-than`, `--keep-recent`, and `--dry-run`

### Requirement: Prune defaults
Prune SHALL default to `--older-than 14d`, stay a dry-run unless `--yes` is also passed, and select by age and size rather than by whether an entry is the current attempt.

#### Scenario: Dry-run unless yes
- **WHEN** the user runs prune without `--yes`
- **THEN** the command only reports what it would delete
- **AND** the age default is 14 days

#### Scenario: Not correctness-aware
- **WHEN** prune chooses entries
- **THEN** it uses age and size
- **AND** it does not consult a per-project current-attempt record

### Requirement: Prune ownership
Cache pruning SHALL be owned by `vd-pipeline` (with the `vd-meeting prune` alias) and not by a `vdctl` delete operation.

#### Scenario: Housekeeping stays off vdctl
- **WHEN** cache entries are deleted
- **THEN** the command is `vd-pipeline prune` or `vd-meeting prune`
- **AND** `vdctl` does not delete them

### Requirement: Prune skips live writers
Prune SHALL skip a `{key}.tmp-{pid}` entry whose pid is still alive, checked with `kill -0`, and allow an orphaned temp directory whose pid is dead to be pruned.

#### Scenario: Live pid
- **WHEN** a cache temp entry is `{key}.tmp-{pid}` and `kill -0` shows that pid is alive
- **THEN** prune does not offer that entry for deletion

#### Scenario: Dead pid
- **WHEN** the temp entry’s pid is not alive
- **THEN** that orphaned temp directory may be pruned
- **AND** age filtering still uses directory mtime

### Requirement: vdctl cache report is read-only
`vdctl doctor` and `vdctl paths` MAY report the size of `$VD_HOME/cache/` and MUST NOT delete it.

#### Scenario: Diagnostic only
- **WHEN** `vdctl doctor` or `vdctl paths` inspects `$VD_HOME`
- **THEN** it may report the cache size
- **AND** it does not delete cache entries
