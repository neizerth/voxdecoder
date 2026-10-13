# vd-assets

## Purpose

`vd-assets` prepares reusable project assets for `vd-fix-*`: converted and copied text under `md/`, plus `terms.yml`. It does not rewrite transcripts.

Status: implemented. Conversion is mandatory when no Markdown or text exists among the inputs. The layout is `{output}/md` and `{output}/terms.yml`. Default output is `.voxdecoder` or `$VD_PROJECT_DIR`.

Sources: `src/cli/process/vd-assets/cli.md`, `src/cli/process/vd-assets/README.md`.

## Requirements

### Requirement: Prepare project assets only

`vd-assets` MUST build reusable `vd-fix-*` assets (`md/` text and `terms.yml`) and not rewrite transcripts or replace the fix CLIs.
#### Scenario: Assets sit before cleanup

- **WHEN** a project needs context for `vd-fix-*`
- **THEN** `vd-assets` prepares an assets directory and the fix CLIs consume that directory

#### Scenario: Two artifacts

- **WHEN** a run finishes writing assets
- **THEN** Markdown sources are one artifact and `terms.yml` is another

### Requirement: Commands and shorthand

The CLI MUST provide `run` and `config`, treating `vd-assets -i DIR` as `vd-assets run -i DIR` with a default write to `.voxdecoder/`.
#### Scenario: Run command

- **WHEN** the user invokes `vd-assets run`
- **THEN** the CLI prepares project assets (`md/` + `terms.yml`)

#### Scenario: Config command

- **WHEN** the user invokes `vd-assets config`
- **THEN** the CLI exposes default settings through `list`, `get`, `set`, and `path`

#### Scenario: Shorthand

- **WHEN** the user invokes `vd-assets -i DIR` with no subcommand
- **THEN** the CLI treats it as `vd-assets run -i DIR`

### Requirement: Fix CLIs do not open raw Office or PDF

Raw PDF and DOCX MUST be prepared by `vd-assets` before a `vd-fix-*` command consumes them.
#### Scenario: Binary sources stay out of fix CLIs

- **WHEN** the source is PDF, DOCX, or other binary Office input
- **THEN** it is converted or copied into the assets directory before any `vd-fix-*` run

### Requirement: Project directory resolution

The default assets root MUST be `.voxdecoder/`, resolved as `$VD_PROJECT_DIR`, else `VD_PROJECT_DIR` in `.voxdecoder/env` or `.env`, else the nearest `.voxdecoder/` walked up from the input or cwd.

#### Scenario: Environment override

- **WHEN** `$VD_PROJECT_DIR` is set
- **THEN** that path is the project directory override

#### Scenario: Env file

- **WHEN** `.voxdecoder/env` or `.env` contains `VD_PROJECT_DIR=…`
- **THEN** that value selects the project directory

#### Scenario: Walk up

- **WHEN** no env override is set
- **THEN** resolution walks upward from the input or cwd for the nearest `.voxdecoder/`

### Requirement: Run input and output

`vd-assets run` MUST take repeatable required `--input`/`-i` (file or directory) and write `md/` plus `terms.yml` under `--output`/`-o`, default `.voxdecoder` or `$VD_PROJECT_DIR`.
#### Scenario: Repeatable input

- **WHEN** the user passes `--input` more than once
- **THEN** every listed file or directory is a source

#### Scenario: Missing input flag

- **WHEN** `run` is invoked without `--input` / `-i`
- **THEN** the invocation is invalid CLI usage

#### Scenario: Default output

- **WHEN** `--output` / `-o` is omitted
- **THEN** the assets directory is `.voxdecoder` or `$VD_PROJECT_DIR` when that override is set

#### Scenario: Explicit output

- **WHEN** the user passes `--output` / `-o`
- **THEN** `md/` and `terms.yml` are written under that directory

### Requirement: Output layout

The output directory MUST contain `md/` (converted and copied text sources) and `terms.yml` (forms plus structured entries: aliases, canonical, metadata). Later files such as `metadata.json` or `cache/` MAY be added in that directory without a CLI change. Optional `env` MAY hold `VD_PROJECT_DIR=…`.

#### Scenario: Markdown and terms paths

- **WHEN** assets are written to `{output}`
- **THEN** text sources are under `{output}/md/` and terminology is `{output}/terms.yml`

### Requirement: Collect, classify, and convert

A run MUST collect each `-i` recursively, classify text/Markdown versus Office/PDF, require conversion when no Markdown or text is present (failing if nothing is convertible), copy text into `md/`, and extract canonical terminology into `terms.yml`.
#### Scenario: Recursive directory

- **WHEN** `-i` is a directory
- **THEN** files under it are collected recursively

#### Scenario: Text already present

- **WHEN** inputs include Markdown or other text sources
- **THEN** those sources are copied into `md/` and Office/PDF conversion is not mandatory solely because binaries are absent

#### Scenario: No text among inputs

- **WHEN** no Markdown or text source is among the inputs
- **THEN** conversion of Office/PDF is mandatory

#### Scenario: Nothing convertible

- **WHEN** conversion is mandatory and nothing is convertible
- **THEN** the run fails as an unsupported situation

#### Scenario: Terminology from processed text

- **WHEN** text has been converted or copied
- **THEN** canonical terminology is extracted into `terms.yml`

### Requirement: Supported source types

The converter MUST turn `pdf`, `docx`, `doc` (macOS `textutil`), and `xlsx`/`xlsm`/`xls` into `md/*.md`, and copy `md`, `txt`, `yaml`/`yml`, `json`, plus other text or code extensions, without conversion.
#### Scenario: Office and PDF conversion

- **WHEN** the input is `pdf`, `docx`, `doc`, `xlsx`, `xlsm`, or `xls`
- **THEN** it is converted to `md/*.md` (`doc` via macOS `textutil`)

#### Scenario: Text copied

- **WHEN** the input is `md`, `txt`, `yaml`, `yml`, `json`, or another text or code extension
- **THEN** it is copied into `md/` without conversion

### Requirement: Run options

`run` MUST accept `--ocr` (default off), `--force` (default off), `--dry-run`, `--json` only with `--dry-run`, `--progress` (`text` or `json`, default `text`), and `--quiet` / `-q` to disable stderr progress.

#### Scenario: OCR off by default

- **WHEN** `--ocr` is omitted
- **THEN** OCR stays off

#### Scenario: Force off by default

- **WHEN** `--force` is omitted
- **THEN** the extract cache is eligible for reuse

#### Scenario: JSON requires dry-run

- **WHEN** `--json` is passed without `--dry-run`
- **THEN** the CLI rejects the invocation as invalid usage

#### Scenario: Progress default and quiet

- **WHEN** `--progress` is omitted
- **THEN** progress mode is `text` on stderr, and `-q` / `--quiet` disables that progress

### Requirement: Dry-run plan

`--dry-run` MUST print the resolved plan and write nothing: text labels Inputs, Output, Markdown dir, Terms, OCR, and Force, or with `--json` the keys `inputs`, `output`, `ocr`, `force`, `markdown_dir`, and `terms`.
#### Scenario: Text plan

- **WHEN** the user passes `--dry-run` without `--json`
- **THEN** stdout shows those six labels and no assets are written

#### Scenario: JSON plan

- **WHEN** the user passes `--dry-run --json`
- **THEN** stdout is the JSON object with those six fields and no assets are written

### Requirement: Exit codes

The process MUST use exit `0` for success, `1` for a processing, convert, or write error, `2` for invalid arguments or invalid CLI usage (including an unknown option and `--json` without `--dry-run`), and `3` when an input path is missing or unreadable or the situation is unsupported (including conversion required but nothing convertible).

#### Scenario: Success

- **WHEN** the run completes
- **THEN** the exit code is `0`

#### Scenario: Processing failure

- **WHEN** convert or write fails
- **THEN** the exit code is `1`

#### Scenario: Usage failure

- **WHEN** arguments or CLI usage are invalid
- **THEN** the exit code is `2`

#### Scenario: Missing or unsupported input

- **WHEN** an input path is missing or unreadable, or conversion is required but nothing is convertible
- **THEN** the exit code is `3`

### Requirement: Success summary

After a successful run, stdout MUST print a short summary of the assets path, Markdown path, terms path, converted count, and forms count, unless the process already failed.

#### Scenario: Summary on success

- **WHEN** a run exits `0` and is not a dry-run that failed earlier
- **THEN** stdout includes those five summary facts

### Requirement: Config

Config `list`, `get`, `set`, and `path` MUST keep `progress` (default `text`, values `text`/`json`) and `ocr` (default `off`) using `on`/`off`, priority CLI then config then default, with CLI `--ocr` winning when set, at `$VD_ASSETS_CONFIG` or the platform config dir for `vd-assets`.
#### Scenario: Progress key

- **WHEN** the user runs `vd-assets config set progress json`
- **THEN** the stored progress default becomes `json` unless a CLI `--progress` overrides it

#### Scenario: OCR key

- **WHEN** config `ocr` is `on` and the CLI does not pass `--ocr`
- **THEN** the config preference applies

#### Scenario: CLI OCR wins

- **WHEN** CLI `--ocr` is set
- **THEN** it overrides the config OCR preference

#### Scenario: Boolean spelling

- **WHEN** the user sets a boolean key
- **THEN** the accepted values are `on` and `off`

### Requirement: Progress events

Progress MUST be stderr text by default, or shared `vd-progress` NDJSON (`start` with `input`, `output`, `artifact_type` `assets`; `phase` including `converting` and `terms`; `done` with `output`, `path`, `duration_sec`, `char_count`; `error` with `code` and `message`, convert failure `convert_failed`) for `--progress=json`, and be omitted for `-q`/`--quiet`.
#### Scenario: Text progress

- **WHEN** progress mode is `text` and the run is not quiet
- **THEN** human-readable progress is written to stderr

#### Scenario: JSON progress shape

- **WHEN** progress mode is `json`
- **THEN** stderr events include `start` (`input`, `output`, `artifact_type` `assets`), `phase` (including `converting` and `terms`, with `percent`), `done` (`output`, `path`, `duration_sec`, `char_count`), or `error` (`code`, `message`), and a convert failure uses code `convert_failed`

#### Scenario: Quiet

- **WHEN** the user passes `-q` or `--quiet`
- **THEN** stderr progress is disabled

### Requirement: Extract cache

The extract cache MUST live at `$VD_ASSETS_CACHE` or platform cache `vd-assets/extract/`, store extracted text keyed by path key + size + mtime + OCR mode, skip re-parse on that fingerprint, and ignore the cache when `--force` is set.
#### Scenario: Cache hit

- **WHEN** a source fingerprint and OCR mode match a cache entry and `--force` is off
- **THEN** extracted text is reused and the source is not re-parsed

#### Scenario: Force rebuild

- **WHEN** the user passes `--force`
- **THEN** the extract cache is ignored and sources are re-parsed

### Requirement: Fix CLIs discover assets

A `.voxdecoder/` next to the fix input MUST be the default `--context` for `vd-fix-asr` and the default `--terms` for `vd-fix-terms`, unless overridden by `--context`, `--terms`, `$VD_PROJECT_DIR`, or `VD_PROJECT_DIR` in `.voxdecoder/env` or `.env`.
#### Scenario: Automatic project dir

- **WHEN** `.voxdecoder/` is present for a fix CLI input and no override is set
- **THEN** `vd-fix-asr` and `vd-fix-terms` read that assets directory

#### Scenario: Explicit override

- **WHEN** the user sets `--context`, `--terms`, `$VD_PROJECT_DIR`, or `VD_PROJECT_DIR` in `.voxdecoder/env` or `.env`
- **THEN** that override selects the assets directory instead of the nearest default

### Requirement: Extractor internals are not the CLI contract

Office/PDF extractor internals and the OCR engine MUST stay outside the public contract of inputs, assets output dir, optional OCR, force, dry-run, and progress.
#### Scenario: Public surface

- **WHEN** a caller depends on `vd-assets`
- **THEN** it depends on those CLI controls and not on a specific extractor or OCR engine

### Requirement: Asset guarantees

`vd-assets` MUST NOT rewrite transcript artifacts, invent glossary entries without text support in the sources, call cloud OCR or conversion APIs, or replace `vd-fix-*`.

#### Scenario: No invented glossary rows

- **WHEN** processed source text does not support a glossary entry
- **THEN** that entry is not invented in `terms.yml`

#### Scenario: No cloud conversion

- **WHEN** conversion or OCR runs
- **THEN** it does not call a cloud OCR or conversion API

### Requirement: Dictionary loader

`vd_assets::load_dictionary` MUST prefer a `.voxdecoder` directory, also accept text, Markdown, or `terms.yml`, and reject Office or PDF with a hint to run `vd-assets` first.
#### Scenario: Assets directory

- **WHEN** a fix CLI loads a `.voxdecoder` directory
- **THEN** `load_dictionary` accepts it

#### Scenario: Text or terms file

- **WHEN** the loader is given text, Markdown, or `terms.yml`
- **THEN** the load is accepted

#### Scenario: Binary handed to the loader

- **WHEN** the loader is given Office or PDF
- **THEN** it errors and hints to run `vd-assets` first
