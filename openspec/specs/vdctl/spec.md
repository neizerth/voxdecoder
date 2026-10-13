# vdctl

## Purpose

Platform control CLI for the local VoxDecoder installation. It installs and updates the platform, starts and stops the Runtime that belongs to that installation, registers MCP hosts, manages skills and assets, and diagnoses health. It does not process user media.

`src/cli/manage/vdctl/cli.md` status, quoted: "Status: implemented (v0)." `src/cli/manage/vdctl/README.md` status, quoted: "Status: implemented (v0)."

Golden Rule, quoted from README:

```text
Everything that modifies the platform
goes through vdctl.

Everything that processes user data
goes through the Runtime.

Everything that communicates with AI
goes through Runtime capabilities.
```

`vdctl context add`, `remove`, `list`, and `show` are shipped, and `remove` asks for delete confirmation. vdctl is not a shell-profile manager and does not process media. Named Context storage and merge rules live in `openspec/specs/named-contexts/spec.md`.

Sources:

- `src/cli/manage/vdctl/cli.md`
- `src/cli/manage/vdctl/README.md`

## Requirements

### Requirement: Platform changes go through vdctl
Everything that modifies the platform MUST go through vdctl.

#### Scenario: Golden Rule platform
- **WHEN** the platform is installed, updated, or otherwise modified
- **THEN** that change goes through vdctl

### Requirement: User data goes through the Runtime
Everything that processes user data MUST go through the Runtime.

#### Scenario: Golden Rule data
- **WHEN** user data is processed
- **THEN** that work goes through the Runtime

### Requirement: AI goes through Runtime capabilities
Everything that communicates with AI MUST go through Runtime capabilities.

#### Scenario: Golden Rule AI
- **WHEN** the installation communicates with AI
- **THEN** that communication goes through Runtime capabilities

### Requirement: Installation manager only
vdctl MUST manage the local installation as a whole without executing transcription, pipelines, or Jobs.

#### Scenario: No media processing
- **WHEN** vdctl is used
- **THEN** it does not process user media and does not compete with `vd-srv` for Jobs

#### Scenario: What it does manage
- **WHEN** an operator manages the installation
- **THEN** vdctl places it on disk, keeps it current, starts and stops its Runtime, registers MCP hosts, manages AI skills, manages assets, and diagnoses health

### Requirement: Not a shell-profile manager
vdctl MUST stay a platform control CLI that does not manage shell profiles and does not process user media.

#### Scenario: No shell profile and no media
- **WHEN** an operator uses vdctl
- **THEN** it does not manage shell profiles and does not process user media

### Requirement: Named context commands
vdctl MUST provide `context add`, `context remove`, `context list`, and `context show`, and `context remove` asks for delete confirmation before deleting.

#### Scenario: Context verbs
- **WHEN** an operator runs `vdctl context add`, `vdctl context remove`, `vdctl context list`, or `vdctl context show`
- **THEN** those commands are available

#### Scenario: Delete confirmation
- **WHEN** an operator runs `vdctl context remove` without a confirmation bypass
- **THEN** deletion waits for confirmation

### Requirement: No service verb
vdctl MUST keep Runtime supervision behind `up`, `ensure`, and `down`, with no `service` verb.

#### Scenario: No service command
- **WHEN** an operator looks for a service verb
- **THEN** there is no `service` command
- **AND** `vd-srv` is not presented as a systemd unit

#### Scenario: Supervision is hidden
- **WHEN** `up` runs the Runtime
- **THEN** foreground process, launchd, Windows Service, Docker attach, or an already-running process is an implementation detail behind that command

### Requirement: No production container image
vdctl MUST NOT have a production container image.

#### Scenario: Non-goal
- **WHEN** README non-goals are applied
- **THEN** a production `vdctl` container image is a non-goal

### Requirement: Two modes only
vdctl MUST have exactly two sources of binaries: Workspace and Installed Platform.

#### Scenario: Workspace mode
- **WHEN** cwd walks up to a `Cargo.toml`
- **THEN** the mode is Workspace and binaries come from `target/debug`
- **AND** Release install, update, and uninstall are not available

#### Scenario: Installed mode
- **WHEN** vdctl runs from an install root
- **THEN** the mode is Installed Platform and Release install, update, and uninstall are available

#### Scenario: Docker is not a third mode
- **WHEN** Runtime is deployed with Docker or Kubernetes
- **THEN** that deployment does not add a third vdctl mode
- **AND** local vdctl still manages a local installation or a Workspace

### Requirement: Same runtime commands in both modes
`up`, `ensure`, `down`, `restart`, `status`, and `wait` MUST be the same commands in Workspace and Installed modes, with only binary resolution changing.

#### Scenario: Shared runtime verbs
- **WHEN** either mode is active
- **THEN** those Runtime commands are available

### Requirement: Workspace refuses release lifecycle
In a Workspace, `vdctl install`, `vdctl update`, and `vdctl uninstall` MUST be refused with the documented Git and `cargo build` guidance.

#### Scenario: Refusal text
- **WHEN** `vdctl update`, `vdctl install`, or `vdctl uninstall` runs in a Workspace
- **THEN** the command is refused with this text: "Running from a development workspace." then "Updates are managed through Git." then "Use:" then `git pull` and `cargo build`

#### Scenario: Workspace update path
- **WHEN** a developer updates a Workspace
- **THEN** the documented path is `git pull` and `vdctl up`, using `target/debug` and `cargo build` if needed

### Requirement: Install command
`vdctl install` in Installed mode MUST download a GitHub release, install binaries, create directories, register `vdctl` on PATH where applicable, and offer MCP host registration.

#### Scenario: Installed install
- **WHEN** `vdctl install` runs in Installed mode
- **THEN** it downloads the release from GitHub, installs binaries, creates directories, registers `vdctl` on PATH where applicable, and offers MCP host registration

### Requirement: Update command
`vdctl update` in Installed mode MUST check GitHub Releases, download the new version, update the whole platform, restart the Runtime if needed, refresh compatible assets when required, and run migrations.

#### Scenario: Installed update
- **WHEN** `vdctl update` runs in Installed mode
- **THEN** it checks GitHub Releases, downloads the new version, updates the whole platform, restarts the Runtime if needed, refreshes compatible assets when required, and runs migrations

#### Scenario: Channel flag
- **WHEN** `vdctl update --channel stable` is run
- **THEN** `--channel` accepts the documented value `stable`

### Requirement: Uninstall command
`vdctl uninstall` MUST remove the platform, with the default allowed to prompt `Keep data? (Y/n)` and with `--purge` also removing data.

#### Scenario: Default prompt
- **WHEN** `vdctl uninstall` runs without `--purge`
- **THEN** the default may prompt `Keep data? (Y/n)`

#### Scenario: Purge
- **WHEN** `vdctl uninstall --purge` runs
- **THEN** platform data is removed too

### Requirement: Up command
`vdctl up` MUST use the Runtime start path, print "already running" when the Runtime is already reachable, stop every live `vd-mcp` process for this install, and start the managed UDS gateway when `auto_start_mcp` is true.

#### Scenario: Already running
- **WHEN** `vdctl up` finds the Runtime reachable
- **THEN** it prints "already running"

#### Scenario: Kills mcp copies
- **WHEN** `vdctl up` runs
- **THEN** it stops every live process whose executable is this install's `vd-mcp`, including stdio copies from Cursor and Claude, not only the pid-file gateway

#### Scenario: Auto start mcp
- **WHEN** `vdctl up` runs and `auto_start_mcp` is true
- **THEN** it starts the managed UDS gateway after stopping those `vd-mcp` processes

### Requirement: Ensure command
`vdctl ensure` MUST start the Runtime only when it is not already reachable.

#### Scenario: Skills and agents
- **WHEN** a Skill or agent needs a Runtime
- **THEN** `vdctl ensure` is the start command that leaves an already reachable Runtime untouched
- **AND** README calls it the preferred suggestion for Skills

### Requirement: Down restart status wait
`vdctl down`, `restart`, `status`, and `wait` MUST stop, restart, report, and wait for this installation's Runtime, and `wait` accepts optional `--timeout N`.

#### Scenario: Down
- **WHEN** `vdctl down` runs
- **THEN** it stops the Runtime that belongs to this installation

#### Scenario: Restart
- **WHEN** `vdctl restart` runs
- **THEN** it restarts the Runtime that belongs to this installation

#### Scenario: Status
- **WHEN** `vdctl status` runs
- **THEN** it observes the Runtime that belongs to this installation

#### Scenario: Wait timeout
- **WHEN** `vdctl wait --timeout N` runs
- **THEN** `--timeout` takes the documented value `N`
- **AND** `vdctl wait` without `--timeout` is the documented form

### Requirement: MCP process verbs
`vdctl mcp start`, `stop`, and `restart` MUST stop every matching `vd-mcp` process for this install, not only the pid-file gateway, and `vdctl mcp status` reports MCP status.

#### Scenario: Start stop restart
- **WHEN** `vdctl mcp start`, `stop`, or `restart` runs
- **THEN** every matching `vd-mcp` process for this install is killed so duplicate stdio sessions do not linger after rebuild

#### Scenario: Status
- **WHEN** `vdctl mcp status` runs
- **THEN** it reports MCP status

### Requirement: MCP install pipeline
Default `vdctl mcp install` MUST synchronize Skills to `$VD_HOME/skills`, build `voxdecoder.mcpb`, install that Bundle into AI apps, and verify.

#### Scenario: cli.md order
- **WHEN** `vdctl mcp install` runs with no filters
- **THEN** the order is sync Skills to `$VD_HOME/skills`, then build `voxdecoder.mcpb`, then install the Bundle into AI apps, then verify

#### Scenario: Prune on full sync
- **WHEN** README's install pipeline is applied
- **THEN** a full Skill sync to `$VD_HOME/skills` prunes stale skills
- **AND** cli.md does not mention that prune step

### Requirement: MCP install filters
`vdctl mcp install` MUST accept `--apps`, `--skills`, `--exclude`, `--no-skills`, and `--dry-run`.

#### Scenario: Apps
- **WHEN** `--apps` is passed
- **THEN** the documented values include `cursor`, `opencode`, `crush,gemini`, and `claude-code`

#### Scenario: Skills filter
- **WHEN** `--skills vd-audio,vd-meeting` is passed
- **THEN** that comma-separated skill list is the documented filter

#### Scenario: Exclude
- **WHEN** `--exclude vd-meeting` is passed
- **THEN** `vd-meeting` is the documented exclude value

#### Scenario: No skills and dry run
- **WHEN** `--no-skills` or `--dry-run` is passed
- **THEN** each is accepted as a documented `mcp install` filter

### Requirement: Other MCP commands
`vdctl mcp` MUST provide `build`, `update`, `uninstall`, `verify`, and `list`.

#### Scenario: Build
- **WHEN** `vdctl mcp build` runs
- **THEN** it builds the MCP Bundle

#### Scenario: Update
- **WHEN** `vdctl mcp update` runs
- **THEN** it re-runs the install pipeline so edited Skills land immediately

#### Scenario: Uninstall verify list
- **WHEN** `vdctl mcp uninstall`, `vdctl mcp verify`, or `vdctl mcp list` runs
- **THEN** those commands are the documented uninstall, verify, and list operations

### Requirement: Retired register verbs
`register` and `unregister` MUST be retired in favor of `install` and `uninstall`.

#### Scenario: Retired names
- **WHEN** an operator would have used `register` or `unregister`
- **THEN** the replacement is `install` or `uninstall`

### Requirement: Skills command is read-only
`vdctl skills` MUST stay limited to `list`, `inspect`, `validate`, and `status`, leaving Skill discovery and install off `vd-mcp`.

#### Scenario: Read-only verbs
- **WHEN** the skills command is used
- **THEN** the verbs are `vdctl skills list`, `vdctl skills inspect <id>`, `vdctl skills validate`, and `vdctl skills status`

#### Scenario: Gateway does not install skills
- **WHEN** Skills are installed
- **THEN** `vd-mcp` does not discover or install them
- **AND** synchronization is done by `vdctl mcp install` or `vdctl mcp update`

### Requirement: Skill files and runtime contract
A platform Skill MUST live at `skills/<id>/skill.md`, synchronize to `$VD_HOME/skills`, and include a `## Runtime Contract` with Execution, Progress, Results, Cancellation, Failures, and Recovery when it starts Jobs.

#### Scenario: Validate enforces the contract
- **WHEN** `vdctl skills validate` runs
- **THEN** it enforces that Runtime Contract, including Recovery

#### Scenario: After edit
- **WHEN** `skill.md` is edited
- **THEN** the documented follow-up is `vdctl mcp update`

### Requirement: Assets commands
`vdctl assets list`, `install`, `update`, and `remove` MUST manage assets without replacing platform binaries.

#### Scenario: Verbs
- **WHEN** assets are managed
- **THEN** the commands are `vdctl assets list`, `vdctl assets install`, `vdctl assets update`, and `vdctl assets remove`

#### Scenario: Models and packs
- **WHEN** assets are installed
- **THEN** they are models, packs, and filter or diarization assets
- **AND** they never replace platform binaries

### Requirement: JSON for state
Any command that describes state MUST support `--json` so Desktop does not scrape human text.

#### Scenario: Explicit json flags
- **WHEN** `vdctl health`, `vdctl doctor`, `vdctl info`, `vdctl discover`, or `vdctl inspect` is run
- **THEN** each accepts `--json`

#### Scenario: State commands
- **WHEN** a command describes state
- **THEN** it supports `--json`
- **AND** Desktop consumes that JSON instead of human text

### Requirement: Diagnostic commands
vdctl MUST provide `health`, `doctor`, `info`, `paths`, `env`, `version`, `discover`, and `inspect`.

#### Scenario: Health doctor info
- **WHEN** `vdctl health`, `vdctl doctor`, or `vdctl info` runs
- **THEN** those are the documented diagnostic commands
- **AND** `doctor` is the command that validates the installation

#### Scenario: Paths env version
- **WHEN** `vdctl paths`, `vdctl env`, or `vdctl version` runs
- **THEN** those commands are available in the diagnostics family

#### Scenario: Discover contents
- **WHEN** `vdctl discover` runs
- **THEN** it shows Applications, Desktop and CLI, and Skills

#### Scenario: Discover JSON kind
- **WHEN** `vdctl discover --json` runs
- **THEN** `applications[].kind` is `desktop` or `cli`
- **AND** the JSON includes `agents` and `skills`

#### Scenario: Inspect for desktop
- **WHEN** Desktop cold start needs a snapshot
- **THEN** the preferred command is `inspect --json`

#### Scenario: Runtime facts
- **WHEN** the Runtime is up
- **THEN** runtime-sourced diagnostic facts come from the Runtime API

### Requirement: Config command
`vdctl config` MUST provide `get`, `set`, `edit`, `path`, and `list`, with `set --global` storing a user-wide value.

#### Scenario: Verbs
- **WHEN** configuration is managed
- **THEN** the commands are `vdctl config get`, `vdctl config set`, `vdctl config edit`, `vdctl config path`, and `vdctl config list`

#### Scenario: Global
- **WHEN** `vdctl config set fix-ai.backend gigachat --global` runs
- **THEN** `--global` stores that setting user-wide

### Requirement: Fix AI backend key
`vdctl config set fix-ai.backend` MUST accept `openai`, `gigachat`, `anthropic`, or `ollama` as the default Tier 2 polish backend.

#### Scenario: Backend enum
- **WHEN** `fix-ai.backend` is set
- **THEN** the documented values are `openai`, `gigachat`, `anthropic`, and `ollama`

### Requirement: OpenAI config keys
`vdctl config set` MUST accept `openai.api_key`, `openai.model`, `openai.temperature`, `openai.timeout_secs`, `openai.max_tokens`, and `openai.url` as per-provider defaults for fix-ai and cloud postprocess.

#### Scenario: Documented examples
- **WHEN** the documented OpenAI examples are used
- **THEN** they are `openai.model` `gpt-4o`, `openai.temperature` `0.1`, `openai.timeout_secs` `120`, `openai.max_tokens` `4096`, and `openai.url` `https://api.openai.com/v1/chat/completions`

#### Scenario: Max tokens omit
- **WHEN** `openai.max_tokens` is omitted
- **THEN** the documented meaning is provider default or formula

#### Scenario: Get model
- **WHEN** `vdctl config get openai.model` runs
- **THEN** it reads that key

### Requirement: GigaChat config keys
`vdctl config set` MUST accept `gigachat.api_key`, `gigachat.model`, `gigachat.temperature`, `gigachat.oauth_url`, and `gigachat.scope`.

#### Scenario: Documented examples
- **WHEN** the documented GigaChat examples are used
- **THEN** they are model `GigaChat`, temperature `0.1`, oauth URL `https://ngw.devices.sberbank.ru:9443/api/v2/oauth`, and scope `GIGACHAT_API_PERS`

### Requirement: Anthropic config keys
`vdctl config set` MUST accept `anthropic.api_key`, `anthropic.model`, and `anthropic.max_tokens`, with `claude.*` as the documented alias.

#### Scenario: Documented examples
- **WHEN** the documented Anthropic examples are used
- **THEN** the model example is `claude-3-5-sonnet-latest` and the max-tokens example is `4096`
- **AND** the documented alias is `claude.*`

### Requirement: Ollama config keys
`vdctl config set` MUST accept `ollama.host` or `ollama.url`, plus `ollama.model`, `ollama.num_ctx`, and `ollama.num_predict`.

#### Scenario: Host or url
- **WHEN** the Ollama endpoint is set
- **THEN** the documented keys are `ollama.host` and `ollama.url`
- **AND** the documented host example is `http://localhost:11434`

#### Scenario: Model and context
- **WHEN** the documented Ollama model examples are used
- **THEN** the model example is `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M` and `ollama.num_ctx` example is `4096`

#### Scenario: Num predict clamp
- **WHEN** `ollama.num_predict` is set
- **THEN** it is the max clamp for auto-sized predict
- **AND** the documented example is `1400`

### Requirement: Workspace dev init
`vdctl dev init` MUST register one workspace path and symlink the built `vdctl` onto `~/.cargo/bin`, unless `--no-link` skips that symlink.

#### Scenario: Init
- **WHEN** `vdctl dev init` runs
- **THEN** it registers one workspace path and symlinks the built `vdctl` onto `~/.cargo/bin`

#### Scenario: No link
- **WHEN** `vdctl dev init --no-link` runs
- **THEN** the PATH symlink is skipped

#### Scenario: Link refresh
- **WHEN** `vdctl link` runs after a rebuild
- **THEN** it refreshes the PATH symlink

### Requirement: Workspace build settings
Workspace config MUST accept `build` values `debug`, `dev`, `release`, and `prod`, `auto_build` values `always`, `missing`, and `never`, and a one-shot `VD_BUILD` override.

#### Scenario: Build key
- **WHEN** `vdctl config set build release` or `vdctl config set build prod` runs
- **THEN** the workspace binary tree selects that build
- **AND** the documented aliases are `debug` or `dev`, and `release` or `prod`

#### Scenario: VD_BUILD
- **WHEN** `VD_BUILD=release` is set for one command
- **THEN** it overrides the configured build for that command

#### Scenario: Auto build
- **WHEN** `auto_build` is configured
- **THEN** the documented values are `always`, `missing`, and `never`
- **AND** the documented example assigns `missing`

#### Scenario: Auto start mcp key
- **WHEN** workspace config sets `auto_start_mcp`
- **THEN** the documented example value is `false`
- **AND** `true` is what makes `vdctl up` start the managed UDS gateway

#### Scenario: Build command
- **WHEN** the operator selects a workspace build and then builds
- **THEN** the documented commands are `vdctl build` and `vdctl up`

### Requirement: Debug and attach commands
The documented extra commands MUST be `vdctl api` as an Operator debug passthrough, plus `logs`, `attach`, `shell`, and `reset`.

#### Scenario: API passthrough
- **WHEN** `vdctl api` runs
- **THEN** it is the Operator passthrough marked for debug

#### Scenario: Logs attach shell reset
- **WHEN** `vdctl logs`, `vdctl attach`, `vdctl shell`, or `vdctl reset` runs
- **THEN** those are the documented commands under Other

### Requirement: Non-commands
`run`, `submit`, `transcribe`, `pipeline`, and `service` MUST NOT be vdctl commands.

#### Scenario: Rejected verbs
- **WHEN** an operator tries `vdctl run`, `vdctl submit`, `vdctl transcribe`, `vdctl pipeline`, or `vdctl service`
- **THEN** those are listed as non-commands

### Requirement: Only vdctl on PATH
An Installed platform MUST expose only `vdctl` on the global PATH, keeping other binaries inside the install root.

#### Scenario: Installed PATH
- **WHEN** the platform is installed
- **THEN** no Cargo is required
- **AND** only `vdctl` is expected on the global PATH

### Requirement: Thin CLI shared with Desktop
Commands that describe state MUST keep complex logic in shared libraries that Desktop uses as well.

#### Scenario: Shared libraries
- **WHEN** Desktop and vdctl describe the same state
- **THEN** both use the shared libraries
- **AND** Desktop does not scrape human text

### Requirement: Normal command map
The normal-user command map MUST be Platform `install` `update` `uninstall`, Runtime `up` `ensure` `down` `restart` `status`, MCP `mcp`, Skills `skills`, Assets `assets`, Diagnostics `health` `doctor` `info`, and Config `config`.

#### Scenario: Also useful
- **WHEN** the diagnostics and platform family is used beyond that compact map
- **THEN** `wait`, `paths`, `env`, `discover`, `inspect`, and `version` are the documented extra commands

### Requirement: One command per lifecycle
Success criteria MUST stay one command to install, one to update, one to uninstall, `up` and `down` to start and stop the Runtime, and `doctor` to validate the installation.

#### Scenario: Lifecycle commands
- **WHEN** the success criteria are applied
- **THEN** install, update, and uninstall are each one command
- **AND** platform install and update remain Installed-only while Runtime commands stay shared with Workspace

### Requirement: Component boundaries
vdctl MUST remain the local installation manager, `vd-srv` the Runtime, `vd-mcp` the MCP Gateway, and `vd-pipeline` the Executor.

#### Scenario: Relationship
- **WHEN** responsibilities are split
- **THEN** vdctl owns installation and Runtime lifecycle, `vd-srv` is the Runtime, `vd-mcp` is the MCP Gateway, and `vd-pipeline` is the Executor

### Requirement: Skill and bundle roles
AI integration layout MUST keep Skill definitions in `skills/`, MCP Bundle source in `packaging/mcp/`, and adapter kind `desktop` or `cli`.

#### Scenario: Distinct pieces
- **WHEN** AI integration is described
- **THEN** Runtime, MCP Bundle, and Skills stay distinct
- **AND** adapter kind is `desktop` or `cli`
