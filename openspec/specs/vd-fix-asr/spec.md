# vd-fix-asr

## Purpose

`vd-fix-asr` repairs recognition mistakes inside transcript text and does not invent unsupported content. `cli.md` status: "implemented — staged deterministic pipeline (ADR 0010). Pack downloads are still a possible future." Tool README status: "implemented — staged deterministic pipeline. Packs / `install` not required." ADR 0010 status: "Implemented — all 6 stages + confidence policy + layered dictionaries shipped." ADR 0010 Context still says the text is "architecture for a future iteration" and "does not mandate an immediate rewrite"; follow the Decision, not that Context. ADR 0014 status: "Implemented — glued-onset, hyphen-stutter, and dictionary-gated orphan-letter removal all wired `vd-text` → `vd-fix-disfluency`." ADR 0020 status: "Tier 0 implemented (all 4 items)." This spec takes only the Tier 0 parts that change `vd-fix-asr` (Stage 4 dictionary segmentation and residual punctuation). Tier 2 `vd-fix-ai` is out of this spec.

Sources: `src/cli/fix/vd-fix-asr/cli.md`, `src/cli/fix/vd-fix-asr/README.md`, `src/cli/fix/README.md`, `docs/adr/0010-vd-fix-asr-local-transcript-cleanup.md`, `docs/adr/0014-orphan-letters-and-filler-cleanup.md`, ASR-stage parts of `docs/adr/0020-local-ai-transcript-cleanup-pass.md`.

Resolved to `cli.md` plus the ADR Decisions. `vd-fix-asr` owns character-level spacing and punctuation; casing owns case; layout owns paragraph reflow. Public dictionaries are project then user, with no builtin table and no `install`. Report keys and the `ru` focus with `en` / `de` / `auto` reserved follow `cli.md`. The public materials flag is `--materials`. "Never rewrites" means no paraphrase; deterministic word changes inside text spans are allowed. Hunspell crate name stays unspecified. ADR 0014 filler modes belong to `vd-fix-disfluency`, not this CLI.

## Requirements

### Requirement: Pipeline position
`vd-fix-asr` SHALL run after `fix-casing` and before `fix-disfluency` in the default audio job. The default audio order is `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`.

#### Scenario: Default audio order
- **WHEN** the default audio job is built
- **THEN** `fix-asr` sits between `fix-casing` and `fix-disfluency`, and `fix-layout` follows `fix-terms`

### Requirement: Command set
`vd-fix-asr` SHALL provide public commands `run` and `config` only, with `vd-fix-asr -i FILE` equivalent to `run -i FILE`, and keep `install` / `remove` / `list` / `info` off the public surface.

#### Scenario: No install required
- **WHEN** the operator runs the staged rules pipeline
- **THEN** pack download commands are not required and are not part of the public surface yet

#### Scenario: Background jobs
- **WHEN** the operator needs a queue or multi-run state
- **THEN** that work belongs to `vd-srv`

### Requirement: Artifact types and output
`vd-fix-asr run` SHALL require `--input` / `-i`, accept `txt`, `json`, `jsonl`, `srt`, `vtt`, `md`, and `vd-*` native artifacts with the same output type, default to `{input_dir}/{input_stem}.fixed.{ext}`, and exit 2 if more than one of `-o`, `-d`, and `--in-place` is set.

#### Scenario: Default names
- **WHEN** input is `meeting.txt`, `meeting.json`, or `meeting.srt` with no output flag
- **THEN** the output is `meeting.fixed.txt`, `meeting.fixed.json`, or `meeting.fixed.srt`

#### Scenario: Existing output
- **WHEN** the output exists and neither `--overwrite` nor `--in-place` is set
- **THEN** the process exits 2

### Requirement: Meaning-only wording changes
`vd-fix-asr` SHALL change words only to restore intended meaning, only inside transcript text spans, and never invent information unsupported by the transcript, neighboring context, or `--materials`.

#### Scenario: Recognition example
- **WHEN** the text is `мы используем гитхап экшенс`
- **THEN** wording repair may yield `мы используем гитхаб экшенс`, leaving `GitHub Actions` to `vd-fix-terms`

#### Scenario: Refused jobs
- **WHEN** the change would paraphrase, summarize, translate, restyle for style or brevity, lock a project-canonical name, re-run ASR, or decide casing or paragraph reflow
- **THEN** `vd-fix-asr` does not do that job

#### Scenario: Not an editor or LLM
- **WHEN** cleanup runs under the default contract
- **THEN** it stays fully local, reproducible, and free of generative rewriting, with model family and engine brand outside the public CLI

### Requirement: Six stages in order
`vd-fix-asr` SHALL run six deterministic stages in order: spacing, punctuation, duplicates, merge/split, alphabet, then dictionary plus context or neighbor fuzzy correction.

#### Scenario: Spacing
- **WHEN** stage 1 runs
- **THEN** it normalizes tabs, space runs, and line endings

#### Scenario: Punctuation
- **WHEN** stage 2 runs
- **THEN** it fixes duplicate marks, replaces `...` with `…`, and removes space before punctuation, as in `....` to `…` and `Да , конечно` to `Да, конечно`

#### Scenario: Duplicates
- **WHEN** stage 3 runs
- **THEN** it fixes adjacent repeated words (`эти эти стандарты` to `эти стандарты`), repeated filler syllables (`ииии` to `и`, `ээээ` to `ээ`), and within-token doubling (`каккак` to `как`)

#### Scenario: Merge and split
- **WHEN** stage 4 runs
- **THEN** dictionary-assisted boundary repair may change `этотоже` to `это тоже`, and `поопробуем` to `попробуем` or `френтенд` to `фронтенд` only when deterministic

#### Scenario: Alphabet
- **WHEN** stage 5 sees a mixed-script homoglyph such as `SРE`
- **THEN** it may become `SRE` only at extremely high confidence

#### Scenario: Dictionary
- **WHEN** stage 6 runs
- **THEN** it applies curated ASR-mistake lookup and context or neighbor fuzzy correction, and meeting materials feed that fuzzy pass rather than a static word list

#### Scenario: After casing
- **WHEN** fix-casing already collapsed whitespace and tidy punctuation
- **THEN** stages 1 and 2 are accepted no-ops on that text and still run for standalone `vd-fix-asr`

#### Scenario: Rule categories
- **WHEN** a rule is classified
- **THEN** its category is `spacing`, `punctuation`, `duplicate`, `merge`, `split`, `dictionary`, or `alphabet`

### Requirement: Stage 4 wordform gate
`vd-fix-asr` stage 4 SHALL accept a repeated-trailing-syllable strip or a split or merge only when the result is a known wordform from the dictionary-backed checker, including `отличноно` to `отлично`, without a hard dependency on a Natasha or pymorphy sidecar.

#### Scenario: Placeholder table is not the end state
- **WHEN** ADR 0020 describes the old two-entry `SPLIT_TABLE` / `MERGE_TABLE`
- **THEN** Tier 0 replaces that placeholder with dictionary-backed segmentation that also covers `этотоже` and `дата сет` instead of special-casing only those entries

#### Scenario: Hunspell shape, crate unnamed
- **WHEN** the dictionary mechanism is described
- **THEN** the format is Hunspell lemma plus affix rules, consumed by a pure-Rust checker whose crate name the ADR marks unverified, with an optional frequency list that is not required for the validity test

#### Scenario: Install still not public
- **WHEN** ADR 0020 mentions an install or catalog asset pattern that it also calls not yet built
- **THEN** `cli.md` still does not publish `install` / `remove` / `list` / `info`

#### Scenario: Open questions remain written
- **WHEN** ADR 0020 Open questions are read beside the "Tier 0 implemented" status
- **THEN** crate, license, and `ru_RU` `.dic` / `.aff` source are still listed as unresolved, so this spec does not name an implementation crate

### Requirement: Residual boundary punctuation
`vd-fix-asr` punctuation cleanup SHALL cover residual boundary noise such as stray `..` from adjacent sentence-enders that a window stitch did not already remove, and leave leftover mid-sentence capitals to casing rather than to this binary.

#### Scenario: Class D split
- **WHEN** ADR 0020 class D lists `Так,.`, `программой..`, and a mid-sentence capital
- **THEN** duplicate or stray punctuation is in this punctuation stage, and the capital is not an ASR case decision

### Requirement: Structural guarantees
`vd-fix-asr` SHALL leave segment boundaries, timestamps, speaker labels, ids, metadata, and artifact type unchanged.

#### Scenario: Text spans only
- **WHEN** a word changes
- **THEN** the change is inside a transcript text span

### Requirement: Language
`vd-fix-asr` SHALL default `--language` / `-l` to `ru` (Russian with English insertions) and treat `en`, `de`, and `auto` as reserved.

#### Scenario: Unknown language
- **WHEN** `--language` is unknown
- **THEN** the process exits 2

#### Scenario: ADR pack claim
- **WHEN** ADR 0010 says initial packs are `ru` and `en`
- **THEN** `cli.md` still marks `en` reserved rather than shipping

### Requirement: Materials and neighbors
`vd-fix-asr` SHALL default `--materials` to the nearest `.voxdecoder/` walked up from the input when present, let repeatable explicit paths replace that default, and default `--context-neighbors` to `1` (`0` means the span only).

#### Scenario: Project override
- **WHEN** `$VD_PROJECT_DIR` or `VD_PROJECT_DIR=` in `.voxdecoder/env` or `.env` is set
- **THEN** that directory overrides the walked default, and explicit `--materials` still replaces it

#### Scenario: Asset unit
- **WHEN** materials are a project assets directory
- **THEN** Markdown is recognition context and `terms.yml` is vocabulary hints, not canonical term locking, and raw Office or PDF is not a materials path

#### Scenario: Flag name
- **WHEN** the shared fix README says `--context`
- **THEN** the public flag in `cli.md` is `--materials`

### Requirement: Confidence policy
`vd-fix-asr` SHALL give every rule confidence `certain`, `likely`, or `unsafe`, apply `certain` and `likely` by default, apply only `certain` with `--strict`, and also apply `unsafe` with `--aggressive`.

#### Scenario: Conflicting flags
- **WHEN** `--strict` and `--aggressive` are both set
- **THEN** the process exits 2

#### Scenario: Unsafe withheld by default
- **WHEN** neither strict nor aggressive is set
- **THEN** `unsafe` replacements are not applied

### Requirement: Dictionaries
`vd-fix-asr` SHALL layer the public ASR-mistake dictionary as project (`{--project}/.voxdecoder/asr-dictionary.yml` when present) then repeatable `--dictionary` user files (last wins), and state that there is no in-code builtin table.

#### Scenario: ADR Decision layers
- **WHEN** ADR 0010 Decision is read
- **THEN** it records builtin, then pack (reserved, unused), then project, then user, which disagrees with the public "no builtin table" line

#### Scenario: File shape
- **WHEN** a dictionary file is shown
- **THEN** `cli.md` uses `terms.yml` shape with `version`, `entries` of `canonical` plus `variants`, and `forms`, as in canonical `JSFiddle` with variant `JS Fidls`

#### Scenario: Spelling of the JS example
- **WHEN** ADR 0010 scope illustrates `JS Fidls`
- **THEN** the scope line says `JS Fiddle` and the dictionary example says `JSFiddle`

### Requirement: Report
`vd-fix-asr --report` SHALL print JSON counts of hits actually applied per category plus `unsafe` for hits the active policy withheld.

#### Scenario: CLI keys
- **WHEN** the report object is emitted
- **THEN** the keys are `alphabet`, `dictionary`, `duplicate`, `merge`, `punctuation`, `spacing`, `split`, and `unsafe`

#### Scenario: Withheld likely hits
- **WHEN** `--strict` declines a `likely` hit
- **THEN** that hit counts in `unsafe`, not only rules tagged `unsafe`

#### Scenario: ADR sample keys
- **WHEN** the pre-decision ADR sample report is read
- **THEN** its keys (`duplicates`, `merged`, and no `punctuation` or `alphabet`) are not the `cli.md` object

### Requirement: Dry-run plan
`vd-fix-asr run --dry-run` SHALL print the resolved plan and exit 0 without rewriting, using `--json` for the machine-readable plan.

#### Scenario: Text fields
- **WHEN** dry-run text is printed
- **THEN** it reports input, artifact type, output, language, context, context neighbors, in-place, and overwrite

#### Scenario: JSON fields
- **WHEN** `--dry-run --json` is used
- **THEN** stdout includes `input`, `artifact_type`, `output`, `language`, `context`, `context_neighbors`, `in_place`, and `overwrite`

### Requirement: Progress channel
`vd-fix-asr run` SHALL emit stderr progress as `text` by default or NDJSON when `--progress=json`, omit it with `-q` / `--quiet`, and keep stdout free except dry-run and config text.

#### Scenario: Run events
- **WHEN** `run --progress=json` emits events
- **THEN** events include `start` (input, output, artifact type, language), phases `loading`, `processing` (with `span` / `span_total`), and `writing`, then `done` (output, `duration_sec`, `char_count`) or `error` code `backend_init_failed`

### Requirement: Run exit codes
`vd-fix-asr run` SHALL use exit 0 for success, 1 for a processing error, 2 for invalid arguments or usage, 3 when the input is missing, unreadable, or an unsupported type, and 4 when the inference backend fails to initialize.

#### Scenario: Exit 2 causes
- **WHEN** the operator passes an unknown option, an unknown `--language`, combines `-o` with `-d` or `--in-place`, combines `--strict` with `--aggressive`, or the output exists without `--overwrite`
- **THEN** the process exits 2

### Requirement: Config keys
`vd-fix-asr config` SHALL support `list`, `get`, `set`, and `path`, store booleans as `on`/`off`, and keep `language` (`ru`), `context_neighbors` (`1`), `in_place` (`off`), and `progress` (`text`).

#### Scenario: Priority
- **WHEN** CLI, config, and default disagree
- **THEN** CLI wins, then config, then default

### Requirement: Out of scope for this binary
`vd-fix-asr` SHALL leave terminology to `vd-fix-terms`, capitalization to `vd-fix-casing`, paragraph layout to `vd-fix-layout`, and diarization, generative punctuation restoration, grammar correction, style improvement, and summarization out of this tool.

#### Scenario: Boundaries table
- **WHEN** the README boundaries table is applied together with stages 1–2
- **THEN** punctuation and casing as a presentation job stay with `vd-fix-casing`, while character-level spacing and punctuation remain here

#### Scenario: Re-transcription
- **WHEN** the words have to be recovered from audio
- **THEN** that work belongs to `vd-gigaam` or `vd-whisper`, not this CLI

### Requirement: ADR 0014 boundary
`vd-fix-asr` SHALL keep deterministic ASR-spelling repairs such as `идимо` to `видимо`, and leave orphan letters, glued-onset stutter, hyphen stutter, standalone hesitation, repeated fillers, and false starts to `vd-fix-disfluency`.

#### Scenario: Orphan letters
- **WHEN** the fragment is a single letter acting as hesitation, as in `я... э... думаю` to `я думаю`, `м... хорошо` to `хорошо`, or `а... ну...` to `ну...`
- **THEN** ADR 0014 assigns that removal to disfluency, not to this CLI

#### Scenario: Glued onset
- **WHEN** a leading doubled character is glued on, as in `Ччисто` to `Чисто` or `Ддавай` to `Давай`, for a word of length at least 4 whose remainder is a plausible form, excluding initials, acronyms, and protected tokens
- **THEN** ADR 0014 assigns that rule to disfluency via `vd-text`

#### Scenario: Hyphen stutter
- **WHEN** the pattern is `я-я думаю`, `по-поэтому`, `н-н-ну`, or `и-и-и`
- **THEN** ADR 0014 assigns the collapse to disfluency

#### Scenario: Repeated fillers and empty chains
- **WHEN** the pattern is `ну... ну...`, `так-так`, `да-да-да`, or a chain of `ээ...` / `эм...` / `мм...`, and it is clearly involuntary
- **THEN** ADR 0014 assigns that cleanup to disfluency configuration, not to ASR stage 6

#### Scenario: Hesitation sounds
- **WHEN** the tokens are `ээ`, `эээ`, `эм`, `мм`, or `ммм`
- **THEN** ADR 0014 removes or collapses them in disfluency depending on mode

#### Scenario: Disfluency does not own ASR spelling
- **WHEN** ADR 0014 lists what the disfluency extension does not own
- **THEN** that list is duplicate phrases, paragraph layout, terminology, ASR spelling, and overlap removal

#### Scenario: ADR 0014 modes are not ASR flags
- **WHEN** ADR 0014 defines `off`, `light` (default; high-confidence artifacts such as `эээ`, `ммм`, `н-н-ну`, `и-и-и`), `normal` (also `ну... ну...`), and `aggressive` (false starts, filler chains, longer hesitations; may alter style; not recommended by default)
- **THEN** those modes are not `vd-fix-asr` options; this CLI's `--aggressive` is the unsafe-confidence policy

#### Scenario: Protected conversational lines
- **WHEN** the line is `Ну да.`, `Ну конечно.`, `Да-да.`, `Так-так.`, `Вот именно.`, `Ага.`, or `Угу.`
- **THEN** ADR 0014 says never remove them unless classified as hesitation, and a sole-turn `угу` stays while trailing `Угу.` after substance may be stripped by disfluency at light and above

#### Scenario: Echo invites
- **WHEN** the text is `Ну давай. Давай, давай. Ну, пример.`
- **THEN** ADR 0014 assigns the allowlisted collapse to disfluency at light and above, and general dedup such as `Это баг. Баг.` stays

#### Scenario: Disfluency filler dictionaries
- **WHEN** ADR 0014 lists `ru` fillers `э`, `ээ`, `эээ`, `эм`, `мм`, `ммм`, `ну`, `вот`, `типа`, `как бы`, and a future `en` list `uh`, `um`, `erm`, `like`, `you know`
- **THEN** those lists are disfluency dictionaries, not the ASR-mistake dictionary

#### Scenario: Disfluency report shape
- **WHEN** ADR 0014 shows an optional report
- **THEN** its keys are `orphan_letters_removed`, `fillers_removed`, `stutters_collapsed`, `false_starts_removed`, and `preserved_uncertain`, which is not `vd-fix-asr --report`

### Requirement: Future analyzers stay deterministic
`vd-fix-asr` SHALL keep any later confidence, lattice, language-model scoring, or local neural corrector as a pluggable verification of deterministic fixes, not as a default rewriter.

#### Scenario: Default remains non-generative
- **WHEN** a future analyzer is absent
- **THEN** the default path is still the six local stages with no LLM paraphrase
