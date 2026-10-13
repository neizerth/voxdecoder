# vd-fix-casing

## Purpose

`vd-fix-casing` rewrites presentation only (punctuation, casing, whitespace, quotes, dashes, sentence layout) and never changes words. It is an implemented workspace member. Default audio order is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. `cli.md` lists `install`, `remove`, `list`, and `info`.

Sources: `src/cli/fix/vd-fix-casing/cli.md`, `src/cli/fix/vd-fix-casing/README.md`, shared chain in `src/cli/fix/README.md`.

## Requirements

### Requirement: Pipeline position
`vd-fix-casing` SHALL be the first fix step in the default audio job. The default audio order is `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`. Disfluency is in that default job.

#### Scenario: Default audio order
- **WHEN** the default audio job is built
- **THEN** the fix steps run as `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, `fix-layout`

### Requirement: Command set
`vd-fix-casing` SHALL provide `run`, `install`, `remove`, `list`, `info`, and `config`, with `vd-fix-casing -i FILE` equivalent to `run -i FILE`.

#### Scenario: Background jobs
- **WHEN** the operator needs a queue or multi-run state
- **THEN** that work belongs to `vd-srv`

### Requirement: Artifact types
`vd-fix-casing run` SHALL accept `txt`, `json`, `jsonl`, `srt`, `vtt`, `md`, and `vd-*` native artifacts, preserving input type as output type.

#### Scenario: Type pairs
- **WHEN** the input is `txt`, `json`, `jsonl`, `srt`, `vtt`, or `md`
- **THEN** the output uses that same type

### Requirement: Output paths
`vd-fix-casing run` SHALL require `--input` / `-i`, write `{input_dir}/{input_stem}.fixed.{ext}` by default, honor `-o`, `-d` (`{input_stem}.fixed.{ext}` in that directory), and `--in-place`, and exit 2 if more than one of `-o`, `-d`, and `--in-place` is set.

#### Scenario: Default stem
- **WHEN** input is `meeting.txt`, `meeting.json`, or `meeting.srt` and no output flag is set
- **THEN** the output is `meeting.fixed.txt`, `meeting.fixed.json`, or `meeting.fixed.srt` beside the input

#### Scenario: Existing output
- **WHEN** the output exists and neither `--overwrite` nor `--in-place` is set
- **THEN** the process exits 2

### Requirement: Presentation-only edits
`vd-fix-casing` SHALL change only punctuation, casing, whitespace, quotes, dashes, and sentence layout, and leave words unchanged.

#### Scenario: Documented example
- **WHEN** the text is `мы обсуждали кубернетис и сейфтензорс`
- **THEN** presentation may become `Мы обсуждали кубернетис и сейфтензорс.`

#### Scenario: Refused jobs
- **WHEN** the requested change is ASR repair, terminology normalization, translation, sentence rewriting, or a word change
- **THEN** `vd-fix-casing` does not do that job

### Requirement: Structural guarantees
`vd-fix-casing` SHALL leave words, segment boundaries, timestamps, speaker labels, ids, and metadata unchanged, rewriting only presentation inside transcript text.

#### Scenario: Same structure
- **WHEN** a timed or speaker-labeled artifact is processed
- **THEN** boundaries, timestamps, speaker labels, ids, and metadata stay as in the input

### Requirement: Language and optional packs
`vd-fix-casing` SHALL default `--language` / `-l` to `ru`, ship `ru` and `en`, reserve `de` and `auto`, run on the embedded lexicon without `install`, and prefer an installed pack when one is present.

#### Scenario: Builtin without install
- **WHEN** no pack is installed for the selected language
- **THEN** `run` uses the embedded lexicon and a missing pack is not exit 4

#### Scenario: Installed pack wins
- **WHEN** a pack for the selected language is installed
- **THEN** that pack is preferred over the embedded lexicon

#### Scenario: Reserved codes
- **WHEN** the operator selects `de` or `auto`
- **THEN** those codes are reserved, and `list --all` may show `de` as missing (not shipping)

### Requirement: Dry-run plan
`vd-fix-casing run --dry-run` SHALL print the resolved plan and exit 0 without rewriting, using `--json` for the machine-readable plan.

#### Scenario: Text fields
- **WHEN** dry-run text is printed
- **THEN** it reports input, artifact type, output, language, model, pack installed (`no (builtin)` or `yes`), in-place, and overwrite

#### Scenario: JSON fields
- **WHEN** `--dry-run --json` is used
- **THEN** stdout includes `input`, `artifact_type`, `output`, `language`, `model`, `installed`, `in_place`, and `overwrite`

### Requirement: Run options and progress
`vd-fix-casing` SHALL default progress to `text` on stderr, accept `--progress=json` and `-q` / `--quiet`, and keep stdout free except for dry-run, info, and list text.

#### Scenario: Run NDJSON
- **WHEN** `run --progress=json` emits events
- **THEN** events include `start` (input, output, artifact type, language, model), phases `loading`, `processing` (with `span` / `span_total`), and `writing`, then `done` (output, `duration_sec`, `char_count`) or `error` code `backend_init_failed`

#### Scenario: Single-span text
- **WHEN** the artifact is a single-span `txt`
- **THEN** processing still emits a percent, while `span` / `span_total` matter for multi-span `srt` or `json`

### Requirement: Run exit codes
`vd-fix-casing run` SHALL use exit 0 for success, 1 for a processing error, 2 for invalid arguments or usage, 3 when the input is missing, unreadable, or an unsupported artifact type, and 4 when the inference backend fails to initialize.

#### Scenario: Exit 2 causes
- **WHEN** the operator passes an unknown option, combines `-o` with `-d` or `--in-place`, or the output exists without `--overwrite`
- **THEN** the process exits 2

#### Scenario: Corrupt pack
- **WHEN** an installed pack is corrupt and the backend cannot initialize
- **THEN** the process exits 4

### Requirement: Pack install
`vd-fix-casing install` SHALL be optional, cache or override the embedded lexicon for `ru` or `en` (or every shipping pack with `--all`), and reinstall when `--force` is set.

#### Scenario: Already installed
- **WHEN** the pack is present and `--force` is absent
- **THEN** install is a no-op that reports already installed

#### Scenario: Temp files
- **WHEN** a later install runs after an interruption
- **THEN** leftover `*.tmp` files are deleted

#### Scenario: Install progress
- **WHEN** `install --progress=json` emits events
- **THEN** events include `start`, phase `downloading` with byte counts, `done`, and `error` code `download_failed`

### Requirement: Pack cache location
`vd-fix-casing` SHALL default the models directory to `~/.cache/vd-fix-casing/models` on Linux (or `$XDG_CACHE_HOME/…`), `~/Library/Caches/vd-fix-casing/models` on macOS, and `%LOCALAPPDATA%\vd-fix-casing\cache\models` on Windows, overridable by `VD_FIX_CASING_MODELS_DIR`, `config set download_root`, or `--download-root`.

#### Scenario: Flag override
- **WHEN** `--download-root` is set on install or run
- **THEN** that directory is the models directory

### Requirement: Remove, list, and info
`vd-fix-casing` SHALL remove a catalog pack (skipping the prompt with `--yes` / `-y`), list packs with `--all` and `--format text` or `json`, and show pack metadata with `info`, using `--json` for machine-readable metadata.

#### Scenario: List marks
- **WHEN** list prints shipping packs
- **THEN** a ready pack is marked `✓` and a not-shipping entry such as `de` is `○` missing

#### Scenario: Info fields
- **WHEN** `info ru` is printed as text
- **THEN** it includes name, language, backend `rules`, version, installed, path, and size

### Requirement: Config keys
`vd-fix-casing config` SHALL support `list`, `get`, `set`, and `path`, store booleans as `on`/`off`, and keep `language` (`ru`), `download_root` (empty means platform cache), `in_place` (`off`), and `progress` (`text`).

#### Scenario: CLI over config over default
- **WHEN** config `language` differs from `--language` and from the default
- **THEN** the CLI value wins, otherwise config, otherwise `ru`

### Requirement: Product boundaries
`vd-fix-casing` SHALL leave misheard words to `vd-fix-asr`, canonical names to `vd-fix-terms`, job state to `vd-srv`, and re-transcription to `vd-gigaam` or `vd-whisper`.

#### Scenario: No shared multi-fix engine
- **WHEN** another fix binary has ASR or glossary flags
- **THEN** those flags are not added to `vd-fix-casing`

#### Scenario: Output type stays
- **WHEN** presentation is rewritten
- **THEN** the artifact is not restyled into another format
