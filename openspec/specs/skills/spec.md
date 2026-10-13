# Skills

## Purpose

Behavioral contract for VoxDecoder Skill assets: what `vd-audio` and `vd-meeting` must and must not do, how `vdctl` installs them, and how project tooling packages releases. Packaging status is implemented (ADR 0009): `packaging/skills/package.sh` and `dist/skills`. ADR 0011 is the cleanup policy: conservative cleanup, do not invent. The skill file is the shipped prompt, including an "All recommended" choice when the skill adds one. Sources: `docs/adr/0009-skills-packaging-and-distribution.md`; skill-distribution parts of `docs/adr/0005-mcp-bundle-and-skill-distribution.md`; `docs/adr/0011-conservative-ai-transcript-cleanup-in-skills.md`; `skills/README.md`; `skills/vd-audio/skill.md`; `skills/vd-meeting/skill.md`; `packaging/skills/README.md`; `packaging/mcp/README.md`; the lowercase `skill.md` paragraph in root `README.md`.

## Requirements

### Requirement: Skills are owned by vdctl

Platform Skill assets MUST be owned by `vdctl`, not by `vd-mcp`.

#### Scenario: Ownership

- **WHEN** Skills are installed, validated, or synchronized
- **THEN** `vdctl` owns that work and `vd-mcp` does not

### Requirement: Skill directory contract

A Skill MUST be a directory `skills/<id>/` whose name is the Skill id and which contains `skill.md`.

#### Scenario: Required file

- **WHEN** a directory under `skills/` is recognized
- **THEN** it contains `skill.md` and the directory name is the Skill id

### Requirement: Optional skill README

`skills/<id>/README.md` MUST be optional.

#### Scenario: README absent

- **WHEN** a Skill directory has `skill.md` and no `README.md`
- **THEN** it is still a Skill

### Requirement: Optional skill examples

`skills/<id>/examples/` MUST be optional.

#### Scenario: Examples absent

- **WHEN** a Skill directory has `skill.md` and no `examples/` directory
- **THEN** it is still a Skill

### Requirement: Ignore directories without skill.md

Only directories containing `skill.md` MUST count as Skills; every other directory is ignored.

#### Scenario: Non-skill directory

- **WHEN** a directory under the skills tree has no `skill.md`
- **THEN** it is ignored and is not a Skill

### Requirement: Source filename stays lowercase

`skills/vd-audio/skill.md` and `skills/vd-meeting/skill.md` MUST keep the lowercase filename `skill.md`.

#### Scenario: Exact sync name

- **WHEN** `vdctl` skill-sync runs
- **THEN** it depends on `SKILL_FILE = "skill.md"` in `src/cli/manage/vdctl/src/skills/mod.rs` across IDE-adapter integrations, and these files stay lowercase rather than being renamed to `SKILL.md`

#### Scenario: Case-insensitive filesystems

- **WHEN** the plugin path is used on macOS or Windows
- **THEN** the lowercase name works on those case-insensitive filesystems

#### Scenario: Case-sensitive Linux unverified

- **WHEN** the plugin path is used on a case-sensitive filesystem such as Linux
- **THEN** that path is unverified and must be checked before it is relied on

### Requirement: Release filename is SKILL.md

Release packaging MUST emit `SKILL.md` while leaving repository `skill.md` unchanged for `vdctl`.

#### Scenario: Normalization

- **WHEN** a Skill release archive is built
- **THEN** the archive contains `<id>/SKILL.md` with YAML frontmatter, and the repo file remains `skills/<id>/skill.md`

### Requirement: Frontmatter name and description

Packaged `SKILL.md` frontmatter MUST include `name` (the Skill id) and `description` taken from `## Purpose`, at most 200 characters.

#### Scenario: Purpose becomes description

- **WHEN** packaging normalizes a Skill
- **THEN** `description` is the Purpose text truncated to 200 characters or fewer

### Requirement: Skills are not bundle contents

Skills MUST stay out of the MCP Bundle so they can update independently, be shared across AI apps, and keep the Bundle minimal.

#### Scenario: Separate trees

- **WHEN** `voxdecoder.mcpb` is built
- **THEN** Skills are not embedded; repository `skills/` installs to `$VD_HOME/skills/` (`vd-audio/`, `vd-meeting/`)

### Requirement: Bundle source files

MCP Bundle source MUST live under `packaging/mcp/` as `manifest.json` and optional `icon.png`.

#### Scenario: Bundle inputs

- **WHEN** `vdctl mcp build` runs
- **THEN** it reads that directory and writes `$VD_HOME/bundles/voxdecoder.mcpb`

### Requirement: Local catalog paths

Workspace `skills/` MUST be the development source of truth, with `$VD_HOME/skills` becoming the source after install.

#### Scenario: Before and after install

- **WHEN** a developer edits Skills in the repo
- **THEN** `skills/` is authoritative until install, after which `$VD_HOME/skills` is the installed source

### Requirement: Install and update skill lifecycle

Every `vdctl mcp install` and `vdctl mcp update` MUST discover applications, synchronize Skills, build or rebuild the MCP Bundle, install into AI applications and link Skills, then verify.

#### Scenario: Sync direction

- **WHEN** Skills synchronize
- **THEN** files copy from workspace `skills/` to `$VD_HOME/skills`, and a full sync prunes stale directories

### Requirement: Prune on full sync

Removed Skill directories MUST be pruned from `$VD_HOME/skills` on a full sync that has no `--skills` filter.

#### Scenario: Partial filter

- **WHEN** install or update is run without `--skills`
- **THEN** Skill directories removed from the source are pruned from `$VD_HOME/skills`

### Requirement: Skill commands are read-only

`vdctl skills list`, `inspect`, `validate`, and `status` MUST be read-only.

#### Scenario: No write from skills subcommands

- **WHEN** a user runs those `vdctl skills` commands
- **THEN** they do not copy or edit Skill files

### Requirement: No hand copy of skills

Users MUST NOT copy Skill files by hand.

#### Scenario: Edit then update

- **WHEN** a developer edits `skill.md`
- **THEN** they run `vdctl mcp update` instead of copying files into AI applications themselves

### Requirement: Long-running skill template

Every Skill that starts a long-running Job MUST use the layout Purpose, Workflow, Runtime Contract (Execution, Progress, Results, Cancellation, Failures), Examples, and Notes.

#### Scenario: Required headings

- **WHEN** `vdctl skills validate` checks such a Skill
- **THEN** it rejects a Skill missing `## Runtime Contract` or any of the five subsections Execution, Progress, Results, Cancellation, and Failures

#### Scenario: Canonical stub

- **WHEN** a new long-running Skill is drafted
- **THEN** the canonical stub is `skills/TEMPLATE.md`

### Requirement: Runtime contract lifecycle

`## Runtime Contract` MUST describe the single lifecycle submit tool, then `job_id`, then `get_job`, then `list_artifacts`, with `cancel_job` from that job id.

#### Scenario: Tool chain

- **WHEN** a long-running Skill runs a Job
- **THEN** it follows submit tool → `job_id` → `get_job` → `list_artifacts`, and cancellation uses `cancel_job`

### Requirement: Contract names the start tool

The Execution subsection MUST state which MCP tool starts the Job.

#### Scenario: Audio and meeting start tools

- **WHEN** `vd-audio` or `vd-meeting` starts a Job
- **THEN** `vd-audio` starts with `process_audio` and `vd-meeting` starts with `process_meeting`, and the tool returns a Job `id` also called `job_id`

### Requirement: Progress prefers get_job

Progress reporting MUST prefer MCP `get_job` plus agent wakeup or schedule. It MUST NOT probe HTTP, `curl`, or sockets, and it MUST NOT use a shell `until` or `while` poll loop. One CLI status call MAY use `vdctl api job.status … --json` and MUST NOT assign a shell variable named `status`.

#### Scenario: Preferred wait

- **WHEN** a skill waits
- **THEN** it uses MCP `get_job` plus agent wakeup or schedule, and it does not write shell poll loops

#### Scenario: One CLI call

- **WHEN** a skill must use the CLI once
- **THEN** it may call `vdctl api job.status … --json` and must not assign a shell variable named `status` (readonly in zsh); it uses `job_status` or `st`

### Requirement: Adaptive progress wait

A skill MUST NOT poll every 10, 15, or 30 seconds. The floor MUST be 60 seconds and the default MUST be 90 seconds. When `unit` is `chunk` and `total` is set, `remaining = total - processed` (missing `processed` counts as 0) and `interval_sec = clamp(90, 300, remaining * 45)`. Missing counters wait 90 seconds. Near the end (`progress` ≥ 90 or only fix or merge steps left) the wait is 60–90 seconds.

#### Scenario: Chunk formula

- **WHEN** `unit` is `chunk` and `total` is set
- **THEN** the next wait uses that clamp formula

#### Scenario: Near the end

- **WHEN** `progress` is at least 90 or only fix or merge steps remain
- **THEN** the wait is 60–90 seconds

### Requirement: Bare sleep without a status check

A bare long `sleep` without a status check MUST NOT be used to wait on a Job.

#### Scenario: Sleep is not a status check

- **WHEN** a Skill waits between progress checks
- **THEN** it does not use a bare long sleep that never checks status

### Requirement: Moving counters mean the job is alive

Moving `processed`, `total`, or `phase` MUST be treated as liveness even when overall percent stays at 0.

#### Scenario: Zero percent still alive

- **WHEN** overall percent stays at 0 but `processed`, `total`, or `phase` changes
- **THEN** the Job is treated as alive

### Requirement: Results use list_artifacts

After the Job is `completed`, results MUST be discovered with `list_artifacts`.

#### Scenario: Completed job

- **WHEN** `get_job` reports `completed`
- **THEN** the Skill calls `list_artifacts` with the Job id

### Requirement: Cancellation uses cancel_job

Cancellation MUST call `cancel_job` instead of starting a second Job.

#### Scenario: User asks to stop

- **WHEN** the user asks to stop processing
- **THEN** the Skill calls `cancel_job` with the Job id and does not start another Job

### Requirement: Failures do not auto-retry

When a Job fails, the skill MUST report the Runtime error. It MUST NOT retry automatically unless the user explicitly asks, except an artifact conflict, which offers overwrite versus continue and retries once with the user's pick.

#### Scenario: Artifact conflict retry

- **WHEN** `get_job` fails with `output already exists`, `AlreadyExists`, or «output exists»
- **THEN** the skill offers overwrite versus continue and retries once with the user's pick, and it does not loop

#### Scenario: Other failures

- **WHEN** a Job fails for a reason other than an artifact conflict or the documented Metal path
- **THEN** the skill reports the Runtime error and does not retry automatically unless the user explicitly asks

### Requirement: Platform install pipeline

`vdctl install` MUST run binaries, then Runtime, then Skills, then build the Bundle, then install the Bundle, then verify.

#### Scenario: Install order

- **WHEN** a user runs `vdctl install`
- **THEN** that order is followed and the user does not edit MCP configuration manually

### Requirement: Platform update pipeline

`vdctl update` MUST run binaries, then Runtime, then Skills, then rebuild the Bundle, then reinstall the Bundle, then verify.

#### Scenario: Update refreshes all three

- **WHEN** the platform is updated
- **THEN** Runtime, Skills, and Bundles refresh automatically

### Requirement: MCP management commands

`vdctl mcp` MUST provide `install`, `uninstall`, `build`, `update`, `verify`, `status`, and `list`.

#### Scenario: Retired names

- **WHEN** older command names are used
- **THEN** `install` replaces former `register`, and `uninstall` replaces `unregister`

### Requirement: Optional gateway process commands

`vdctl mcp start`, `stop`, and `restart` MUST remain optional gateway process commands.

#### Scenario: Process control

- **WHEN** an operator controls the gateway process through `vdctl`
- **THEN** the commands are `vdctl mcp start`, `vdctl mcp stop`, and `vdctl mcp restart`

### Requirement: Install filters

`vdctl mcp install` and `uninstall` MUST accept `--apps`, `--skills`, `--exclude`, `--no-skills`, and `--dry-run`.

#### Scenario: Dry run

- **WHEN** a user runs `vdctl mcp install --dry-run`
- **THEN** the filters and dry-run flag are the documented install and uninstall filters

### Requirement: Discovery command

`vdctl discover` MUST support optional `--json`.

#### Scenario: JSON discovery

- **WHEN** Desktop or CI needs discovery data
- **THEN** it can run `vdctl discover --json`

### Requirement: JSON state commands

`vdctl mcp status`, `vdctl skills list`, and `vdctl skills status` MUST support `--json`.

#### Scenario: Shared JSON surfaces

- **WHEN** Desktop or CI reads MCP or Skill state
- **THEN** it uses the same `--json` surfaces as the CLI

### Requirement: Verify checks

`vdctl mcp verify` MUST check that the Bundle is present, the Gateway launches, the Runtime is reachable, Skills are synchronized as `Skills ✔ (N installed)`, and applications are updated or MCP is registered.

#### Scenario: Successful verify line

- **WHEN** verification succeeds
- **THEN** Skills are reported synchronized with the installed count

### Requirement: Installer adapters

`vdctl` MUST own one installer adapter per AI application for Claude, Cursor, ChatGPT, VS Code, OpenCode, Crush, and Gemini CLI.

#### Scenario: Adapter scope

- **WHEN** a new AI application is added
- **THEN** it needs only a new adapter entry that knows install location, Bundle or MCP registration, and verification, and nothing else

### Requirement: Skills independent from bundles

Skills MUST stay independent from Bundles, which stay independent from the Runtime.

#### Scenario: Separate update

- **WHEN** Skills change
- **THEN** they can update without being Bundle contents, and the local `.mcpb` remains a gateway install artifact rather than a Skill pack

### Requirement: vdctl is the only installer

`vdctl` MUST be the only installer, with that one installation command preparing the complete platform.

#### Scenario: Single install command

- **WHEN** a user prepares the platform locally
- **THEN** `vdctl` performs install and update, and the user does not hand-edit MCP configuration

### Requirement: Release packaging is outside ADR 0005

Skill release packaging (ZIP, DXT, GitHub Release upload) MUST stay out of ADR 0005 and follow ADR 0009.

#### Scenario: Catalog versus release

- **WHEN** local install is described
- **THEN** the Skill catalog is `$VD_HOME/skills` (repo `skills/` in the workspace), and ZIP or DXT publishing is not part of that ADR

### Requirement: Two skill lifecycles do not share tooling

Local development and end-user distribution MUST NOT share tooling.

#### Scenario: Split ownership

- **WHEN** duties are assigned
- **THEN** `vdctl` installs and integrates Skills, project tooling packages Skills, and release infrastructure distributes Skills

### Requirement: ADR 0005 stays local authority

ADR 0005 MUST remain authoritative for the local Skill lifecycle and the local MCP Bundle (`.mcpb`).

#### Scenario: Bundle build stays in vdctl

- **WHEN** `$VD_HOME/bundles/voxdecoder.mcpb` is built
- **THEN** `vdctl mcp build` does it as local integration, and ADR 0009 does not move that build out of `vdctl`

### Requirement: vdctl packaging non-ownership

`vdctl` MUST NOT generate Skill ZIPs, Skill-pack or DXT files, release packaging, or GitHub Release uploads.

#### Scenario: Local update is not a release

- **WHEN** a developer runs `vdctl mcp update`
- **THEN** the path is discover, validate, sync Skills, assemble the MCP Bundle, install, and verify, and it never produces Skill release packages

### Requirement: Project tooling packages skills

Project tooling MUST build distributable Skill packages from `skills/`, including per-Skill ZIPs, aggregated or app-specific Skill-packs or DXT files, and release artifacts prepared for CI.

#### Scenario: No vdctl required to package

- **WHEN** a machine without `vdctl` packages the repo
- **THEN** it can still produce Skill release artifacts

### Requirement: Tooling does not install skills

Project tooling MUST NOT install Skills or Bundles into local AI applications or replace `vdctl mcp update` for developer iteration.

#### Scenario: Package command is not install

- **WHEN** `npm run package:skills` runs
- **THEN** it does not write AI-application config and does not install Skills into those apps

### Requirement: CI publishes skill artifacts

CI MUST own GitHub Release upload, artifact publishing, and release validation such as checksums and the expected file set.

#### Scenario: Publishing is not a local step

- **WHEN** a developer runs a local command
- **THEN** publishing is never a required step of that command

### Requirement: Developer loop

The developer loop MUST be edit `skill.md`, then `vdctl mcp update`, then local AI applications with `$VD_HOME/skills` and the local `.mcpb`, with no ZIP, DXT, or Release upload.

#### Scenario: Iteration

- **WHEN** a developer iterates on a Skill
- **THEN** they do not generate ZIP or DXT files

### Requirement: Distribution workflow

Distribution MUST run from `skills/` through project package tooling to a per-Skill ZIP and a Skill pack, then CI validates and uploads to a GitHub Release.

#### Scenario: Release artifact names

- **WHEN** a release is uploaded
- **THEN** the typical layout is `vd-audio.zip`, `vd-meeting.zip`, and `voxdecoder-skills.dxt`

### Requirement: Local bundle is not distributable

`voxdecoder.mcpb` MUST remain a non-distributable local integration artifact produced by `vdctl mcp build` and consumed via `vdctl mcp install`.

#### Scenario: Distinct from a release

- **WHEN** a Bundle is built
- **THEN** that build is not Skill release packaging

### Requirement: Skill zips and packs are distributable

`vd-audio.zip` and the other per-Skill ZIPs, and the Skill pack `voxdecoder-skills.dxt`, MUST be distributable release artifacts produced by project tooling.

#### Scenario: End-user consumption

- **WHEN** an end user installs a release
- **THEN** they use the AI application's supported flow or place extracted Skills where that app expects them, outside `vdctl` packaging

### Requirement: Do not confuse dxt with mcpb

Skill release names MUST stay unambiguous so they are not mistaken for the local gateway Bundle, including when format evolution would otherwise fold Skill packs into `vdctl mcp build`.

#### Scenario: Preferred pack name

- **WHEN** a Skill pack is named
- **THEN** the preferred name stays explicit, for example `voxdecoder-skills.dxt`, while `.mcpb` remains the gateway Bundle even though Anthropic's Desktop Extension format moved from `.dxt` toward `.mcpb`

### Requirement: Current package commands

`npm run build:skills` MUST stage trees under `dist/skills/staging` without installing, while `npm run package:skills` writes ZIP and DXT files under `dist/skills`.

#### Scenario: Package writes archives

- **WHEN** `npm run package:skills` runs
- **THEN** it writes per-Skill ZIP files and a DXT Skill pack under `dist/skills`

#### Scenario: Clean

- **WHEN** staging or package output is removed
- **THEN** the documented command is `./packaging/skills/package.sh clean`

#### Scenario: Names may evolve

- **WHEN** ADR 0009 is read beside `packaging/skills/README.md`
- **THEN** the ADR says exact script names may evolve while the intent stays fixed, and the packaging README states the current commands `npm run build:skills`, `npm run package:skills`, and `package.sh` `build`, `package`, and `clean`

### Requirement: Future release script

`npm run release:skills` MUST remain a future command that can package, validate, and stage artifacts, while publishing stays CI's job.

#### Scenario: Not a publisher

- **WHEN** that future script runs
- **THEN** it does not publish to GitHub Releases

### Requirement: Packaging tree

Skill release packaging MUST live under `packaging/skills/` with `manifest.json`, `package.sh`, and `README.md`.

#### Scenario: Output tree

- **WHEN** packaging runs
- **THEN** `dist/skills/` receives `vd-audio.zip`, `vd-meeting.zip`, and `voxdecoder-skills.dxt`, and each `<id>.zip` contains `<id>/SKILL.md`

### Requirement: DXT pack layout

`voxdecoder-skills.dxt` MUST be a Skill pack of `manifest.json` plus `skills/<id>/…`, not the local gateway Bundle.

#### Scenario: Not an mcpb

- **WHEN** the `.dxt` artifact is opened
- **THEN** it is the Skill pack and not `$VD_HOME/bundles/voxdecoder.mcpb`

### Requirement: v1 release formats

Supported v1 Skill release formats MUST be one ZIP per Skill (`vd-audio.zip`, `vd-meeting.zip`, and further Skill ZIPs) and a DXT Skill pack.

#### Scenario: More formats later

- **WHEN** another distribution format is added
- **THEN** project tooling and CI may add it without changing `vdctl`

### Requirement: Skill packages are not runtime substitutes

Skill packages MUST remain a separate artifact class from platform binary archives, not a substitute for Runtime or binary installs.

#### Scenario: Alongside platform releases

- **WHEN** CI uploads artifacts
- **THEN** Skill artifacts may sit alongside or as a defined subset of platform Releases, and they do not replace those binaries

### Requirement: Reject crossed workflows

`vdctl` emitting Release ZIPs, or `npm run package:skills` writing AI-application config, MUST be rejected.

#### Scenario: Workflows stay split

- **WHEN** someone crosses local install and release packaging
- **THEN** that cross is out of scope and rejected

### Requirement: ADR 0009 non-goals

ADR 0009 MUST NOT change the Skill Runtime Contract or `skills/TEMPLATE.md`, move local `.mcpb` build out of `vdctl`, require ZIP generation during everyday workspace development, make `vdctl` publish to GitHub Releases, or define AI-app install UX beyond installing Release artifacts through supported flows.

#### Scenario: Everyday development

- **WHEN** a developer edits a Skill locally
- **THEN** ZIP or DXT generation is not required

### Requirement: Cleanup is optional and opt-in

Cleanup after a successful `vd-audio` or `vd-meeting` Job MUST stay an optional opt-in pass that does not run automatically.

#### Scenario: User must agree

- **WHEN** a transcript Job completes
- **THEN** cleanup runs only after the user explicitly agrees, and the agent never edits outside the selected strategies

### Requirement: Cleanup question control

Cleanup strategy questions MUST use AskUserQuestion with `multiSelect: true`, Next only after at least one selection, and decline only through the client Skip control.

#### Scenario: Skip is not a list item

- **WHEN** the questions are shown
- **THEN** the option list does not contain "Skip cleanup" or "None of these"; Q1 Skip means no cleanup and Q2 Skip means no optional style strategies

#### Scenario: Boxes start unchecked

- **WHEN** the question is rendered
- **THEN** boxes are not pre-checked, markdown `[x]` does not pre-select, there are at most four options per question, and the question text tells the user to select every option marked Recommended for the defaults

### Requirement: No intermediate results menu

After the primary artifact is linked, the skill MUST immediately offer cleanup, without a prior menu of show in chat, open file, both, cleanup, or done.

#### Scenario: Link then cleanup

- **WHEN** results are presented
- **THEN** the next step is the cleanup multiSelect, not a later menu item

### Requirement: Shipped cleanup question

Question 1 MUST use the shipped skill prompt, including the "All recommended" choice. ADR 0011 remains the policy: conservative cleanup, do not invent.

#### Scenario: Question 1 prompt

- **WHEN** `vd-audio` or `vd-meeting` shows Question 1
- **THEN** the prompt says "The transcript is ready: [basename](file:///…)", then "Which cleanup strategies? Select at least one (required for Next).", then "Pick \"All recommended\" for one click, or choose individually. Client Skip = leave transcript as-is.", with "All recommended — applies the three below in one click (Recommended)", "Fix obvious ASR mistakes (Recommended)", "Normalize technical terminology (Recommended)", and "Remove noise / эканье-аканье / husks + normalize formatting (Recommended)"

#### Scenario: All recommended is shorthand

- **WHEN** the user selects All recommended, alone or with any of the other three
- **THEN** the skill applies all three Recommended strategies and does not treat All recommended as a fourth strategy of its own

#### Scenario: Partial selection

- **WHEN** the user selects only a subset of the three individual options and not All recommended
- **THEN** exactly that subset is applied

### Requirement: Question 2 style strategies

Question 2 MUST be asked only when Question 1 was answered rather than client-Skipped, offering only the two style strategies.

#### Scenario: Question 2 text

- **WHEN** Question 2 is shown
- **THEN** the text is "Optional style strategies? Select at least one (required for Next), or Skip for none." with "Make spoken language more natural" and "Remove filler words (типа / как бы / mid-sentence discourse)"

#### Scenario: Skip results

- **WHEN** the client Skip control is used
- **THEN** Skip on Question 1 applies nothing, and Skip on Question 2 applies no style strategies

### Requirement: Recommended bundle starts unchecked

Fix obvious ASR mistakes, Normalize technical terminology, Remove obvious speech-recognition noise, and Normalize formatting MUST be the recommended bundle. Style-changing strategies MUST stay off unless explicitly selected. Boxes MUST start unchecked, so the recommended bundle is chosen by selecting those options or "All recommended", not by a pre-checked box.

#### Scenario: Recommended bundle

- **WHEN** defaults are described
- **THEN** those four strategies are the recommended bundle, and style-changing strategies stay off unless explicitly selected

#### Scenario: User still must select

- **WHEN** the AskUserQuestion UI is shown
- **THEN** boxes start unchecked and Next requires at least one selection

### Requirement: Fix obvious ASR mistakes

Fix obvious ASR mistakes MUST repair only obvious speech-recognition errors: duplicated words, merged words, split words, duplicated punctuation, whitespace, and obvious spelling artifacts.

#### Scenario: Documented repairs

- **WHEN** this strategy is selected
- **THEN** examples include `этотоже` to `это тоже` and `каккак` to `как`

### Requirement: Normalize technical terminology

Normalize technical terminology MUST correct only highly certain technical names, without guessing.

#### Scenario: Unknown terms

- **WHEN** a term is not highly certain
- **THEN** it stays unchanged, including unknown product names, APIs, package names, frameworks, programming languages, and companies

#### Scenario: Glossary

- **WHEN** glossary or `docs` material is available
- **THEN** the skill uses it and still does not guess

### Requirement: Remove obvious recognition noise

Remove obvious speech-recognition noise MUST remove recognition artifacts that clearly do not carry meaning, including repeated filler syllables, эканье/аканье, stutter affirmation runs, recognition garbage, accidental repeated fragments, orphan or glued letter junk, and searching or empty particles without content.

#### Scenario: Noise examples

- **WHEN** this strategy is selected
- **THEN** examples include `ээээ`, `мммм`, `ииии`, `э-э-э`, `а-а-а`, `да-да-да-да`, `А В.`, `Во.`, and `Хмм.`

#### Scenario: Backchannels

- **WHEN** a turn has substantive content followed by trailing or redundant `Угу`, `Ага`, or `Мгм`
- **THEN** those trailing acks are stripped, a sole meaningful ack that is the turn's entire text is kept, including a sole-turn `Угу.` or `Ага.`, and local `vd-fix-disfluency` applies that same trailing-strip / sole-keep rule (ADR 0014)

#### Scenario: Echo invitations

- **WHEN** adjacent same-word echoes of short invites such as `давай`, `ладно`, or `хорошо` appear across a comma or period
- **THEN** they collapse to one, as in `Ну давай. Давай, давай.` becoming `Ну давай.`, real emphasis that adds meaning is not removed when uncertain, and the local CLI does the allowlisted deterministic form

#### Scenario: Empty husks

- **WHEN** a turn is an empty discourse husk with no propositional content, such as `Вот.`, `Кайф.`, or searching `Во, да-да-да… Хмм.`
- **THEN** the husk may be cleared while turn and paragraph boundaries stay, and mid-sentence `ну` or `вот` inside real speech stays unless Remove filler words is selected

#### Scenario: Combined skill label

- **WHEN** the skill option "Remove noise / эканье-аканье / husks + normalize formatting" is selected
- **THEN** it enables noise and formatting, and leaving `… HS. Угу. Угу.`, `Давай, давай.` echo residue, `А В.`, or `Во, да-да-да-да-да. Хмм.` is an incomplete pass

### Requirement: Normalize formatting

Normalize formatting MUST change presentation without changing wording, speaker labels, or person-name script or casing.

#### Scenario: Formatting examples

- **WHEN** this strategy is selected
- **THEN** whitespace, repeated punctuation, and obvious mixed-script token junk may change, as in `Да , конечно` to `Да, конечно` and `SРE` to `SRE`, and `Игорь` is not Latinized to `Igor` and turns are not collapsed onto one speaker

### Requirement: Make spoken language more natural

Make spoken language more natural MUST stay off unless explicitly selected, and when selected it can lightly simplify conversational speech.

#### Scenario: Style example

- **WHEN** the user selects this strategy
- **THEN** an example change is `Ну, в общем...` to `Да...`, and that style change is not applied otherwise

### Requirement: Remove filler words

Remove filler words MUST stay off unless explicitly selected, and it applies to mid-sentence discourse fillers inside otherwise substantive speech.

#### Scenario: Filler examples

- **WHEN** this strategy is selected
- **THEN** examples include `как бы`, `типа`, `в общем`, and `короче`, plus filler `наверное` or `как-то так` as the skills add, and these stay distinct from Recommended noise

#### Scenario: Meeting hedges

- **WHEN** `vd-meeting` applies this strategy
- **THEN** it keeps meaning and does not gut real hedges the speaker needed

### Requirement: Forbidden cleanup operations

Regardless of selected strategies, cleanup MUST NOT summarize, paraphrase, rewrite, improve style except under Make spoken language more natural when selected, reorder sentences, merge or split speaker turns, reassign or rename speakers, translate, infer missing information, remove meaningful repetitions that are not noise or stutter under a selected strategy, or invent terminology.

#### Scenario: Transcript stays a transcript

- **WHEN** cleanup is applied
- **THEN** the transcript remains a transcript

### Requirement: Speaker labels stay byte-for-byte

Cleanup MUST copy each `**Speaker**` header from the source byte-for-byte and edit body text only.

#### Scenario: No invented role labels

- **WHEN** a label is not already a source `**…**` header
- **THEN** cleanup does not introduce `room`, `merged`, `mix`, `track-0`, `SPEAKER_00`, `S0`, `S1`, branch ids, or filenames, and it does not replace `**Игорь**` or `**Владимир**` with `**room**`

#### Scenario: Verify or discard

- **WHEN** `.clean.md` is written
- **THEN** every clean `**Name**` already exists in the source and no new label appears; if verification fails, or a real name was dropped, or everyone collapsed to one speaker, the clean file is discarded and redone

#### Scenario: Meeting sole-turn ack check

- **WHEN** `vd-meeting` verifies a clean file
- **THEN** it also checks that a sole-turn `Угу.` was kept when it was a sole-turn ack

### Requirement: Do not Latinize names

Cleanup MUST NOT Latinize or transliterate speaker names or other proper names' script unless the source already used that script.

#### Scenario: Игорь stays Игорь

- **WHEN** the source uses `Игорь`
- **THEN** cleanup does not write `Igor`, and `vd-meeting` also does not retitle everyone `Игорь` or drop `Владимир` or other speakers

### Requirement: Preserve unprotected content

Cleanup MUST NOT change meaning, facts, chronology, technical content, speaker attribution, timestamps, uncertainty, or document structure except for edits a selected strategy explicitly allows.

#### Scenario: Turn boundaries

- **WHEN** speaker turns are cleaned
- **THEN** turns are not merged, split, reordered, or reassigned

### Requirement: Conservative uncertainty rule

When cleanup is uncertain, the original transcript MUST be preserved.

#### Scenario: Preserve the original

- **WHEN** confidence is insufficient
- **THEN** the original transcript is preserved and is not modified, and false negatives are preferred over false corrections

### Requirement: Uncertain corrections are mentioned

An uncertain correction MUST be mentioned separately instead of being applied silently.

#### Scenario: Possible correction note

- **WHEN** a possible correction such as `JS Fidls` to `JSFiddle` is uncertain
- **THEN** it is reported as a possible correction that was not applied automatically because confidence is insufficient

### Requirement: Cleanup writes a new sibling

Accepted cleanup MUST write a new sibling file by default and overwrite only when the user explicitly asks.

#### Scenario: Sibling names

- **WHEN** cleanup is accepted
- **THEN** `vd-audio` writes `*.clean.md` or `*.clean.txt` next to the primary transcript, `vd-meeting` writes `meeting_….clean.md`, and the applied strategies are listed briefly

#### Scenario: Structured artifacts

- **WHEN** a structured artifact such as `meeting.json` exists
- **THEN** it stays unchanged unless the user asks to update it too

### Requirement: Cleanup file location

Cleaned files MUST be siblings of the primary transcript in the conversation project root, not the VoxDecoder source checkout unless that checkout is the selected project.

#### Scenario: Absolute directories

- **WHEN** a transcript-producing skill submits a Job
- **THEN** it passes the absolute directories that skill requires, and omitting them writes into Runtime `.`, which is the vdctl workspace

#### Scenario: Media elsewhere

- **WHEN** media lives outside the project
- **THEN** artifacts still follow the project folder, or the user's explicit next-to-media choice, and media is not copied unless asked

### Requirement: Cleanup is one tight pass

Opted-in cleanup MUST run as one read of the primary transcript, one write of the sibling, and one model pass that applies every selected strategy together.

#### Scenario: No extra runtime calls

- **WHEN** cleanup runs
- **THEN** the agent does not re-poll the Runtime, does not call `get_job`, `list_artifacts`, re-plan, or an exploratory shell, does not ask another AskUserQuestion mid-pass, and does not narrate each fix

#### Scenario: Chat output

- **WHEN** cleanup finishes
- **THEN** the transcript is not pasted into chat; chat gets the cleaned path, a short applied-strategy list, and an optional brief uncertain-fixes note

#### Scenario: Chunking

- **WHEN** context limits force chunking
- **THEN** chunks follow contiguous turn or paragraph boundaries, do not overlap, use the same strategy set, and stitch into one final write; `vd-meeting` states those boundaries as speaker turns

#### Scenario: Forbidden follow-ups

- **WHEN** cleanup has been agreed
- **THEN** play-by-play correction streams, multi-round rewrites, a re-read after a successful write, and summarizing the meeting or audio as a side effect are forbidden

#### Scenario: One-pass quality

- **WHEN** the single cleanup pass runs
- **THEN** every selected strategy is applied thoroughly under the conservative rule, uncertain items become a short chat note rather than another rewrite, and the stated goal is the highest-confidence corrections allowed by those strategies in the fewest tool calls and output tokens

### Requirement: Future local cleanup mapping

The cleanup strategies MUST stay compatible with the documented future local tools.

#### Scenario: Mapping

- **WHEN** local tools replace AI cleanup
- **THEN** Fix obvious ASR mistakes maps to `vd-fix-asr`, Normalize technical terminology to `vd-fix-terms`, Normalize formatting to `vd-fix-layout` plus `vd-fix-asr`, Remove speech-recognition noise to `vd-fix-asr`, and Make spoken language more natural and Remove filler words stay AI-only or a future optional module

#### Scenario: vd-fix-asr becomes primary

- **WHEN** deterministic `vd-fix-asr` (ADR 0010) becomes primary
- **THEN** the order is ASR, then `vd-fix-asr`, then optional AI cleanup, and AI cleanup becomes a final review layer

### Requirement: Skills delegate as local tools mature

As local cleanup capabilities mature, Skills MUST increasingly delegate cleanup to those deterministic local tools.

#### Scenario: Same experience

- **WHEN** either transcript-producing Skill offers cleanup
- **THEN** the user gets the strategies documented for that Skill, and until `vd-fix-asr` owns primary cleanup the Skill may offer the optional AI pass

### Requirement: Reply in conversation language

`vd-audio` and `vd-meeting` are written in English, and replies MUST use the user's language or the agent's configured conversation language.

#### Scenario: Do not force English

- **WHEN** the user is not speaking English
- **THEN** user-facing messages are not switched to English only because the skill document is English

### Requirement: Do not invent URL downloads

For online media, `vd-audio` and `vd-meeting` MUST pass URLs through to the Runtime without inventing download steps, calling `vd-url`, or injecting `import-url` into Jobs.

#### Scenario: Runtime resolves first

- **WHEN** a YouTube or http(s) media URL is the source
- **THEN** `vd-audio` uses `audio.url` and `vd-meeting` uses `inputs[].url` or convenience `audio.url`, and the Runtime resolver (`vd-input` / `vd-url`) resolves local artifacts before planning or DAG build

### Requirement: Do not refuse URL-only requests

A URL-only request MUST be accepted without requiring a filesystem path when a media URL is present.

#### Scenario: Confirm and continue

- **WHEN** the user pastes only a link
- **THEN** the skill treats it as a URL, does not ask them to download first, confirms the URL, and may ask subtitles `ignore` (default), `prefer`, or `require`

### Requirement: Detect URL shapes

URL detection MUST accept `https://youtu.be/…`, `https://www.youtube.com/watch?v=…`, http(s) links ending in media extensions such as `.mp3`, `.wav`, `.m4a`, or `.mp4`, and other http(s) links the user clearly intends as the recording.

#### Scenario: XOR source

- **WHEN** both a file and a URL appear
- **THEN** `vd-audio` asks which one to use, and `vd-meeting` asks which one to use when both were given for the same input

### Requirement: Video extracts audio with ffmpeg

Video files MUST be accepted by preprocess extracting the audio track with ffmpeg (`extract-audio`).

#### Scenario: Audio uses the WAV

- **WHEN** `vd-audio` receives a video file
- **THEN** that extracted WAV is the Job source

#### Scenario: Meeting extracts before ASR

- **WHEN** `vd-meeting` receives a video track
- **THEN** preprocess extracts audio with ffmpeg before ASR or diarization

### Requirement: Numbered choices UX

Whenever the user chooses among options, the skill MUST present numbered options, one line each, with the default marked, rather than burying them in one prose paragraph.

#### Scenario: One block at a time

- **WHEN** several decisions are needed
- **THEN** the skill asks one question block at a time when possible and does not stack unrelated free-form prompts

### Requirement: Speed menu

Preprocess speed MUST default to 1× by omitting `speed`, offered as a numbered list of 1×, 1.5×, 2.0×, and 2.2×.

#### Scenario: Field values

- **WHEN** the user picks a speedup
- **THEN** 1× omits `speed`, 1.5× sets `speed: 1.5`, 2.0× sets `speed: 2.0`, and 2.2× sets `speed: 2.2`

#### Scenario: Quality preference

- **WHEN** the default is explained
- **THEN** 1× is preferred for quality, speedup trades accuracy or quality for wall time, and timestamps are remapped via TimeMap

### Requirement: Name the fix-ai model

The AI style-polish question MUST name the configured model, default OpenAI `gpt-4o`, set with `vdctl config set fix-ai.backend openai|gigachat|anthropic|ollama`.

#### Scenario: User already refused AI

- **WHEN** the user already said "no AI", «без ИИ», or similar
- **THEN** the skill skips the question and turns the pass off

### Requirement: AI polish fields

`vd-audio` and `vd-meeting` MUST pass the on-by-default style-polish pass on the field that skill ships.

#### Scenario: vd-audio no_ai

- **WHEN** `vd-audio` asks
- **THEN** Use it (default) omits `no_ai` or passes `no_ai: false`, and Skip it passes `no_ai: true`, writing back into the same transcript file after the deterministic `fix-*` stages

#### Scenario: vd-meeting ai_clean_enabled

- **WHEN** `vd-meeting` asks
- **THEN** Use it (default) omits `options.ai_clean_enabled` or passes true, and Skip it passes `options: { ai_clean_enabled: false }`, writing back into the final meeting transcript after meeting-merge

### Requirement: Cloud postprocess stays off by default

Cloud postprocess MUST default to skip and be offered only when a non-empty `prompts/` folder of `<n>.<provider>.md` or `<name>.<provider>.md` files exists beside the media.

#### Scenario: Explicit yes

- **WHEN** the folder exists
- **THEN** the skill asks with a numbered choice, states plainly that this will send the transcript to the provider (the documented example is OpenAI), never defaults to use, and uses OpenAI, Anthropic, or GigaChat as the prompt-file chain

#### Scenario: Field names differ

- **WHEN** the user accepts
- **THEN** `vd-audio` sets `cloud_postprocess: true` (omit or false to skip) and `vd-meeting` sets `options: { cloud_postprocess: true }` (omit `options.cloud_postprocess` or pass false to skip)

#### Scenario: Empty prompts folder

- **WHEN** `prompts/` is missing or empty
- **THEN** the question is skipped

### Requirement: Output directory choice

When the media directory is not the conversation project root, the skill MUST offer conversation project folder (default) or next to media before execute, and show the chosen absolute path in the confirmation.

#### Scenario: Forbidden checkout

- **WHEN** the selected chat project is not the VoxDecoder source tree
- **THEN** results are not written there; if they land there by mistake they are moved and the next Job's directory is fixed

#### Scenario: No project folder

- **WHEN** the host has no usable project folder
- **THEN** the skill uses the client's usual user-files or attachments area and still does not use the VoxDecoder checkout by accident

### Requirement: Output directories by skill

`vd-audio` MUST pass absolute `output_dir` and MUST pass `working_dir` when set. `vd-meeting` MUST pass absolute `working_dir` and prefers the same for `output.dir`.

#### Scenario: vd-audio directories

- **WHEN** `vd-audio` submits
- **THEN** it always passes absolute `output_dir` and passes `working_dir` when set; omitting `output_dir` is a bug because Runtime `.` is the vdctl workspace

#### Scenario: vd-meeting directories

- **WHEN** `vd-meeting` submits
- **THEN** it always passes absolute `working_dir` and prefers the same for `output.dir`, and it refuses `execute: true` if those are unset or would land in the VoxDecoder checkout while the chat project is elsewhere

### Requirement: Do not copy media into the project

Media paths MUST stay on the real files and are not copied into the project unless the user asks.

#### Scenario: Absolute media path

- **WHEN** media lives outside the conversation project
- **THEN** `vd-audio` keeps `audio.path` absolute and `vd-meeting` keeps `inputs[].path` absolute

### Requirement: Progress status line

While a Job runs, the skill MUST poll with `get_job` until `completed`, `failed`, or `cancelled`, including `progress`, `phase`, `processed`, `total`, and `unit` in the user-facing status when present.

#### Scenario: Example status

- **WHEN** those fields are present
- **THEN** an example line is `18% · transcribing · 3/12 chunk`, and `processed`, `total`, and `unit` are not omitted

### Requirement: No HTTP or socket polling

Progress checks MUST NOT use HTTP polling (`curl`, `/health`, `/jobs/…`) or inspect Runtime sockets directly.

#### Scenario: Runtime already answering

- **WHEN** a Job is already running or the Runtime answers
- **THEN** the skill uses `get_job`, `cancel_job`, and `list_artifacts`, never polls over HTTP, and does not suggest lifecycle commands

### Requirement: Liveness before escalation

The skill MUST NOT treat a Job as stuck while `processed`, `total`, or `phase` moves, including while `progress` stays at 0 during `transcribe`.

#### Scenario: Escalate only after several quiet checks

- **WHEN** none of `progress`, `phase`, `processed`, or `total` changes across several checks at the adaptive interval and there is no Runtime error
- **THEN** the skill may escalate, and it does not cancel or restart merely because percent is flat

### Requirement: Duration estimates stay rough

The skill MUST tell the user that duration estimates are rough.

#### Scenario: vd-audio ballparks

- **WHEN** `vd-audio` estimates
- **THEN** short audio of about 1–5 minutes of media often takes 1–5 minutes of Job time, longer media, video, or URL import often takes several minutes to tens of minutes, and URL resolve downloads first

#### Scenario: vd-meeting ballparks

- **WHEN** `vd-meeting` estimates
- **THEN** short inputs often take a few minutes, full meetings often take several minutes to tens of minutes, and URL import adds download time up front

### Requirement: Clickable artifact links

Artifact paths MUST be presented as clickable markdown links whose text is the basename and whose href is `file://` plus the absolute path, with spaces percent-encoded.

#### Scenario: Not a bare path

- **WHEN** a result is shown
- **THEN** the skill does not paste a long absolute path as plain monospace or prose without a link

#### Scenario: Later paste

- **WHEN** the user later asks to see the transcript in chat
- **THEN** the skill reads the file and pastes it, truncating with a note only if it is extremely long

### Requirement: Prefer the final transcript artifact

`vd-audio` results MUST prefer the final fixed transcript when present, often named `*.fixed.txt` or `*.fixed.md`.

#### Scenario: Otherwise best transcript

- **WHEN** no fixed transcript artifact is present
- **THEN** the skill uses the best available transcript artifact

### Requirement: Prefer the dated meeting markdown

`vd-meeting` results MUST prefer `meeting_YYYY-MM-DD_<participants>.md` as the main deliverable and keep the matching `.json` for machine use.

#### Scenario: Speaker header rule

- **WHEN** that markdown is described
- **THEN** a speaker header appears only when the speaker changes, and consecutive same-speaker turns are blank-line paragraphs under one `**Name**`

### Requirement: Meeting failure stops the job

If any `vd-meeting` pipeline step or node fails, including one participant track in a parallel meeting, the Job MUST end as `failed`.

#### Scenario: No sibling success

- **WHEN** one branch fails and another survives
- **THEN** the surviving branch is not treated as success, the Runtime error and failed node id are reported when present, and the skill does not keep polling after `failed` or `cancelled`

### Requirement: Recovery when the runtime is down

If the Runtime cannot be reached, the skill MUST ask before starting it and suggest `vdctl ensure` rather than unconditional `vdctl up`.

#### Scenario: Unreachable errors

- **WHEN** the error is `connection refused`, `runtime unavailable`, `cannot connect to vd-srv`, or `health → unavailable`
- **THEN** the skill asks whether to start the Runtime and suggests `vdctl ensure`, which starts the Runtime only if it is not already running

### Requirement: Recovery when MCP tools are missing

If MCP tools are unavailable, the skill MUST NOT suggest `vdctl up` or `vdctl ensure`.

#### Scenario: Install or verify

- **WHEN** the error is `No MCP server configured`, `Tool not found`, or `process_audio` or `process_meeting` does not exist
- **THEN** the skill asks the user to install or verify MCP integration and suggests `vdctl mcp verify` or `vdctl mcp install`

### Requirement: Metal buffer recovery

A Metal or GPU resource failure such as `Failed to create metal resource: Buffer` MUST prefer retry, because `vd-gigaam` chunks long audio into windows of at most 20 seconds and auto-retries on CPU if a buffer allocation still fails.

#### Scenario: Explicit CPU path

- **WHEN** retry still fails or the user wants CPU
- **THEN** the skill sets `device: "cpu"` and re-runs, does not switch engine only for Metal OOM, and does not loop the identical Metal-only setup

#### Scenario: Which tool receives device

- **WHEN** `device` is set
- **THEN** `vd-audio` sets it on `process_audio`, and `vd-meeting` sets it on `process_meeting` or `process_audio` with the same inputs

### Requirement: Do not treat every error as start the runtime

Connectivity, MCP, and Job failures MUST be classified with the recovery rules rather than treated as "start the Runtime".

#### Scenario: Classification

- **WHEN** an error is reported
- **THEN** unreachable Runtime, missing MCP tools, Metal resource errors, and ordinary Job failures follow their own recovery paths

### Requirement: vd-audio entry

`vd-audio` MUST plan and run audio processing Jobs via MCP `process_audio` / `plan.audio`.

#### Scenario: Audio start tool

- **WHEN** the skill purpose names the audio entry
- **THEN** `vd-audio` starts a Job with `process_audio` (`plan.audio`)

### Requirement: Prefer MCP over invented paths

`vd-audio` MUST prefer MCP tools over inventing file paths.

#### Scenario: Ask before execute

- **WHEN** `vd-audio` is ready to run
- **THEN** it asks for confirmation before `execute: true`

### Requirement: Default audio job includes fix-layout

The default audio Job MUST include layout fixing (`fix-layout`) after casing, ASR, and terms, producing readable paragraphs without changing lexical content.

#### Scenario: Layout stage

- **WHEN** the user does not disable that default
- **THEN** the Job includes `fix-layout` after those earlier stages

### Requirement: Audio input kinds

`vd-audio` media MUST be exactly one of `path`, `uri`, `url`, or `artifact` on the MCP `audio` field.

#### Scenario: Mapping

- **WHEN** the user supplies a source
- **THEN** a local audio or video file maps to `path`, `file://…` maps to `uri`, a YouTube or http(s) media URL maps to `url`, and a prior Runtime artifact id maps to `artifact`

### Requirement: Multi-file meetings leave vd-audio

A shared mix plus per-speaker tracks, or a request for a meeting transcript, MUST use `vd-meeting` and `process_meeting`, not the `vd-audio` single-file flow.

#### Scenario: Durations differ

- **WHEN** those track durations differ
- **THEN** `vd-audio` presents the `vd-audio --meeting` choices: Yes same start maps to `meeting.alignment.mode: end`; No different times asks who started earlier and maps to `start` or `end`; Determine automatically is the default and mix-matches a participant head at 0 versus a late join

#### Scenario: Do not keep longest

- **WHEN** that choice is required
- **THEN** the skill does not silently keep planner default `longest` / `pad-start`

### Requirement: Classify multiple attachments

`vd-audio` MUST classify every attachment in one message by extension.

#### Scenario: One media file

- **WHEN** extensions include `.mp3`, `.wav`, `.m4a`, `.flac`, `.ogg`, `.mp4`, `.mov`, `.mkv`, or `.webm`
- **THEN** exactly one of those is the media input, and if more than one qualifies the skill asks which

#### Scenario: Other files are docs

- **WHEN** other files such as `.pdf`, `.docx`, `.doc`, `.xlsx`, `.txt`, `.md`, `.yaml`, `.yml`, `.csv`, slide decks, or glossaries are attached with the media
- **THEN** they fold into `docs` automatically, the skill does not ask a separate materials question, and it briefly confirms what was picked up

### Requirement: vd-audio asks for documents

`vd-audio` MUST ask about accompanying documents unless non-media files were already attached, using a numbered list and client Skip.

#### Scenario: Docs field

- **WHEN** the user provides a folder or file
- **THEN** it is passed as `docs` on `process_audio`; Skip or no materials omits `docs` so the Runtime defaults to `.`; document contents are not dumped into chat as a substitute

#### Scenario: Materials help but do not block

- **WHEN** the user declines materials
- **THEN** the skill says briefly that materials improve name and term correction and does not block the Job

### Requirement: vd-audio named contexts

A named Context the user already asked for MUST be passed as `context: ["<name>"]`, and `context` requires `working_dir`.

#### Scenario: Do not guess a context

- **WHEN** the request does not name a context
- **THEN** the skill does not ask "which context?" unprompted and proceeds with `docs` or omits both

#### Scenario: Context and docs combine

- **WHEN** both a context name and an ad hoc `docs` folder are present
- **THEN** both apply, resolved against `<working_dir>/.voxdecoder/contexts/<name>` from `vdctl context add <name> <file>...`

### Requirement: vd-audio leftovers

Before execute, if `*.prepared.*` or `*.fixed.txt` or similar leftovers exist beside the media or under `.voxdecoder/work/`, `vd-audio` MUST ask overwrite versus continue.

#### Scenario: Choices

- **WHEN** leftovers exist, or the user asked to re-run, «заново», or after bad quality
- **THEN** Overwrite / reprocess from scratch sets `overwrite: true` and is the default in that re-run case; Continue omits `overwrite` or sets `overwrite: false`

### Requirement: vd-audio confirmation

`vd-audio` MUST call `process_audio` with `execute: true` only after a short summary that includes the absolute output path and numbered Start / Cancel.

#### Scenario: Default fields

- **WHEN** the user confirms the defaults
- **THEN** `speed` is omitted, `overwrite: true` is passed only when chosen, `output_dir` is the conversation project root, and on macOS `device` is not set because the Runtime defaults to Metal

### Requirement: vd-meeting entry

`vd-meeting` MUST run meeting workflows via MCP `process_meeting` / `plan.meeting` and call MCP tools only.

#### Scenario: Meeting start tool

- **WHEN** the skill purpose names the meeting entry
- **THEN** `vd-meeting` starts a Job with `process_meeting` (`plan.meeting`) and calls MCP tools only

### Requirement: Meeting input roles

Each meeting media input MUST use exactly one of `path`, `uri`, `url`, or `artifact`, with role `room` (alias `merged`), `participant`, or `context`.

#### Scenario: Context cannot use url

- **WHEN** the role is `context`
- **THEN** only `path` or `uri` is allowed, `url` is forbidden, and the Runtime rejects `url` on context inputs

#### Scenario: Convenience room field

- **WHEN** a single shared recording is passed as `audio.url` or `audio.path`
- **THEN** the Runtime treats it as `role: room`

#### Scenario: URL role

- **WHEN** a link alone is ambiguous
- **THEN** the skill asks the user for the role, and a pasted link with no local file is usually `role: room`

### Requirement: Classify meeting paths with the tool

`vd-meeting` MUST call `classify_meeting_inputs` with every attached path, media and non-media together.

#### Scenario: Return shape

- **WHEN** the tool returns
- **THEN** `classified` has one entry per media input in order as `{ path, role, name, gender }`, and `context_paths` lists every non-audio/video file

#### Scenario: Role keywords

- **WHEN** a basename contains keywords such as `mix`, `merged`, `all`, `весь`, or `общ`
- **THEN** the role is `room` (alias `merged`); a per-speaker track is `participant` with the original script and casing preserved and never transliterated from Cyrillic to Latin

#### Scenario: Names

- **WHEN** the tool returns `name`
- **THEN** a Cyrillic name is passed unchanged as both the `participant` id and `meeting.participants.known[].name`; a plain-ASCII name such as `alice` is used as-is for the `participant` id and title-cased for `known[].name` (`Alice`) unless the user's prompt spelled it differently

#### Scenario: Context files are not recordings

- **WHEN** `context_paths` lists PDFs, DOCX, text, glossaries, or slide notes
- **THEN** they become `role: context` or `docs` without asking the user to re-confirm that they are not recordings

### Requirement: Never invent meeting gender

Gender MUST NOT be invented; it is only inferred from known tables, and ambiguous nicknames return null.

#### Scenario: Ambiguous names

- **WHEN** the name is `Alex`, `Саша`, or `Женя`
- **THEN** gender is null

#### Scenario: URL inputs have no basename

- **WHEN** an input is URL-only
- **THEN** the skill asks for `role`, `participant`, and `gender` instead of guessing

#### Scenario: Missing Gender heading

- **WHEN** the workflow says to see Gender
- **THEN** the same skill file does not contain a Gender section; the gender rules that are written are the filename-heuristic nulls and the participant tags below

### Requirement: Confirm uncertain gender

Uncertain gender guesses MUST be confirmed before execute.

#### Scenario: Prompt did not state gender

- **WHEN** the user's prompt does not state gender
- **THEN** the skill may infer it from names in filenames or known participant labels and confirms uncertain guesses before execute

### Requirement: Participants beyond recorded tracks

After classification, `vd-meeting` MUST ask once, in a skippable question, whether other participants were in the conversation besides the recorded tracks.

#### Scenario: No means stop

- **WHEN** the user says no, or ignores the question
- **THEN** the skill moves on, does not block, and does not re-ask; both the count and the optional names are skippable

#### Scenario: Expected count

- **WHEN** the user says yes and gives an exact number, a range, or an open-ended lower bound such as `8+`
- **THEN** `meeting.participants.expected` is `{ min, max }` and those bounds already include the recorded tracks, not only the extra count

#### Scenario: Optional names

- **WHEN** the user names unrecorded people as `Name[:tag]`
- **THEN** tags are `m`, `f`, `c`, or combinations `mc` and `fc`; no tag means gender and child are unknown; each becomes `meeting.participants.known[]` with `optional: true` and `constraints.gender` or `constraints.age`, where `age: { max: 12 }` represents the child marker and there is no separate boolean field

### Requirement: Do not claim gender improves diarization

The skill MUST NOT tell the user that gender improves diarization accuracy.

#### Scenario: What the hints are for

- **WHEN** the skill explains the question
- **THEN** it says `expected` can help diarization because pyannote and NeMo accept a speaker-count hint, but that hint is not wired to `vd-diarize` yet (stub only today), and `known[].constraints` do not feed the diarization algorithm; they help name and pronoun after a voice is matched to a person

### Requirement: Duration alignment

`vd-meeting` MUST probe room and participant durations with `ffprobe` or an equivalent, skip alignment when lengths match within about 50 ms, and otherwise present the three numbered choices with option 3 as the default.

#### Scenario: Choice mapping

- **WHEN** lengths differ
- **THEN** Yes same start sets `meeting.alignment.mode: end` (`pad-end`); No different start times asks which track started earlier, with longest or room earlier mapping to `start` (`pad-start`) and shorter earlier mapping to `end`; Determine automatically compares a short head of each shorter participant against the mix at `0` and at `mix_dur − part_dur` using Pearson on amplitude envelopes, then uses a confident match, else best-effort, else `end`

#### Scenario: Same rule as vd-audio --meeting

- **WHEN** the user accepts the default or skips clarifying
- **THEN** the skill runs auto, passes the resulting mode, and does not silently keep planner default `longest` / `pad-start`

### Requirement: Mix plus tracks choice

When both a room mix and participant tracks exist, `vd-meeting` MUST present the three numbered mix uses and keep the mix if the user declines diarization but still wants mix timing.

#### Scenario: Field mapping

- **WHEN** the user chooses
- **THEN** Diarize on mix sets `meeting.diarization.enabled` true or `auto` and `meeting.alignment.reference` `timeline` or omit or `auto`; Align to mix without diarize sets diarization false and reference `mix` or `auto` with diarize off; Tracks only sets diarization false and reference `none`

#### Scenario: Diarization table

- **WHEN** the user did not choose a mode
- **THEN** the skill offers the three choices; a request for speaker labels on the mix selects mode 1; mix for timing without diarize selects mode 2; ignore mix or only tracks selects mode 3; per-speaker tracks with no mix skip diarization and leave `alignment.reference` at its default

#### Scenario: Room only

- **WHEN** there is a room mix and no participant tracks
- **THEN** the skill proposes diarize, the mix may also be transcribed, and `purposes` defaults include `transcript` when diarization is off

#### Scenario: Auto still asks

- **WHEN** diarization policy is unset
- **THEN** the Runtime default is `auto`, and the skill still asks when a mix is present

### Requirement: Meeting context materials

Context documents MUST be passed as `inputs[].role: context` with `path`, or as top-level `docs`, with file-less pasted notes written to `./.voxdecoder/context/notes.md` and passed as `docs`.

#### Scenario: No binary in chat

- **WHEN** the user has a PDF or DOCX
- **THEN** the skill does not put that binary contents in chat

#### Scenario: Named contexts

- **WHEN** the user names a context such as "use my devops context" or "с контекстом коучинг"
- **THEN** the skill passes `context: ["<name>"]`, which requires `working_dir` and resolves `<working_dir>/.voxdecoder/contexts/<name>`; it does not ask which context unprompted; context combines with `docs` and `inputs[].role: context`

### Requirement: Meeting leftovers

Before `execute: true`, `vd-meeting` MUST ask overwrite versus continue when intermediates exist, without silently wiping work directories.

#### Scenario: Patterns

- **WHEN** any of `*.prepared.mp3`, `*.prepared.wav`, `*.prepared.txt`, `*.prepared.fixed.txt`, `*.timemap.json`, `*.segments.json`, `meeting_*.json`, `meeting_*.md`, or legacy `meeting.json` or `meeting.md` exist beside a media input, under `.voxdecoder/work/`, or in the chosen output dir
- **THEN** Overwrite sets `overwrite: true` and is the default for «перезапусти», «заново», «без старого 2×», or bad quality; Continue omits `overwrite` or sets false and is the default when resuming a cancelled or partial run whose quality was fine

#### Scenario: No third delete option

- **WHEN** leftovers are found
- **THEN** the skill does not invent a third option such as deleting the work dir by hand unless the user asks

### Requirement: vd-meeting confirmation fields

`vd-meeting` MUST call `process_meeting` with `execute: true` only after confirming inputs, the meeting model, alignment mode, and speed, including URLs, mix mode, and any `subtitles` choices.

#### Scenario: Fields passed

- **WHEN** the user confirms
- **THEN** default speed is omitted rather than passing `2.0`, `overwrite: true` is passed only for a fresh reprocess, absolute `working_dir` is always passed, `output.dir` is passed when set, and `meeting.alignment.mode` is passed when the duration prompt chose one

### Requirement: Meeting preserve rules

`vd-meeting` cleanup MUST keep `**Name**` lines byte-for-byte, including not Latinizing them, not retitling everyone `Игорь`, and not dropping `Владимир` or other speakers.

#### Scenario: JSON unchanged

- **WHEN** cleanup writes `meeting_….clean.md`
- **THEN** `meeting.json` stays unchanged unless the user asks to update it, and the clean file is not dropped into the VoxDecoder source tree by accident

### Requirement: Classify failures before lifecycle commands

A Job failure MUST be reported from `get_job` before any suggestion to start the Runtime.

#### Scenario: Artifact conflict uses leftovers choices

- **WHEN** the meeting Job fails with an artifact-exists error
- **THEN** the skill offers the prior-run choices and retries once with the user's pick
