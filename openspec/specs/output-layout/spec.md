# output-layout Specification

## Purpose

This capability is the transparent output layout for a processed input. Status: Implemented.

The default stage directory is `{input_parent}/out` via `out_dir_for_input`. `{stem}.raw.md` is on by default. `--ignore-raw` turns it off. `{stem}.ai.md` is the post-AI name.

Precedence is `-o` / `--output-dir`, then the `vd-audio` config `output_dir`, then `out/`. `out-2` is used only when a non-directory file named `out` blocks the folder. Repeat runs overwrite the same `out/`.

`$VD_HOME/cache/{key}` is the resume cache, not the user-visible stage folder. Cloud postprocess may use `.voxdecoder/work/` as scratch and writes finals into `out/`.

Source: `docs/adr/0023-transparent-output-layout.md`.

## Requirements

### Requirement: Pre-AI transcript copy
The deterministic pipeline’s final artifact, the end of `fix-layout` before Tier 2 or cloud postprocess touches it, MUST be copied into `out/` as `{stem}.raw.md`.

#### Scenario: Raw copy present by default
- **WHEN** a run finishes the deterministic pipeline
- **THEN** `out/` contains `{stem}.raw.md`
- **AND** that file is the pre-AI transcript, so a user can compare or fall back to it without opening `.voxdecoder/work/`

#### Scenario: Alongside the AI transcript
- **WHEN** Tier 2 or cloud postprocess also produces a final transcript
- **THEN** `{stem}.raw.md` sits in `out/` beside that AI-touched file

### Requirement: AI transcript name
The post-Tier-2 or cloud-postprocess transcript MUST be named `{stem}.ai.md` in `out/`.

#### Scenario: AI name
- **WHEN** Tier 2 or cloud postprocess writes the user-facing AI transcript
- **THEN** the file name is `{stem}.ai.md`

### Requirement: No bare stem markdown
The pre-AI file and the AI file SHALL be named `{stem}.raw.md` and `{stem}.ai.md`, never the bare name `{stem}.md`.

#### Scenario: Both labels explicit
- **WHEN** a user looks at a transcript file outside its folder
- **THEN** the pre-AI file is `{stem}.raw.md` and the AI file is `{stem}.ai.md`
- **AND** neither file is `{stem}.md`

### Requirement: Ignore raw flag
`vd-audio` flag `--ignore-raw` SHALL suppress writing the `{stem}.raw.md` copy, which is included by default.

#### Scenario: Default writes raw
- **WHEN** the user does not pass `--ignore-raw`
- **THEN** `{stem}.raw.md` is written

#### Scenario: Flag suppresses raw
- **WHEN** the user passes `--ignore-raw`
- **THEN** `{stem}.raw.md` is not written
- **AND** the flag’s own default is off, so the copy is included unless the user sets the flag

### Requirement: Intermediates in out
Every stage output, including `preprocess`, `transcribe`, and each `fix-*` stage, MUST be written into the default stage directory `{input_parent}/out` from `out_dir_for_input`, the same directory as the final result.

#### Scenario: Stage files visible
- **WHEN** preprocess, transcribe, or a `fix-*` stage writes an output and no output-directory override is set
- **THEN** that file is in `{input_parent}/out`
- **AND** it is a normal visible file the user can manage

### Requirement: Project assets stay in dot-voxdecoder
`.voxdecoder/` SHALL keep project assets — Named Contexts, dictionaries, and glossaries — while default stage files live in `out/`.

#### Scenario: Assets remain
- **WHEN** named contexts, dictionaries, or glossaries are stored
- **THEN** they stay in `.voxdecoder/`
- **AND** default stage files live in `out/`

### Requirement: File-level prune dropped
The dry-run, walk, and age-filter mechanism for `.voxdecoder/work/` MUST be dropped, because the user manages ordinary files in `out/` directly.

#### Scenario: User deletes outputs
- **WHEN** intermediates need to be removed
- **THEN** the user deletes them in `out/`, for example by removing that folder
- **AND** no dedicated file-level prune tool cleans `.voxdecoder/work/`

### Requirement: Runtime job prune unchanged
`vd-audio jobs prune` SHALL stay the Runtime job-queue pruner, filtering job records and status history through `job.prune`, unrelated to file-level intermediates.

#### Scenario: Queue prune
- **WHEN** the user runs `vd-audio jobs prune`
- **THEN** it prunes Runtime job records by status and age
- **AND** it does not become the cleaner for `out/` files

### Requirement: Output directory flag reused
The output directory override SHALL reuse the existing `vd-audio` flag `-o` / `--output-dir`, which already maps to `job.output.dir`, without adding a new flag.

#### Scenario: Existing flag
- **WHEN** the user sets the output directory on `vd-audio`
- **THEN** they pass `-o` or `--output-dir`
- **AND** that value is `job.output.dir`
- **AND** no additional override flag is introduced

### Requirement: Output directory precedence
The output directory MUST resolve as explicit `-o` / `--output-dir`, then the `vd-audio` config `output_dir`, then `{input_parent}/out`.

#### Scenario: Explicit flag wins
- **WHEN** the user passes `-o` or `--output-dir`
- **THEN** that path is the output directory

#### Scenario: Configured default
- **WHEN** the user omits the flag and the `vd-audio` config `output_dir` is set
- **THEN** that `output_dir` is the output directory

#### Scenario: Out fallback
- **WHEN** the user omits the flag and the `vd-audio` config `output_dir` is unset
- **THEN** the fallback is `{input_parent}/out` from `out_dir_for_input`

### Requirement: Configured default location
The configured output-directory default MUST live in the `vd-audio` config at `$XDG_CONFIG_HOME/vd-audio/config.json` or `~/.config/vd-audio/config.json` as key `output_dir`.

#### Scenario: vd-audio config
- **WHEN** a user sets the default output directory
- **THEN** it is stored as `output_dir` in `$XDG_CONFIG_HOME/vd-audio/config.json` or `~/.config/vd-audio/config.json`

### Requirement: Cloud config is not the output default
The output-directory default MUST NOT live in ADR 0022’s `voxdecoder.config.json`.

#### Scenario: Separate concerns
- **WHEN** cloud-provider registration or credentials are stored
- **THEN** they stay in `voxdecoder.config.json`
- **AND** the output-directory default stays in the `vd-audio` CLI config

### Requirement: Rerun overwrites in place
A repeat run on the same input MUST reuse the same `out/` directory and overwrite its files in place, with no folder-name disambiguation for a previous run’s content.

#### Scenario: Same folder
- **WHEN** the same input is processed again and `out/` already has files
- **THEN** the run writes into that same `out/`
- **AND** previous content in `out/` is not a reason to pick another folder name

### Requirement: Overwrite and reuse semantics
In-place overwrite MUST follow the pipeline’s existing `--overwrite` and `--reuse` semantics, the same way every other stage already behaves.

#### Scenario: Existing stage policy
- **WHEN** a repeat run writes files that already exist in `out/`
- **THEN** `--overwrite` and `--reuse` govern those writes
- **AND** the rule is the same one other stages already use

### Requirement: Stray out file disambiguation
Folder disambiguation such as `out-2` or `out-3` MUST apply only when a non-directory file literally named `out` blocks creation of the `out/` directory.

#### Scenario: Blocking file
- **WHEN** a non-directory file named `out` blocks the folder
- **THEN** the layout uses the disambiguation ADR 0023 attributes to ADR 0022 (`out-2` / `out-3`)

#### Scenario: Existing directory is normal
- **WHEN** `out/` already exists as a directory with content from a previous run
- **THEN** that content is the expected state
- **AND** the run overwrites in place instead of disambiguating

### Requirement: Resume cache
The resume cache MUST be `$VD_HOME/cache/{key}`, separate from the user-visible stage folder `{input_parent}/out`.

#### Scenario: Cache versus stage folder
- **WHEN** a run stores resume data
- **THEN** that data is at `$VD_HOME/cache/{key}` and the user-visible stage folder stays `{input_parent}/out`

### Requirement: Cloud scratch
Cloud postprocess MUST write its final artifacts into `out/`, and it may use `.voxdecoder/work/` as scratch.

#### Scenario: Scratch then finals
- **WHEN** cloud postprocess runs
- **THEN** it may use `.voxdecoder/work/` as scratch and it writes finals into `out/`
