# vd-fix-layout

## Purpose

`vd-fix-layout` changes whitespace and paragraph or block boundaries only and never changes lexical content. v1 is paragraph layout. It is an implemented workspace member. Default audio order is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. `cli.md` lists `install`, `remove`, `list`, and `info`.

Sources: `src/cli/fix/vd-fix-layout/cli.md`, `src/cli/fix/vd-fix-layout/README.md`, shared chain in `src/cli/fix/README.md`.

## Requirements

### Requirement: Pipeline position
`vd-fix-layout` SHALL be the last fix step in the default audio job, after `fix-terms`. The default audio order is `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`. It remains usable on long-form artifacts after postprocess.

#### Scenario: Default audio order
- **WHEN** the default audio job is built
- **THEN** `fix-layout` follows `fix-terms`, and `fix-disfluency` is already in that job

#### Scenario: After recipes
- **WHEN** the input is `summary.md` or another prose artifact
- **THEN** layout may insert readable paragraphs without a prior transcript step

### Requirement: Command set
`vd-fix-layout` SHALL provide `run`, `install`, `remove`, `list`, `info`, and `config`, with `vd-fix-layout -i FILE` equivalent to `run -i FILE`.

#### Scenario: Run without a pack
- **WHEN** no language pack is installed
- **THEN** `run` still works on the embedded `ru` / `en` baselines, and a missing pack is not exit 4

#### Scenario: Background jobs
- **WHEN** the operator needs a queue
- **THEN** that work belongs to `vd-srv`

### Requirement: Artifact types and output
`vd-fix-layout run` SHALL require `--input` / `-i`, accept `txt`, `json`, `jsonl`, `srt`, `vtt`, `md`, and `vd-*` native artifacts with the same output type, default to `{input_dir}/{input_stem}.fixed.{ext}`, and exit 2 if more than one of `-o`, `-d`, and `--in-place` is set.

#### Scenario: Existing output
- **WHEN** the output exists and neither `--overwrite` nor `--in-place` is set
- **THEN** the process exits 2

#### Scenario: No segments flag
- **WHEN** the operator looks for `--segments`
- **THEN** that flag does not exist

### Requirement: Lexical guarantee
`vd-fix-layout` SHALL change only whitespace and paragraph or block boundaries, leaving words, numbers, names, terms, speaker labels, ids, and metadata unchanged.

#### Scenario: v1 paragraphs
- **WHEN** v1 layout runs
- **THEN** it inserts paragraph breaks between sentence groups (`\n\n` in plain text, or equivalent block boundaries) and may tidy accidental multi-blank runs

#### Scenario: Refused jobs
- **WHEN** the change would repair ASR, normalize terminology, translate, rewrite or summarize, or invent headings or list markup
- **THEN** layout does not do that job

#### Scenario: Future transforms
- **WHEN** a later layout transform is added
- **THEN** it keeps the same lexical guarantee; long-turn splits, list-safe whitespace, and quote-block preservation are not v1 behavior

### Requirement: Timed structure
`vd-fix-layout` SHALL place paragraph boundaries only between timed or speaker units, leaving stored timestamp values, speaker labels, ids, and metadata unchanged.

#### Scenario: JSON or meeting artifact
- **WHEN** the artifact has timed or speaker units
- **THEN** breaks land between those units, not inside them

### Requirement: Language, density, and local-only packs
`vd-fix-layout` SHALL default `--language` / `-l` to `auto` with shipping values `ru`, `en`, and `auto`, default `--density` to `normal` (`compact`, `normal`, `relaxed`), ship optional `ru` and `en` packs, and stay on local tooling with no cloud LLM.

#### Scenario: Unsupported language or density
- **WHEN** `--language` or `--density` is not one of the documented values
- **THEN** the process exits 2

#### Scenario: Auto resolution
- **WHEN** language is `auto`
- **THEN** resolution uses the artifact language, then the bound TimeMap language, then autodetection to `ru` or `en`, then config fallback `ru`, and never a third shipping language

#### Scenario: Dry-run reports both
- **WHEN** `--dry-run` runs with `--language auto`
- **THEN** the plan shows requested `auto` and resolved `ru` or `en`

#### Scenario: Auto is not a pack
- **WHEN** the operator installs packs
- **THEN** `ru` and `en` are the shipping packs and `auto` is not a pack id

### Requirement: TimeMap hints
`vd-fix-layout` SHALL treat TimeMap as optional structural hints (pauses, timing, speaker transitions), remain fully functional when none is bound, and ignore a TimeMap when `--no-timemap` is set.

#### Scenario: Missing TimeMap
- **WHEN** no TimeMap is available
- **THEN** that absence is not an error and layout proceeds without structural hints

#### Scenario: Abstract binding
- **WHEN** a TimeMap comes from preprocess, ASR, diarize, a job, runtime, or an artifact reference
- **THEN** the product contract binds it abstractly and does not require a particular on-disk path

#### Scenario: Standalone path
- **WHEN** the operator passes `--timemap PATH` on the standalone CLI
- **THEN** that local path may bind a TimeMap and dry-run may report `"source": "cli"`

### Requirement: Dry-run plan
`vd-fix-layout run --dry-run` SHALL print the resolved plan and exit without rewriting, using `--json` for the machine-readable plan.

#### Scenario: Text fields
- **WHEN** dry-run text is printed
- **THEN** it reports input, artifact type, output, language, language resolved, model, pack installed, density, TimeMap source, in-place, and overwrite

#### Scenario: JSON fields
- **WHEN** `--dry-run --json` is used and a TimeMap is bound from the artifact
- **THEN** stdout includes `input`, `artifact_type`, `output`, `language`, `language_resolved`, `model`, `installed`, `density`, `timemap.source`, `in_place`, and `overwrite`

#### Scenario: Absent TimeMap encoding
- **WHEN** no TimeMap is bound
- **THEN** the JSON prefers `"timemap": null` over `"timemap": { "source": "none" }`

#### Scenario: No filesystem path required
- **WHEN** dry-run describes an abstract TimeMap
- **THEN** it does not have to print a filesystem path

### Requirement: Run exit codes
`vd-fix-layout run` SHALL use exit 0 for success, 1 for a processing error, 2 for invalid arguments or usage including an unsupported language or density, 3 when the input is missing, unreadable, or an unsupported type, and 4 when the inference backend fails to initialize.

#### Scenario: Corrupt pack
- **WHEN** an installed pack is corrupt
- **THEN** the process may exit 4

### Requirement: Pack commands
`vd-fix-layout` SHALL offer optional `install`, `remove`, `list`, and `info` for shipping packs `ru` and `en`, including `install --all` and `--download-root`, with the same UX shape as `vd-gigaam` and `vd-fix-casing`.

#### Scenario: Models directory
- **WHEN** no override is set
- **THEN** the default is the platform cache under `vd-fix-layout/models`, overridable by `VD_FIX_LAYOUT_MODELS_DIR`, `--download-root`, or `config set download_root`

### Requirement: Config keys
`vd-fix-layout config` SHALL support `list`, `get`, `set`, and `path` for `language` (`auto`), `download_root` (platform cache), `paragraph_density` (`normal`), `use_timemap` (`true`), and `progress` (`text`), with CLI overriding the config file overriding defaults.

#### Scenario: Density flag versus key
- **WHEN** the operator sets density
- **THEN** the CLI flag is `--density` and the config key is `paragraph_density`, each `compact`, `normal`, or `relaxed`

#### Scenario: Hidden thresholds
- **WHEN** an operator looks for public `min_sentences` or `max_sentences`
- **THEN** those knobs stay inside the pack or backend and are not config keys

#### Scenario: use_timemap example
- **WHEN** config sets TimeMap use
- **THEN** the documented assignment is `config set use_timemap true`

### Requirement: Progress phases
`vd-fix-layout` SHALL emit stderr progress through the shared progress sequence `start`, then phases, then `done` or `error`, using phases `loading`, `analyzing`, `layout`, and `writing`.

#### Scenario: Phase meaning
- **WHEN** `analyzing` or `layout` is reported
- **THEN** `analyzing` chooses break candidates from cues, TimeMap, and density, and `layout` applies whitespace and boundaries

### Requirement: Signals
`vd-fix-layout` SHALL choose breaks from sentence boundaries, separate `ru` and `en` discourse cues, optional TimeMap hints, and `paragraph_density`, and preserve deliberate paragraph breaks unless there is cause to tidy them.

#### Scenario: Casing already applied
- **WHEN** sentence boundaries are needed and `vd-fix-casing` output is available
- **THEN** that text is the preferred baseline

### Requirement: Product boundaries
`vd-fix-layout` SHALL leave sentence punctuation, casing, and quotes to `vd-fix-casing`, misheard words to `vd-fix-asr`, canonical names to `vd-fix-terms`, TimeMap authoring to preprocess, ASR, or diarize, the job queue to `vd-srv`, and recipe projection to `vd-postprocess`.

#### Scenario: No cloud rewrite
- **WHEN** a cloud "make nice chapters" API would be used
- **THEN** that API is outside this stack

### Requirement: Job step shape
A `fix-layout` job step SHALL accept artifact-ref inputs and options `language` and `density`, and the executor may attach a TimeMap from the same job when `use_timemap` is on.

#### Scenario: Example step
- **WHEN** a job step is written as documented
- **THEN** it uses `use: fix-layout`, input `transcript: transcript`, and options such as `language: auto` and `density: normal`
