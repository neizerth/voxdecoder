# Named Contexts

## Purpose

Cross-tool contract for named Context bundles: storage, `vdctl context` commands, `--no-context`, `--materials`, `vd-audio` / `vd-meeting` `--context`, `AudioRequest` / `MeetingPlanRequest.context`, MCP schemas, and per-Context dictionaries versus the global `.voxdecoder/dictionaries/` set. This file encodes only `docs/adr/0021-named-contexts.md`.

Status line, quoted: "Implemented. `vd-context` crate (storage/manifest/ingestion), `vdctl context add|remove|list|show` (with delete confirmation), `--no-context`, `--materials` (vd-fix-asr's own renamed flag, `--context` kept as a deprecated alias), `vd-audio` and `vd-meeting` `--context <name>` / interactive wizard steps (both only appear when Contexts actually exist and none was passed explicitly), `AudioRequest`/`MeetingPlanRequest.context: Vec<String>` wired through `plan.audio`/`plan.meeting` and the `process_audio`/`process_meeting` MCP tool schemas, and per-Context `dictionaries/` (Hunspell `.aff`/`.dic`) as a real Stage 4 dedupe consumer (a Context's own dictionary wins over the global `.voxdecoder/dictionaries/` one) are all shipped and tested, including end-to-end binary verification (not just unit tests) for the MCP path (`vdctl api plan.audio`) and the per-Context dictionary path."

That status line is the contract: implemented, including `--context`, `--no-context`, `--materials`, wizard steps, and per-context dictionaries.

`vd-srv` context management is not built in this pass. `.pptx` remains a known current gap.

Sources:

- `docs/adr/0021-named-contexts.md`

## Requirements

### Requirement: Status line says shipped
The ADR Status line MUST be read as labeling the `vd-context` crate, `vdctl context add|remove|list|show` with delete confirmation, `--no-context`, `--materials` with deprecated `--context`, `vd-audio` and `vd-meeting` `--context` and wizard steps, `AudioRequest` and `MeetingPlanRequest.context`, `plan.audio`, `plan.meeting`, `process_audio`, `process_meeting`, and per-Context Stage 4 dictionaries as shipped and tested.

#### Scenario: Header status
- **WHEN** the ADR Status line is applied
- **THEN** that line begins "Implemented."
- **AND** it says those surfaces are shipped and tested, including end-to-end verification of `vdctl api plan.audio` and the per-Context dictionary path

### Requirement: Context is a named directory tag
A Context MUST be a named, case-insensitive tag pointing at a directory of ingested materials.

#### Scenario: Named bundle
- **WHEN** a Context is created
- **THEN** it is addressed by name and stored as a directory of ingested materials

### Requirement: Context directory layout
A Context MUST live at `.voxdecoder/contexts/<slug>/` with `manifest.yml`, `terms.yml` when term files were added, `dictionaries/`, `materials/`, and `raw/`.

#### Scenario: manifest.yml
- **WHEN** a Context directory is written
- **THEN** `manifest.yml` holds name, description, tags, and created and updated timestamps

#### Scenario: terms.yml
- **WHEN** one or more `vd-fix-terms` term files were added
- **THEN** the merged glossary is stored in `terms.yml`

#### Scenario: dictionaries directory
- **WHEN** Hunspell pairs are ingested
- **THEN** they are stored under `dictionaries/` as `.aff` and `.dic` files

#### Scenario: materials directory
- **WHEN** convertible files are ingested
- **THEN** `vd-assets` `ConvertResult` output is stored under `materials/` as `markdown_dir` and `text_sources` for fuzzy Stage-6 vocabulary

#### Scenario: raw directory
- **WHEN** any file is ingested
- **THEN** the original file is preserved untouched under `raw/` for re-conversion and audit

### Requirement: Slug identity
The directory slug MUST be the Context name lowercased, with non-alphanumeric runs collapsed to `-`, so case-insensitive names identify one Context.

#### Scenario: Same slug
- **WHEN** the names `IT Backend` and `it-backend` are used
- **THEN** both name the same Context
- **AND** case-insensitivity is a hard requirement

### Requirement: Manifest is freeform at first
`manifest.yml` MUST be where extra info attached to a Context lives, and it is freeform at first.

#### Scenario: Documented manifest fields
- **WHEN** a manifest is written in the documented shape
- **THEN** it can carry `name`, `description`, `tags`, and `created`
- **AND** the documented example is `name: coaching`, `description: Psychology/coaching session vocabulary`, `tags: [ru, coaching]`, and `created: 2026-08-07T00:00:00Z`

### Requirement: Same gitignored root
Context storage MUST use the existing gitignored `.voxdecoder/` root, because Context directories are external or generated content.

#### Scenario: No new root
- **WHEN** a Context is stored
- **THEN** it is under the same `.voxdecoder/` root that already holds `dictionaries/` and `asr-dictionary.yml`

#### Scenario: Fresh clone
- **WHEN** a fresh clone or CI environment is used
- **THEN** it has no Contexts, because they are gitignored

### Requirement: Add command
`vdctl context add <name> <file>...` MUST ingest the given files into a new or existing Context.

#### Scenario: New or existing
- **WHEN** `vdctl context add` is run with a name and one or more files
- **THEN** those files are ingested into that Context whether it is new or already present

### Requirement: Remove command
`vdctl context remove <name>` MUST delete that Context only after confirmation, unless `--yes` is set.

#### Scenario: Confirmation
- **WHEN** `vdctl context remove <name>` is run without `--yes`
- **THEN** deletion waits for confirmation

#### Scenario: Yes skips confirmation
- **WHEN** `vdctl context remove <name> --yes` is run
- **THEN** the Context is deleted without the confirmation prompt

#### Scenario: Status confirmation
- **WHEN** the Status line is applied to remove
- **THEN** it says `vdctl context` remove ships with delete confirmation

### Requirement: List command
`vdctl context list` MUST print name, tags, file count, size, and updated, using an empty non-error table when no Contexts exist.

#### Scenario: Columns
- **WHEN** `vdctl context list` runs and Contexts exist
- **THEN** the table shows name, tags, file count, size, and updated

#### Scenario: Zero contexts
- **WHEN** `vdctl context list` runs and no Contexts exist
- **THEN** it renders an empty table or list and does not error

### Requirement: Show command
`vdctl context show <name>` MUST show the manifest and a file listing.

#### Scenario: Detail
- **WHEN** `vdctl context show <name>` is run for an existing Context
- **THEN** the output includes the manifest and the file listing

### Requirement: Term file ingestion
`.yaml` and `.yml` files that match the `vd-fix-terms` `TermEntry` schema MUST be merged into `terms.yml` with the same last-wins semantics as repeated `--terms`.

#### Scenario: Merge
- **WHEN** a matching term file is added to a Context that already has `terms.yml`
- **THEN** it is merged into `terms.yml` and later keys win

### Requirement: Hunspell pair ingestion
`.aff` and `.dic` pairs MUST be copied as-is into `dictionaries/<lang>.aff` and `dictionaries/<lang>.dic` with no conversion.

#### Scenario: Copy as-is
- **WHEN** an `.aff` and `.dic` pair is added
- **THEN** the pair is copied into `dictionaries/` in the existing Hunspell target format

### Requirement: Other file ingestion
Any other ingested file MUST go through `vd-assets` convert, or fail with an actionable message when the format is unsupported.

#### Scenario: Convert
- **WHEN** a docx, pdf, xlsx, plain-text, markdown, or other non-term non-dictionary file is added
- **THEN** it is routed through the same `vd-assets` convert pipeline used for office-file ingestion
- **AND** the output lands in `materials/`

#### Scenario: pptx gap
- **WHEN** a `.pptx` file is added
- **THEN** ingestion errors with an actionable message
- **AND** the ADR calls `.pptx` a known current gap because `vd-assets` has no extractor for it yet

### Requirement: Do not add pptx extraction
This ADR MUST leave `.pptx` extraction out of `vd-assets` scope.

#### Scenario: Out of scope
- **WHEN** this ADR's non-goals are applied
- **THEN** adding a `.pptx` extractor to `vd-assets` is out of scope

### Requirement: Raw copy on every path
The original file MUST be preserved in `raw/` for every ingestion path.

#### Scenario: After convert or copy
- **WHEN** a file is ingested as terms, as a dictionary, or through convert
- **THEN** the original is still stored in `raw/`

### Requirement: vd-audio context flag
`vd-audio --context <name>` MUST be a repeatable union in the order given, with later entries winning on key collision.

#### Scenario: Repeatable union
- **WHEN** `vd-audio` is run with more than one `--context`
- **THEN** the Contexts are combined in the order given
- **AND** later values win on key collision, matching the existing last-wins merge rule

#### Scenario: Resolves to existing flags
- **WHEN** a named Context is applied
- **THEN** it resolves to the same `--terms`, `--materials`, and `--dictionary` paths a manual invocation would pass

#### Scenario: Status says flag shipped
- **WHEN** the Status line is applied
- **THEN** it says `vd-audio` and `vd-meeting` `--context <name>` are shipped

### Requirement: Docs stay ad hoc
`vd-audio --docs` MUST remain the ad hoc, unnamed, one-off materials input, and it is not persisted as a Context.

#### Scenario: One-off docs
- **WHEN** `--docs` is passed
- **THEN** it supplies Context materials from a docs folder or file for that invocation only
- **AND** it is not stored as a reusable named Context

### Requirement: Context and docs combine
`--context` and `--docs` on the same invocation MUST both add to the same combined materials set, with no precedence between a path and a name.

#### Scenario: Both flags
- **WHEN** `--context` and `--docs` are both passed
- **THEN** both contribute to the same combined materials set
- **AND** there is no precedence conflict, because a path and a name do not share an identity

### Requirement: Wizard step text
The `vd-audio` interactive wizard MUST gain a step whose prompt is "Use a context? [Skip / Use default / Choose...]".

#### Scenario: Prompt
- **WHEN** the wizard reaches the Context step
- **THEN** the prompt is "Use a context? [Skip / Use default / Choose...]"

### Requirement: Wizard and flag appearance
The Status line says `vd-audio` and `vd-meeting` `--context <name>` and their interactive wizard steps MUST appear only when Contexts exist and none was passed explicitly.

#### Scenario: Hidden when empty or already set
- **WHEN** the Status line is applied
- **THEN** those flags and wizard steps appear only when Contexts actually exist and none was passed explicitly

#### Scenario: Meeting wizard
- **WHEN** `vd-meeting`'s wizard is used
- **THEN** it gets the same Context step as `vd-audio`

### Requirement: Default is autodiscovery
"Use default" MUST mean today's autodiscovery pipeline, with no named default Context, no `default: true` field, no pointer file, and no `set-default` command.

#### Scenario: Use default
- **WHEN** the operator chooses "Use default"
- **THEN** nothing extra is passed and autodiscovery behaves as it does today

#### Scenario: What autodiscovery loads
- **WHEN** autodiscovery runs
- **THEN** it loads the bundled `ru_RU` and `en_US` Hunspell dictionaries plus whatever `.dict.yaml` and `terms.yml` it finds walking up from the working directory and from the input audio file's folder

#### Scenario: When autodiscovery runs
- **WHEN** neither `--terms` nor `--context` is passed
- **THEN** autodiscovery runs unconditionally

### Requirement: Skip disables autodiscovery
Skip MUST be an explicit disable of autodiscovery, via `--no-context` or `--context none`, short-circuiting `autodiscover_project_dirs` and `sibling_dict_files` in `vd-fix-terms` and `vd-fix-asr` `resolve_run`.

#### Scenario: Decided flag
- **WHEN** `--no-context` or `--context none` is set
- **THEN** those autodiscovery calls are short-circuited for that run

#### Scenario: Status says shipped
- **WHEN** the Status line is applied
- **THEN** it lists `--no-context` among the surfaces that are shipped and tested

### Requirement: Choose stacks on autodiscovery
"Choose..." MUST list `vdctl context list` output and stack the selected Contexts on top of autodiscovery.

#### Scenario: Multi-select
- **WHEN** the operator chooses one or more Contexts
- **THEN** the selection is added on top of autodiscovery
- **AND** it does not replace autodiscovery

### Requirement: Empty choose fallback
When there is nothing to choose, the wizard "Choose..." branch MUST fall back to offering "Skip" only.

#### Scenario: Nothing to choose
- **WHEN** the Choose branch is reached and no Context exists
- **THEN** the only offer is "Skip"

### Requirement: Materials rename
`vd-fix-asr --context` MUST be renamed to `--materials`, keeping the old flag as a hidden deprecated alias for one release cycle that prints a one-line stderr warning and is then removed.

#### Scenario: New flag
- **WHEN** fuzzy Stage-6 vocabulary paths are passed after the rename
- **THEN** the flag is `--materials`

#### Scenario: Deprecated alias
- **WHEN** the old `--context` flag is passed during that one release cycle
- **THEN** it is accepted as a hidden alias
- **AND** it emits a one-line warning on stderr

#### Scenario: Status alias wording
- **WHEN** the Status line is applied
- **THEN** it says `--materials` is shipped and `--context` is kept as a deprecated alias

### Requirement: Other context words stay
The bare noun Context MUST mean only this named bundle, leaving the `context/` folder convention and `SpanContext` unchanged.

#### Scenario: Folder convention
- **WHEN** prose or `vd-meeting` refers to the literal sibling `context/` folder
- **THEN** that mechanism is unchanged
- **AND** it is called "the `context/` folder", not a named Context

#### Scenario: SpanContext
- **WHEN** cleanup uses `SpanContext`
- **THEN** that internal name is unchanged and is not a user-facing Context

### Requirement: Request context field
`AudioRequest.context` and `MeetingPlanRequest.context` MUST be `Vec<String>`, wired through `plan.audio` and `plan.meeting`, and present on the `process_audio` and `process_meeting` MCP tool schemas.

#### Scenario: Planning methods
- **WHEN** `plan.audio` or `plan.meeting` carries named Contexts
- **THEN** the request field is `context` as a list of strings

#### Scenario: MCP schemas
- **WHEN** `process_audio` or `process_meeting` is exposed
- **THEN** its MCP schema includes that `context` list

#### Scenario: Status verification path
- **WHEN** the Status line is applied
- **THEN** it says the MCP path was verified end to end with `vdctl api plan.audio`, not only with unit tests

### Requirement: Per-context dictionary wins
A Context's own Hunspell dictionary MUST win over the global `.voxdecoder/dictionaries/` dictionary for Stage 4 dedupe.

#### Scenario: Stage 4
- **WHEN** Stage 4 dedupe loads dictionaries and the selected Context has its own `.aff` and `.dic`
- **THEN** the Context dictionary wins over the global `.voxdecoder/dictionaries/` one

#### Scenario: Status says tested
- **WHEN** the Status line is applied
- **THEN** it says the per-Context dictionary path is shipped and covered by end-to-end binary verification

### Requirement: Missing context degrades
Every Context consumer MUST degrade gracefully, without error, when Contexts or dictionaries are missing.

#### Scenario: Empty consumers
- **WHEN** Stage 4 dedupe, `--terms` glossary lookup, or the wizard Choose list finds nothing
- **THEN** it degrades gracefully and does not error

### Requirement: Library owns context logic
Context storage, manifest handling, slug rules, and `add`, `remove`, `list`, and `show` MUST live in the `vd-context` library, with `vdctl context` as a thin CLI that holds no business logic.

#### Scenario: Thin vdctl
- **WHEN** `vdctl context add`, `remove`, `list`, or `show` runs
- **THEN** it shells the `vd-context` functions and does not reimplement ingestion

#### Scenario: Direct library link
- **WHEN** `vdctl` performs Context operations
- **THEN** it links `vd-context` as a library and does not shell out or make an RPC call

### Requirement: Runtime context RPC not built
This pass MUST leave `vd-srv` without Context-management RPC, so any later wrapper calls the same `vd-context` library.

#### Scenario: Not built this pass
- **WHEN** this ADR's delivery decision is applied
- **THEN** `vd-srv` Context management is "not built in this pass"

#### Scenario: Later wrapper
- **WHEN** MCP or HTTP Context management is added later
- **THEN** it is a thin RPC wrapper over `vd-context` with no second storage or ingestion implementation

### Requirement: Stale discovery comment stays out
Fixing the `vd-fix-terms` doc comment that claims unimplemented nearest-`.voxdecoder` discovery MUST stay out of this contract.

#### Scenario: Comment not implemented
- **WHEN** this ADR's non-goals are applied
- **THEN** that stale doc comment remains a separate cleanup
- **AND** the ADR says the claimed automatic discovery was never implemented
