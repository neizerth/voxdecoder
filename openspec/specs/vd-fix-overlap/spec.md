# vd-fix-overlap

## Purpose

`vd-fix-overlap` removes duplicated speech that diarization assigned to more than one speaker and never deletes unique speech. `cli.md` and the tool README both say status "implemented." ADR 0012 status: "Implemented — both crates shipped and wired into `vd-pipeline`/`vd-meeting`." Shared `src/cli/fix/README.md` does not list this CLI and its shared I/O paragraph does not match this command: there is no `--dry-run`, no `--progress`, and no `--language`. Default output still uses `{stem}.fixed.{ext}` when a write happens. Priority remains CLI over config over default for the thresholds this CLI defines.

Sources: `src/cli/fix/vd-fix-overlap/cli.md`, `src/cli/fix/vd-fix-overlap/README.md`, overlap half of `docs/adr/0012-local-cleanup-disfluency-and-overlap.md` (including the placement correction and Decision).

`fix-overlap` runs after `meeting-merge`, and only when there are at least two text branches. Default audio order is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. `cli.md` does not list `install`, `remove`, `list`, or `info`.

## Requirements

### Requirement: Pipeline position
`vd-fix-overlap` SHALL run after `meeting-merge`, and only when there are at least two text branches.

#### Scenario: Two text branches
- **WHEN** a meeting plan has at least two text branches
- **THEN** `fix-overlap` is appended after `meeting-merge`

#### Scenario: Fewer than two text branches
- **WHEN** a meeting plan has fewer than two text branches
- **THEN** `fix-overlap` is not inserted

#### Scenario: Same artifact path in the job
- **WHEN** `vd-pipeline` runs the wired step
- **THEN** it passes `--apply` and rewrites the meeting artifact path `meeting-merge` just wrote, rather than a new `.fixed.` file

### Requirement: Command set
`vd-fix-overlap` SHALL provide `run` and `config`, with `vd-fix-overlap -i FILE` equivalent to `run -i FILE`.

#### Scenario: Report-only default
- **WHEN** `run` has neither `--apply` nor `-o`, `-d`, or `--in-place`
- **THEN** it only reports candidate pairs and writes nothing

### Requirement: Input shape
`vd-fix-overlap run` SHALL require `--input` / `-i` as JSON or JSONL whose turns carry speaker, timing, and text, and exit 3 for `txt`, `md`, `srt`, or `vtt` with "no speaker turns found".

#### Scenario: Meeting turn object
- **WHEN** the file matches the documented shape
- **THEN** a turn may look like `{"speaker","start_sec","end_sec","text"}` inside `turns`, or a JSONL object line

#### Scenario: Recognized keys
- **WHEN** fields are read
- **THEN** speaker keys are `speaker`, `speaker_id`, or `speaker_label`; start keys are `start_sec`, `start_time`, or `start`; end keys are `end_sec`, `end_time`, or `end`; text keys are `text`, `content`, `transcript`, `utterance`, `caption`, `sentence`, or `line`; matching is case-insensitive and first match wins

#### Scenario: Optional speaker and timing
- **WHEN** speaker or timing is missing on an object that has a recognized text key
- **THEN** it is still a turn, and missing timing means the turn is treated as temporally close to every other turn

#### Scenario: Malformed JSON
- **WHEN** the input JSON cannot be processed
- **THEN** the process exits 1

#### Scenario: Missing file
- **WHEN** the input is missing or unreadable
- **THEN** the process exits 3

### Requirement: Core rule
`vd-fix-overlap` SHALL flag only cross-speaker pairs that are temporally close and textually duplicated, and preserve both copies when confidence is not high enough.

#### Scenario: Temporal closeness
- **WHEN** ranges overlap or the gap is within `max_gap_ms`
- **THEN** the pair may count as temporally close

#### Scenario: Text match
- **WHEN** text is identical after normalization
- **THEN** kind is `exact`

#### Scenario: Near match
- **WHEN** normalized edit-distance similarity is at or above the threshold and the text is not identical
- **THEN** kind is `near`

#### Scenario: Same speaker
- **WHEN** both turns are the same speaker
- **THEN** the pair is never flagged

#### Scenario: Below threshold
- **WHEN** a turn is below both the similarity and temporal tests
- **THEN** it is not modified

### Requirement: Apply, trim, and remove
`vd-fix-overlap` SHALL treat `-o`, `-d`, or `--in-place` as implying `--apply`, and on apply delete a `drop` turn whose action is `remove` or rewrite its text to `trimmed_text` when the action is `trim`.

#### Scenario: Output flags exclude each other
- **WHEN** more than one of `-o`, `-d`, and `--in-place` is set
- **THEN** the process exits 2

#### Scenario: Default output path
- **WHEN** apply writes a new file and no explicit path is set
- **THEN** the path is `{input_dir}/{input_stem}.fixed.{ext}`

#### Scenario: Existing output
- **WHEN** that output exists and `--overwrite` is absent
- **THEN** the process exits 2

#### Scenario: Nothing to write
- **WHEN** `--apply` finds no pairs
- **THEN** nothing is written and there is no `.fixed.` file

#### Scenario: Whole-turn remove
- **WHEN** action is `remove`
- **THEN** the whole `drop` turn is deleted because it has no content beyond `keep`

#### Scenario: Prefix or suffix trim
- **WHEN** `drop` case-insensitively contains `keep`'s text as a clean prefix or suffix plus a real remainder
- **THEN** action is `trim`, the turn survives with text replaced by that remainder, and `trimmed_text` is reported

#### Scenario: Mid-string fuzzy match
- **WHEN** a near match has no clean prefix or suffix boundary
- **THEN** action is `remove` and the turn is not partially trimmed

#### Scenario: Fields kept on trim
- **WHEN** a trim is applied
- **THEN** speaker and timing on that turn stay untouched

### Requirement: Report
`vd-fix-overlap run` SHALL print a text summary on stdout unless `--quiet` suppresses it or `--json` replaces it with the pair array.

#### Scenario: Text hit
- **WHEN** pairs exist and output is text
- **THEN** the summary includes the pair count, turns checked, and lines such as `[exact] keep=0 (A) drop=1 (B) similarity=1.00`

#### Scenario: Text miss
- **WHEN** no pair is flagged
- **THEN** the text is `No duplicate speech detected (N turns checked).`

#### Scenario: JSON object
- **WHEN** `--json` is set
- **THEN** each object has `keep`, `keep_speaker`, `drop`, `drop_speaker`, `kind` (`exact` or `near`), `similarity`, and `action` (`remove` or `trim`), plus `trimmed_text` for a trim

#### Scenario: Indices
- **WHEN** `keep` and `drop` are reported
- **THEN** they are indices into the detected-turns list in document order

### Requirement: Thresholds
`vd-fix-overlap` SHALL default similarity to `0.85` and max gap to `500` ms, and accept `--similarity-threshold` in `[0.0, 1.0]` and `--max-gap-ms` as overrides.

#### Scenario: Bad threshold
- **WHEN** `--similarity-threshold` is outside `[0.0, 1.0]`, `-i` is missing, or output flags conflict
- **THEN** the process exits 2

### Requirement: Exit codes
`vd-fix-overlap run` SHALL use exit 0 for success including no duplicates found, 1 for a processing error, 2 for invalid arguments, and 3 when the input is missing, unreadable, or has no speaker turns.

#### Scenario: Quiet apply
- **WHEN** the operator runs `--apply -q`
- **THEN** summary and status lines are suppressed and a successful run still exits 0

### Requirement: Config keys
`vd-fix-overlap config` SHALL support `list`, `get`, `set`, and `path` for `similarity_threshold` (`0.85`) and `max_gap_ms` (`500`), with CLI overriding config overriding default.

#### Scenario: Documented sets
- **WHEN** the operator sets `similarity_threshold` to `0.9` or `max_gap_ms` to `250`
- **THEN** those values become the configured thresholds unless the CLI overrides them

### Requirement: Never modify
`vd-fix-overlap` SHALL leave speaker order, timestamps, speaker identities, and unique additions unchanged except for deleting a duplicate `drop` turn or replacing that turn's text on a deterministic trim.

#### Scenario: Safe exact duplicate
- **WHEN** speaker A and speaker B have the same line, such as "Let's deploy tomorrow."
- **THEN** one copy is kept

#### Scenario: Partial duplicate example
- **WHEN** A says "Deploy tomorrow morning." and B says "Tomorrow morning." and containment is deterministic
- **THEN** the duplicated fragment may be trimmed and the unique remainder kept

#### Scenario: Uncertain
- **WHEN** the pair is uncertain
- **THEN** both copies are preserved

### Requirement: Product boundaries
`vd-fix-overlap` SHALL leave fillers and false starts to `vd-fix-disfluency`, misrecognized words to `vd-fix-asr`, diarization itself to `vd-diarize`, meeting-document assembly to `vd-meeting`, and mid-text fragment excision that is not a clean prefix or suffix as not implemented.

#### Scenario: No LLM
- **WHEN** overlap cleanup runs
- **THEN** detection and apply stay deterministic and do not require an LLM

#### Scenario: Recommendation versus mutation
- **WHEN** detection returns `keep` and `drop` indices
- **THEN** the detector itself does not mutate; `run` mutates only with `--apply` or an output flag
