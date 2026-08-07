# ADR 0013 — Local Linguistic Infrastructure (`vd-text`)

**Status:** Accepted / Implemented — shared `vd-text` crate + optional `vd-text-py` sidecar shipped; see Decision for scope and deferred follow-ups  
**Type:** ADR / architectural RFC  
**Date:** 2026-08-03  
**Updated:** 2026-08-07

**Related:**

- [`vd-text`](../../src/crates/vd-text/) · [`vd-text-py`](../../src/python/vd-text-py/)
- [`vd-fix-asr`](../../src/cli/fix/vd-fix-asr/) · [ADR 0010](0010-vd-fix-asr-local-transcript-cleanup.md)
- [`vd-fix-disfluency`](../../src/cli/fix/vd-fix-disfluency/) · [`vd-fix-overlap`](../../src/cli/fix/vd-fix-overlap/) · [ADR 0012](0012-local-cleanup-disfluency-and-overlap.md)
- [`vd-fix-terms`](../../src/cli/fix/vd-fix-terms/)
- [`vd-fix-layout`](../../src/cli/fix/vd-fix-layout/)
- [`vd-pipeline`](../../src/cli/process/vd-pipeline/)

---

## Motivation

The majority of transcript quality issues do not require LLMs. They originate from ASR artifacts, spontaneous speech, duplicated text, formatting inconsistencies, and terminology normalization — all solvable deterministically using mature NLP libraries plus VoxDecoder-specific rules.

Rather than embedding NLP logic inside every `vd-fix-*` binary, this ADR proposes a shared linguistic infrastructure crate.

## Goals

- Maximize transcript quality without LLMs.
- Keep every `vd-fix-*` focused on a single responsibility.
- Reuse NLP components across capabilities.
- Make language-specific rules configurable.
- Support future language packs.

---

## Resolved: Natasha/razdel path

**`Natasha` and `razdel` are Python packages, not Rust crates.** This entire repository is a Rust Cargo workspace. Three paths were considered (subprocess/FFI bridge, Rust-native substitutes, narrowing scope to Rust-only pieces) — **the subprocess bridge is chosen and built.**

### Why subprocess, not `pyo3`

`pyo3` embeds a Python interpreter *inside* the Rust process (same address space, GIL, shared crash domain — a segfault or unhandled Python exception in Natasha can take the whole `vd-fix-*` binary down with it). A subprocess bridge keeps the exact same isolation model this repo already uses everywhere else: `vd-pipeline` and every `vd-fix-*`/`vd-meeting` capability already talks to *other* `vd-*` binaries as child processes over argv + files (see `vd-pipeline/src/exec/subprocess.rs`). A Python sidecar is architecturally the same shape — one more kind of child process — rather than a new, heavier-weight integration model. It's also far easier to make optional: a `vd-fix-*` binary can detect the Python sidecar is missing and fall back to its existing pure-Rust rules, whereas an embedded interpreter is compiled in either way.

### Sidecar design (shipped)

```text
vd-text (Rust)                      vd-text-py (Python sidecar)
  ├─ linguistics::{Tokenizer,  ───►    natasha + razdel
  │  SentenceSplitter, Morphology}      CLI: -i/-o/-op → JSON file
  │  spawns `vd-text-py` via argv
  │  + temp files (same shape as
  │  other vd-* children)
  └─ Err(SidecarUnavailable) if
     missing Python / packages /
     binary — callers must degrade,
     never hard-fail default path
```

- **Component:** [`src/python/vd-text-py/`](../../src/python/vd-text-py/) — Python package pinning `natasha` + `razdel`, ops `tokenize` / `sentence_split` / `morph`.
- **Rust adapters:** [`vd_text::linguistics`](../../src/crates/vd-text/src/linguistics.rs).
- **IPC choice:** file + argv (matches existing `vd-*` subprocess convention). Original sketch proposed long-lived NDJSON over stdin/stdout to amortize Natasha model load; that remains a **performance follow-up**, not a blocker — current spawn-per-call is correct functionally and optional.
- **Packaging:** system Python + `pip install -e src/python/vd-text-py` (or a project venv). No bundled interpreter.
- **Never a hard requirement for the default path:** `vd-fix-asr` Stages 1–6 (ADR 0010) stay pure-Rust. Any future stage that wants Natasha must skip that enhancement when the sidecar is absent.

### Rust-native pieces (no Python)

Aho-Corasick terminology matching and Levenshtein/RapidFuzz-class similarity are native Rust (`aho-corasick`, `strsim`) — no subprocess, land independently of the sidecar.

---

## Shared crate

```text
src/crates/vd-text/
```

`vd-text` provides reusable linguistic primitives. It contains no CLI and no transcript-cleanup *policy* — capabilities own policy; this crate owns primitives.

### Responsibilities

**Owns:** tokenization / sentence / morph adapters (via sidecar), similarity utilities, terminology matching, declarative rule loading, language-pack data shapes, shared disfluency heuristics (glued onset, etc.).

**Never owns:** end-to-end transcript cleanup pipelines, layout policy, terminology *product* policy, diarization, meeting assembly. TimeMap stays in [`vd-artifact`](../../src/crates/vd-artifact/) (not duplicated here).

### Architecture

```text
                vd-text
         ┌────────┼────────┐
         │        │        │
   Linguistics  Rules   Similarity
         │        │        │
         └────────┼────────┘
                   │
       vd-fix-* capabilities
```

### Modules (shipped)

| Module | Role |
|---|---|
| `similarity` | `edit_distance`, `similarity_ratio`, `asr_near_duplicate_ratio` (`strsim`) |
| `term_matcher` | Aho-Corasick `variant → canonical` |
| `linguistics` | Sidecar adapters (`Tokenizer`, `SentenceSplitter`, `Morphology`) |
| `rule_engine` | YAML rule load / confidence filter (see Decision §3) |
| `language_packs` | Language-specific rule/data hooks |
| `disfluency` | Shared heuristics (e.g. glued-onset) usable by `vd-fix-disfluency` |

---

## External components

| Component | Responsibilities | Used by | Availability |
|---|---|---|---|
| **Natasha** | tokenization, morphology, POS | layout / future asr enhancements | Python — via `vd-text-py` |
| **razdel** | sentence + token boundaries | layout / future asr enhancements | Python — via `vd-text-py` |
| **Aho-Corasick** | canonical names, tech vocabulary | `vd-fix-terms`, `vd-fix-asr` | Native Rust (`aho-corasick`) |
| **RapidFuzz / Levenshtein** | overlap / near-duplicate speech | `vd-fix-overlap`, meeting merge | Native Rust (`strsim` via `vd_text::similarity`) |

---

## Rule Engine vs ADR 0010 Stage/Rule

**Decision: coexist — do not migrate `vd-fix-asr` onto YAML.**

- **ADR 0010** owns the shipping, fixed-order Stage/Rule pipeline inside `vd-fix-asr` (Rust-code rules, confidence Certain/Likely/Unsafe). That model stays the source of truth for fix-asr.
- **`vd-text::RuleEngine`** loads declarative YAML rules (language packs / shared fillers) for capabilities that want data-driven lists. It does **not** replace ADR 0010 stages. Full `apply()` semantics and adoption by `vd-fix-disfluency` / layout remain incremental follow-ups; load + confidence filter already exist.

Forcing a rewrite of shipping fix-asr onto YAML would risk regressions for little gain. Two engines are acceptable when boundaries are clear: **pipeline composition in the capability, shared primitives / pack data in `vd-text`.**

## Language packs

```text
builtin → ru → en → future languages
```

YAML packs live under [`src/crates/vd-text/language_packs/`](../../src/crates/vd-text/language_packs/). Wiring every pack through `include_str!` into all `vd-fix-*` binaries is incremental — structure is in place.

## Capability integration

| Capability | Purpose | Uses today | Never |
|---|---|---|---|
| `vd-fix-asr` | Repair deterministic ASR artifacts | `vd_text::similarity` (fuzzy dict) | Rewrites meaning |
| `vd-fix-disfluency` | Remove speech disfluencies | Shared glued-onset from `vd_text::disfluency` | Removes meaningful discourse markers |
| `vd-fix-terms` | Normalize terminology | Own lexicon today; `TermMatcher` available for multi-word | Guesses |
| `vd-fix-layout` | Readable paragraphs | Own sentence split today; sidecar available | Anything beyond layout |
| `vd-fix-overlap` | Cross-speaker duplicate speech | `vd_text::similarity::asr_near_duplicate_ratio` | Removes unique speech |

`vd-fix-disfluency` modes: `off | light | normal | aggressive` — same shape as ADR 0012.

## Pipeline

```text
ASR → vd-fix-asr → vd-fix-disfluency → vd-fix-layout → vd-fix-terms → vd-fix-overlap (meeting only) → postprocess
```

Meeting pipelines insert `vd-fix-overlap` after merge; single-speaker pipelines skip it. Consistent with ADR 0012 / ADR 0010 ordering.

## Success criteria

| Criterion | Status |
|---|---|
| Shared `src/crates/vd-text` | Done |
| Centralize similarity / term matching | Done (callers partially migrated) |
| Natasha/razdel via optional sidecar | Done (`vd-text-py` + `linguistics`) |
| Aho-Corasick terminology matching | Done (`term_matcher`) |
| RapidFuzz-class overlap similarity | Done (`similarity`) |
| Declarative Rule Engine (load) | Done; `apply` + pack wiring follow-up |
| Keep `vd-fix-*` single-responsibility | Done |
| Default path works without Python | Done |

---

## Decision

**Accepted / Implemented** (with explicit follow-ups).

1. **`src/crates/vd-text` is the shared linguistic crate.** Shipped modules: `similarity`, `term_matcher`, `linguistics`, `rule_engine` (load), `language_packs`, `disfluency`. No CLI, no cleanup policy.
2. **Natasha/razdel: subprocess sidecar, optional.** [`vd-text-py`](../../src/python/vd-text-py/) + Rust `linguistics` adapters. File/argv IPC (repo-native). Not a hard dependency for ADR 0010 fix-asr. Long-lived NDJSON stdin/stdout is a performance optimization for later, not a correctness requirement.
3. **Rule engines coexist.** ADR 0010 Stage/Rule remains fix-asr’s pipeline. `vd-text::RuleEngine` is for declarative / language-pack rules elsewhere — no forced migration of shipping asr stages onto YAML.
4. **Caller migration (done / remaining):**
   - **Done:** `vd-fix-asr` fuzzy distance → `vd_text::similarity`; `vd-fix-overlap` near-duplicate → `asr_near_duplicate_ratio`; meeting merge / split use shared similarity; disfluency glued-onset uses `vd_text::disfluency`.
   - **Follow-up (non-blocking):** adopt `TermMatcher` in `vd-fix-terms` for multi-word terms; optional razdel sentence split in `vd-fix-layout` when sidecar present; deepen disfluency reuse of shared detectors; RuleEngine `apply` + load YAML packs by default.
5. **Out of scope for this ADR:** TimeMap helpers (stay in `vd-artifact`); LLM cleanup ([ADR 0020](0020-local-ai-transcript-cleanup-pass.md)); bundling a Python interpreter in release artifacts.

This ADR is **closed**. Remaining bullets in §4 are ordinary product/engineering follow-ups, not open architectural questions.
