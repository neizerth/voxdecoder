# vd-fix-disfluency

## Purpose

`vd-fix-disfluency` removes speech noise and never removes information. `cli.md` status: implemented (deterministic rules). No model, no download. It is in the default audio job. Default audio order is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. `cli.md` does not list `install`, `remove`, `list`, or `info`. `aggressive` uses the same rule set as `normal` in this scaffold.

Sources: `src/cli/fix/vd-fix-disfluency/cli.md`, `src/cli/fix/vd-fix-disfluency/README.md`, disfluency half of `docs/adr/0012-local-cleanup-disfluency-and-overlap.md`.

## Requirements

### Requirement: Pipeline position
`vd-fix-disfluency` SHALL be in the default audio job after `fix-asr` and before `fix-terms`. The default audio order is `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`.

#### Scenario: Default audio job
- **WHEN** `default_job()` is built
- **THEN** the fix order is `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, `fix-layout`

#### Scenario: Meeting transcript branch
- **WHEN** a meeting transcript branch is built
- **THEN** that branch uses `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, `fix-layout`

### Requirement: Command set
`vd-fix-disfluency` SHALL provide `run` and `config` only, with `vd-fix-disfluency -i FILE` equivalent to `run -i FILE`, and with no model and no `install`.

#### Scenario: Background jobs
- **WHEN** the operator needs a queue or multi-run state
- **THEN** that work belongs to `vd-srv`

### Requirement: Artifact types and output
`vd-fix-disfluency run` SHALL require `--input` / `-i`, accept `txt`, `json`, `jsonl`, `srt`, `vtt`, and `md` with the same output type, default to `{input_dir}/{input_stem}.fixed.{ext}`, and exit 2 if more than one of `-o`, `-d`, and `--in-place` is set.

#### Scenario: Default names
- **WHEN** input is `meeting.txt`, `meeting.json`, or `meeting.srt` with no output flag
- **THEN** the output is `meeting.fixed.txt`, `meeting.fixed.json`, or `meeting.fixed.srt`

#### Scenario: Existing output
- **WHEN** the output exists and neither `--overwrite` nor `--in-place` is set
- **THEN** the process exits 2

### Requirement: Core rule
`vd-fix-disfluency` SHALL remove speech noise only inside transcript text and never remove information, segment boundaries, timestamps, speaker labels, ids, metadata, or artifact structure.

#### Scenario: Removes
- **WHEN** mode is not `off`
- **THEN** filler syllables may be removed (`эээ`, `ммм`, `эм`, and English `um`, `uh`, `erm`), and empty hesitations such as `Ну... эээ... да...` may become `Ну, да...`

#### Scenario: Repeated filler runs
- **WHEN** mode is `light`
- **THEN** a repeated filler run collapses to one instance

#### Scenario: Repeated fillers in stronger modes
- **WHEN** mode is `normal` or `aggressive`
- **THEN** repeated filler runs are removed entirely

#### Scenario: False starts
- **WHEN** mode is `normal` or `aggressive` and the false start is clearly accidental, as in `Я... я думаю...`
- **THEN** it may collapse to `Я думаю...`

#### Scenario: False starts stay in light
- **WHEN** mode is `light` or `off`
- **THEN** false starts are untouched

#### Scenario: Aggressive scaffold
- **WHEN** mode is `aggressive` in this scaffold
- **THEN** it uses the same rule set as `normal`, with riskier transforms reserved

### Requirement: Backchannels and invites
`vd-fix-disfluency` SHALL strip trailing redundant backchannels and allowlisted echo-invitation repeats from `light` upward, and keep sole-turn backchannel acknowledgements.

#### Scenario: Trailing backchannels
- **WHEN** a span has substance plus trailing `Угу. Угу.` (or `угу` / `ага` / `мгм`)
- **THEN** `light` and stronger modes may reduce `… HS. Угу. Угу.` to `… HS.`

#### Scenario: Sole-turn ack
- **WHEN** the span is only `Угу.` or `Угу. Угу.`
- **THEN** those acknowledgements stay

#### Scenario: Echo invite
- **WHEN** an allowlisted short invite repeats, as in `Ну давай. Давай, давай.`
- **THEN** `light` and stronger modes may reduce it to `Ну давай.`

#### Scenario: Not general dedup
- **WHEN** the repeat is ordinary content such as `Это баг. Баг.`
- **THEN** echo-invite removal does not apply

### Requirement: Protected discourse
`vd-fix-disfluency` SHALL NOT clear the protected meaningful discourse markers, including `ну да`, `ну конечно`, `вот именно`, and their English equivalents, even when a filler or false-start pattern superficially matches.

#### Scenario: ADR examples kept
- **WHEN** the text is `Ну да.`, `Ну конечно.`, or `Вот именно.`
- **THEN** those markers are not removed as disfluency

### Requirement: Modes
`vd-fix-disfluency` SHALL default `--mode` / `-m` to `light` and accept `off`, `light`, `normal`, and `aggressive`, with `--no-fillers` forcing effective mode `off` for that run.

#### Scenario: Mode table
- **WHEN** mode is `off`
- **THEN** isolated fillers, repeated filler runs, empty hesitations, and false starts stay untouched

#### Scenario: Light table
- **WHEN** mode is `light`
- **THEN** isolated fillers are removed, repeated filler runs collapse to one, empty hesitations are cleaned, and false starts stay

#### Scenario: Normal and aggressive table
- **WHEN** mode is `normal` or `aggressive`
- **THEN** isolated fillers are removed, repeated filler runs are removed, empty hesitations are cleaned, and false starts are collapsed

#### Scenario: Config master switch
- **WHEN** config `remove_fillers` is `off`
- **THEN** the effective mode is `off` regardless of `mode`

### Requirement: Language
`vd-fix-disfluency` SHALL default `--language` / `-l` to `ru`, use English filler and discourse tables for `en`, and resolve `ru`, `de`, and `auto` to the Russian tables.

#### Scenario: Unknown language or mode
- **WHEN** `--language` or `--mode` is unknown
- **THEN** the process exits 2

### Requirement: Dry-run plan
`vd-fix-disfluency run --dry-run` SHALL print the resolved plan and exit 0 without rewriting, using `--json` for the machine-readable plan.

#### Scenario: Text fields
- **WHEN** dry-run text is printed
- **THEN** it reports input, artifact type, output, language, mode, remove fillers, in-place, and overwrite

#### Scenario: JSON fields
- **WHEN** `--dry-run --json` is used
- **THEN** stdout includes `input`, `artifact_type`, `output`, `language`, `mode`, `remove_fillers`, `in_place`, and `overwrite`

### Requirement: Progress channel
`vd-fix-disfluency run` SHALL emit stderr progress as `text` by default or NDJSON when `--progress=json`, omit it with `-q` / `--quiet`, and keep stdout free except dry-run and config text.

#### Scenario: Run events
- **WHEN** `run --progress=json` emits events
- **THEN** events include `start`, phases `loading`, `processing` (with `span` / `span_total`), and `writing`, then `done` or `error` code `load_failed`

### Requirement: Run exit codes
`vd-fix-disfluency run` SHALL use exit 0 for success, 1 for a processing error, 2 for invalid arguments or usage, 3 when the input is missing, unreadable, or an unsupported type, and 4 only as a reserved backend-init failure which the current rules backend cannot raise.

#### Scenario: Exit 2 causes
- **WHEN** the operator passes an unknown option, combines `-o` with `-d` or `--in-place`, leaves an existing output without `--overwrite`, or passes an unknown language or mode
- **THEN** the process exits 2

### Requirement: Config keys
`vd-fix-disfluency config` SHALL support `list`, `get`, `set`, and `path`, store booleans as `on`/`off`, and keep `language` (`ru`), `mode` (`light`), `remove_fillers` (`on`), `in_place` (`off`), and `progress` (`text`).

#### Scenario: Priority
- **WHEN** CLI, config, and default disagree
- **THEN** CLI wins, then config, then default

#### Scenario: ADR config shape
- **WHEN** ADR 0012 §1 shows the config sketch
- **THEN** it is `remove_fillers: true` and `mode: light`

### Requirement: Public contract versus token lists
`vd-fix-disfluency` SHALL treat language, mode, and the disfluency-removal guarantee as the CLI contract, and treat exact filler and protected-phrase tables as an implementation detail that may grow.

#### Scenario: Lists are not frozen
- **WHEN** a filler or protected phrase is absent from the examples in the docs
- **THEN** the contract does not require that exact token, only the mode and guarantee rules

### Requirement: Product boundaries
`vd-fix-disfluency` SHALL leave misrecognized words to `vd-fix-asr`, punctuation and casing as a job to `vd-fix-casing`, paragraph layout to `vd-fix-layout`, canonical names to `vd-fix-terms`, cross-speaker duplicate speech to `vd-fix-overlap`, and re-transcription to `vd-gigaam` or `vd-whisper`.

#### Scenario: No LLM
- **WHEN** disfluency cleanup runs
- **THEN** it stays deterministic and does not require an LLM

### Requirement: Text span only
`vd-fix-disfluency` SHALL rewrite only transcript text spans, the same guarantee model as `vd-fix-asr` and `vd-fix-casing`.

#### Scenario: Outside the span
- **WHEN** a field is a boundary, timestamp, speaker, id, or metadata
- **THEN** disfluency rules do not change it
