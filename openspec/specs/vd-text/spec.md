# vd-text

## Purpose

`vd-text` is the shared local linguistic library for `vd-fix-*` binaries. It has no CLI and no transcript-cleanup policy. README status: implemented (optional Python sidecar for Natasha/razdel). The shared crate and optional sidecar are implemented. The default audio order this spec quotes is `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`. Disfluency is in the default job. `fix-overlap` runs after `meeting-merge`, and only when there are at least two text branches.

Sources: `src/crates/vd-text/README.md`, `docs/adr/0013-local-linguistic-infrastructure.md`.

## Requirements

### Requirement: Library role
`vd-text` SHALL provide reusable linguistic primitives and contain no CLI, no end-to-end cleanup pipeline, and no layout, terminology, diarization, or meeting-assembly policy.

#### Scenario: Same shape as other shared crates
- **WHEN** a fix binary needs a primitive
- **THEN** it calls this library the way it calls `vd-artifact`, `vd-output`, or `vd-progress`

#### Scenario: TimeMap stays out
- **WHEN** timing structure is needed
- **THEN** TimeMap remains in `vd-artifact` and is not duplicated here

### Requirement: Shipped modules
`vd-text` SHALL ship `similarity`, `term_matcher`, `linguistics`, `rule_engine` (load and confidence filter), `language_packs`, and `disfluency`.

#### Scenario: Similarity
- **WHEN** callers need edit distance
- **THEN** `similarity` provides `edit_distance`, `similarity_ratio`, and `asr_near_duplicate_ratio` via `strsim`

#### Scenario: Term matcher
- **WHEN** callers match variants to canonical forms
- **THEN** `term_matcher` provides Aho-Corasick matching, including an ASCII case-insensitive constructor

#### Scenario: Linguistics adapters
- **WHEN** callers need tokenize, sentence split, or morph
- **THEN** `linguistics` adapts the optional `vd-text-py` sidecar

#### Scenario: Disfluency heuristics
- **WHEN** `vd-fix-disfluency` needs glued-onset detection
- **THEN** it can use `vd-text` disfluency heuristics

#### Scenario: Rule engine does not replace ASR stages
- **WHEN** declarative YAML rules are loaded
- **THEN** `rule_engine` filters by confidence and does not replace ADR 0010's Rust Stage/Rule pipeline inside `vd-fix-asr`

### Requirement: Optional Python sidecar
`vd-text` SHALL spawn `vd-text-py` as a child process for Natasha and razdel, and return `SidecarUnavailable` when Python, packages, or the binary are missing so callers skip that enhancement instead of failing the default path.

#### Scenario: Why not an embedded interpreter
- **WHEN** an integration model is chosen
- **THEN** the sidecar is a subprocess with argv and temp files, not `pyo3` inside the fix binary

#### Scenario: Operations
- **WHEN** the sidecar runs
- **THEN** its operations are `tokenize`, `sentence_split`, and `morph`, with CLI `-i` / `-o` / `-op` and JSON files

#### Scenario: Current IPC
- **WHEN** Rust calls the sidecar
- **THEN** the shipped IPC is file plus argv, and long-lived NDJSON over stdin/stdout remains a performance follow-up

#### Scenario: Packaging
- **WHEN** the sidecar is installed
- **THEN** it is system Python plus `pip install -e src/python/vd-text-py` or a project venv, `PATH` resolves `vd-text-py`, and no interpreter is bundled in release artifacts

#### Scenario: ASR default path
- **WHEN** `vd-fix-asr` runs stages 1–6
- **THEN** those stages stay pure Rust and never require Python

### Requirement: Native components
`vd-text` SHALL keep Aho-Corasick terminology matching and Levenshtein-class similarity in Rust, independent of the sidecar.

#### Scenario: External component rows
- **WHEN** a component is selected
- **THEN** Natasha (tokenization, morphology, POS) and razdel (sentence and token boundaries) are Python via `vd-text-py` for layout or future ASR enhancements; Aho-Corasick is native for `vd-fix-terms` and `vd-fix-asr`; RapidFuzz-class similarity is native `strsim` for `vd-fix-overlap` and meeting merge

### Requirement: Language packs
`vd-text` SHALL keep language-pack data in the order builtin, then `ru`, then `en`, then future languages, as YAML under `src/crates/vd-text/language_packs/`.

#### Scenario: Wiring is incremental
- **WHEN** packs exist on disk
- **THEN** compiling every pack into every `vd-fix-*` binary with `include_str!` is not required yet

### Requirement: Capability use today
`vd-text` SHALL be used as primitives only: ASR fuzzy distance, overlap near-duplicate ratio, disfluency glued-onset, and meeting-split similarity, without taking over those capabilities' policies.

#### Scenario: ASR
- **WHEN** `vd-fix-asr` fuzzy-matches a dictionary
- **THEN** it may call `vd_text::similarity`, and rewriting meaning stays the capability's forbidden job, not this crate's policy

#### Scenario: Disfluency
- **WHEN** `vd-fix-disfluency` collapses a glued onset
- **THEN** it may call `vd_text::disfluency`, and removing meaningful discourse markers stays forbidden for that capability

#### Scenario: Terms
- **WHEN** `vd-fix-terms` normalizes terminology
- **THEN** it keeps its own lexicon today, `TermMatcher` is available for multi-word terms, and guessing stays outside this crate

#### Scenario: Layout
- **WHEN** `vd-fix-layout` splits sentences
- **THEN** it keeps its own splitter today, the sidecar is available, and changes beyond layout stay outside this crate

#### Scenario: Overlap
- **WHEN** `vd-fix-overlap` scores near-duplicate speech
- **THEN** it may call `asr_near_duplicate_ratio`, and removing unique speech stays forbidden for that capability

#### Scenario: Meeting split
- **WHEN** `vd-pipeline` splits a meeting
- **THEN** it may call `similarity_ratio`

### Requirement: Caller follow-ups
`vd-text` SHALL treat TermMatcher adoption in `vd-fix-terms`, optional razdel sentence splits in `vd-fix-layout`, deeper disfluency reuse, and RuleEngine `apply` plus default YAML pack loading as non-blocking follow-ups.

#### Scenario: Already done
- **WHEN** migration status is read
- **THEN** ASR fuzzy distance, overlap near-duplicate ratio, meeting merge and split similarity, and disfluency glued-onset are done

#### Scenario: Apply is not shipped as the ASR pipeline
- **WHEN** `rule_engine` `apply()` semantics are described
- **THEN** full apply and adoption by disfluency or layout remain incremental, while load and confidence filter already exist

### Requirement: Default cleanup order
The default audio order MUST be `fix-casing`, then `fix-asr`, then `fix-disfluency`, then `fix-terms`, then `fix-layout`. Disfluency is in the default job. `fix-overlap` MUST run after `meeting-merge`, and only when there are at least two text branches.

#### Scenario: Default audio job
- **WHEN** the default audio job is built
- **THEN** the fix order is `fix-casing`, `fix-asr`, `fix-disfluency`, `fix-terms`, `fix-layout`

#### Scenario: Overlap after merge
- **WHEN** a meeting plan has at least two text branches
- **THEN** `fix-overlap` runs after `meeting-merge`

#### Scenario: Overlap omitted
- **WHEN** a meeting plan has fewer than two text branches
- **THEN** `fix-overlap` is not inserted

### Requirement: Disfluency mode shape
`vd-text` SHALL leave disfluency policy modes as `off`, `light`, `normal`, and `aggressive`, the same shape as ADR 0012, owned by `vd-fix-disfluency`.

#### Scenario: Not a second mode CLI
- **WHEN** a caller looks for mode flags on this crate
- **THEN** this crate has no CLI

### Requirement: Success criteria
`vd-text` SHALL count the shared crate, centralized similarity and term matching, the optional sidecar, Aho-Corasick, RapidFuzz-class similarity, declarative rule load, single-responsibility fix binaries, and a Python-free default path as done.

#### Scenario: Partial caller migration
- **WHEN** success says similarity and term matching are centralized
- **THEN** that item is done with callers only partially migrated

#### Scenario: Rule apply still open as follow-up
- **WHEN** the declarative rule engine criterion is read
- **THEN** load is done and `apply` plus pack wiring remain follow-ups

### Requirement: Out of scope
`vd-text` SHALL leave TimeMap helpers, LLM cleanup from ADR 0020, and a bundled Python interpreter out of this crate.

#### Scenario: LLM cleanup
- **WHEN** generative cleanup is required
- **THEN** it is ADR 0020's concern, not a `vd-text` policy
