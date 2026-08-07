# vd-text

Shared local linguistic primitives for `vd-fix-*` CLIs ([ADR 0013](../../../docs/adr/0013-local-linguistic-infrastructure.md)).

**Status: Implemented** (optional Python sidecar for Natasha/razdel). No CLI, no cleanup policy — a library crate other binaries call into, same shape as `vd-artifact` / `vd-output` / `vd-progress`.

## Owns

| Module | What |
|---|---|
| **`similarity`** | `edit_distance`, `similarity_ratio`, `asr_near_duplicate_ratio` (`strsim`) |
| **`term_matcher`** | Aho-Corasick `variant → canonical` (ASCII case-insensitive ctor available) |
| **`linguistics`** | Optional `vd-text-py` adapters: tokenize / sentence_split / morph |
| **`rule_engine`** | YAML rule load + confidence filter (coexists with ADR 0010 Stage/Rule) |
| **`language_packs`** | Language-specific rule/data hooks (`language_packs/*.yaml`) |
| **`disfluency`** | Shared heuristics (e.g. glued onset) |

## Does not own

Transcript cleanup *pipelines*, layout/terminology *product* policy, diarization, meeting assembly, TimeMap (→ `vd-artifact`).

## Optional sidecar

```bash
cd src/python/vd-text-py && pip install -e .
# PATH must resolve `vd-text-py`
```

If the sidecar is missing, `linguistics::*` returns `SidecarUnavailable` — callers skip that enhancement. Default `vd-fix-asr` never requires Python.

See [`vd-text-py/README.md`](../../python/vd-text-py/README.md).

## Callers (today)

- `vd-fix-asr` — fuzzy dictionary distance via `similarity`
- `vd-fix-overlap` / meeting merge — `asr_near_duplicate_ratio`
- `vd-fix-disfluency` — glued-onset helper
- `vd-pipeline` meeting split — `similarity_ratio`

Follow-ups: `TermMatcher` in `vd-fix-terms`, optional razdel in `vd-fix-layout`, RuleEngine `apply`.

```bash
cargo test -p vd-text
```
