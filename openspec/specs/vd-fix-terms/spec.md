# vd-fix-terms

## Purpose

`vd-fix-terms` locks product, library, API, protocol, format, company, project, abbreviation, and listed English identifiers to one canonical form and never guesses. `cli.md` status: "implemented." Tool README status: "implemented (shipping lexicon + `--terms`; packs not required)." Shared `src/cli/fix/README.md` status: "implemented (shipping lexicon + `--terms`; optional packs later)."

Sources: `src/cli/fix/vd-fix-terms/cli.md`, `src/cli/fix/vd-fix-terms/README.md`, shared chain in `src/cli/fix/README.md`.

`install` / `remove` / `list` / `info` are not shipped. This CLI's `cli.md` does not list them. Default audio order is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. `cli.md` contrasts `--terms` with `vd-fix-asr --context`, while `vd-fix-asr` `cli.md` names the recognition-hint flag `--materials`.

## Requirements

### Requirement: Pipeline position
`vd-fix-terms` SHALL run after `fix-disfluency` and before `fix-layout` in the default audio job. The default audio order is `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`.

#### Scenario: Default audio order
- **WHEN** the default audio job is built
- **THEN** `fix-terms` sits between `fix-disfluency` and `fix-layout`

#### Scenario: Handoff example
- **WHEN** ASR has produced `мы используем гитхаб экшенс` from `гитхап экшенс`
- **THEN** terms may lock that to `мы используем GitHub Actions` only from a loaded source

### Requirement: Command set
`vd-fix-terms` SHALL provide `run` and `config` on the public surface, with `vd-fix-terms -i FILE` equivalent to `run -i FILE`. It MUST NOT ship `install`, `remove`, `list`, or `info`.

#### Scenario: No install commands
- **WHEN** the operator looks for `install`, `remove`, `list`, or `info`
- **THEN** those commands are not on this CLI

#### Scenario: Background jobs
- **WHEN** the operator needs a queue or multi-run state
- **THEN** that work belongs to `vd-srv`

### Requirement: Artifact types and output
`vd-fix-terms run` SHALL require `--input` / `-i`, accept `txt`, `json`, `jsonl`, `srt`, `vtt`, `md`, and `vd-*` native artifacts with the same output type, default to `{input_dir}/{input_stem}.fixed.{ext}`, and exit 2 if more than one of `-o`, `-d`, and `--in-place` is set.

#### Scenario: Default names
- **WHEN** input is `meeting.txt`, `meeting.json`, or `meeting.srt` with no output flag
- **THEN** the output is `meeting.fixed.txt`, `meeting.fixed.json`, or `meeting.fixed.srt`

#### Scenario: Existing output
- **WHEN** the output exists and neither `--overwrite` nor `--in-place` is set
- **THEN** the process exits 2

### Requirement: Canonical replacements only
`vd-fix-terms` SHALL replace a variant with a canonical form only when the shipping lexicon, a `--terms` dictionary, or an explicit rule backs that replacement, and otherwise preserve the original text.

#### Scenario: Term classes
- **WHEN** a loaded source maps a product, library, framework, API, protocol, file format, company, project name, abbreviation, or listed English identifier
- **THEN** only that mapped wording inside transcript text may change

#### Scenario: Illustrated pairs
- **WHEN** a loaded source contains the documented pairs
- **THEN** examples include `кубернетис` and `кубернетес` to `Kubernetes`, `си плюс плюс` to `C++`, `чат джипити` to `ChatGPT`, `рест апи` to `REST API`, `сейф тензорс` to `SafeTensors`, `гитхаб экшенс` to `GitHub Actions`, `джи сон` to `JSON`, and `ямл` to `YAML`

#### Scenario: No invention
- **WHEN** no loaded source contains a canonical form for the words
- **THEN** the original text is preserved

#### Scenario: Refused jobs
- **WHEN** the change would restyle presentation, repair an open-ended ASR mishearing that is not already a dictionary variant, translate, rewrite for style, or re-run ASR
- **THEN** `vd-fix-terms` does not do that job

### Requirement: Structural guarantees
`vd-fix-terms` SHALL leave segment boundaries, timestamps, speaker labels, ids, metadata, and artifact type unchanged, and change words only inside transcript text spans.

#### Scenario: End-of-pipeline sample
- **WHEN** the input is `Мы обсуждали кубернетес и сейф тензорс.` and those variants are loaded
- **THEN** the result may be `Мы обсуждали Kubernetes и SafeTensors.` without a structure change

### Requirement: Language
`vd-fix-terms` SHALL default `--language` / `-l` to `ru` for Russian with English insertions, and treat `en`, `de`, and `auto` as reserved.

#### Scenario: Unknown language
- **WHEN** `--language` is not a known mode
- **THEN** the process exits 2

### Requirement: Term sources
`vd-fix-terms` SHALL enable the shipping lexicon unless `--no-shipping-lexicon` is set, default `--terms` to the nearest `.voxdecoder/` walked up from the input when present, and let repeatable `--terms` paths replace that default with left-to-right last-wins precedence over user config (future) and the shipping lexicon.

#### Scenario: Project directory override
- **WHEN** `$VD_PROJECT_DIR` or `VD_PROJECT_DIR=` in `.voxdecoder/env` or `.env` is set
- **THEN** that project directory overrides the walked default, and explicit `--terms` still replaces the default

#### Scenario: Assets unit
- **WHEN** `--terms` points at a `vd-assets` directory
- **THEN** the unit is `terms.yml` plus `md/`, and raw Office or PDF paths are not accepted as term sources

#### Scenario: Two files
- **WHEN** the operator passes `--terms a.yaml --terms b.yaml`
- **THEN** `b` overrides `a` on shared variants and both override the shipping lexicon

#### Scenario: Corporate only
- **WHEN** `--no-shipping-lexicon` is set
- **THEN** only `--terms` and config sources apply

#### Scenario: Glossary shape is not the contract
- **WHEN** a glossary is loaded
- **THEN** product shape is variant to canonical in `yaml` or `json`, with `terms.yml` the shared name inside a `vd-assets` bundle, while the exact on-disk schema stays outside the public CLI contract

### Requirement: Dry-run plan
`vd-fix-terms run --dry-run` SHALL print the resolved plan and exit 0 without rewriting, using `--json` for the machine-readable plan.

#### Scenario: Text fields
- **WHEN** dry-run text is printed
- **THEN** it reports input, artifact type, output, language, terms, shipping lexicon, in-place, and overwrite

#### Scenario: JSON fields
- **WHEN** `--dry-run --json` is used
- **THEN** stdout includes `input`, `artifact_type`, `output`, `language`, `terms`, `shipping_lexicon`, `in_place`, and `overwrite`

### Requirement: Progress channel
`vd-fix-terms run` SHALL emit stderr progress as `text` by default or NDJSON when `--progress=json`, omit it with `-q` / `--quiet`, and keep stdout free except dry-run and config text.

#### Scenario: Event sequence
- **WHEN** `run --progress=json` emits events
- **THEN** the sequence is `start`, zero or more `phase` events, then `done` or `error`

#### Scenario: Run phases
- **WHEN** processing events are emitted
- **THEN** phases include `loading`, `processing` (with `span` / `span_total`), and `writing`, and `error` may use code `backend_init_failed`

### Requirement: Run exit codes
`vd-fix-terms run` SHALL use exit 0 for success, 1 for a processing error, 2 for invalid arguments or usage, 3 when the input or a `--terms` path is missing, unreadable, or the artifact type is unsupported, and 4 when the backend or lexicon fails to initialize.

#### Scenario: Exit 2 causes
- **WHEN** the operator passes an unknown option, an unknown `--language`, combines `-o` with `-d` or `--in-place`, or the output exists without `--overwrite`
- **THEN** the process exits 2

### Requirement: Config keys
`vd-fix-terms config` SHALL support `list`, `get`, `set`, and `path`, store booleans as `on`/`off`, and keep `language` (`ru`), `in_place` (`off`), and `progress` (`text`), with a default terms-path list left as a later option.

#### Scenario: Priority
- **WHEN** CLI, config, and default disagree
- **THEN** CLI wins, then config, then default

### Requirement: Product boundaries
`vd-fix-terms` SHALL leave punctuation, casing, and whitespace to `vd-fix-casing`, misheard-word repair to `vd-fix-asr`, job state to `vd-srv`, and re-transcription to `vd-gigaam` or `vd-whisper`.

#### Scenario: Public contract
- **WHEN** an operator looks for matcher, dictionary-format, or engine-brand flags
- **THEN** those stay outside the public CLI contract, which exposes language, term sources, progress, and the terminology job
