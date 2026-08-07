# ADR 0021 — Named Contexts: Reusable Dictionary/Materials Bundles

**Status:** Proposed — planning only, no implementation.
**Type:** ADR
**Date:** 2026-08-07

**Related:**

- [ADR 0010 — vd-fix-asr Local Transcript Cleanup](0010-vd-fix-asr-local-transcript-cleanup.md) (`--dictionary`, `.voxdecoder/asr-dictionary.yml` project layer)
- [ADR 0011 — Conservative AI Transcript Cleanup in Skills](0011-conservative-ai-transcript-cleanup-in-skills.md) (`--terms` glossary scope discipline: proper nouns only)
- [ADR 0017 — Job-Scoped Workspaces and Interactive Local Run](0017-job-scoped-workspaces-and-interactive-local-run.md) (`resolve_context_dir()` — see Naming below)
- [ADR 0018 — vd-audio Unified Runtime Entrypoint](0018-vd-audio-unified-runtime-entrypoint.md) (`--docs` flag, interactive wizard)
- [ADR 0020 — Tiered Local Cleanup](0020-local-ai-transcript-cleanup-pass.md) (Hunspell dictionaries now runtime-loaded from `.voxdecoder/dictionaries/`, gitignored — the direct trigger for this ADR)

---

## Motivation

This session accumulated six terminology glossaries (`it.yaml`, `frontend.yaml`, `backend.yaml`, `devops.yaml`, `ml.yaml`, `coaching-ru.yaml`) plus two Hunspell wordform dictionaries (`ru_RU`, `en_US`) under `.voxdecoder/dictionaries/`. All of it is gitignored by design — external, licensed, or per-user data, not repo content (ADR 0020 already moved the Hunspell pair off `include_str!` for the same reason).

Two problems with dumping everything in one flat directory:

1. **No selection.** Every dictionary that exists gets loaded (or is eligible to be loaded) on every run, with no way to say "this session is a coaching call, don't pull in `devops.yaml`'s vocabulary" — irrelevant domain vocabulary is exactly the false-positive-rewrite risk ADR 0011's "proper nouns only, never guess" rule already exists to avoid; unrelated glossaries loaded together raise collision odds even when each individually is clean.
2. **No reuse across processing.** A user working a series of coaching calls, or a team's recurring engineering standup, wants to pick the same bundle of dictionaries + reference docs every time without re-specifying file paths.

## Naming collision (must resolve first)

The word "context" is already in use, twice, with different meanings:

- `vd-fix-asr --context` (repeatable path flag, `AsrLoadOptions.context_paths`, `src/cli/fix/vd-fix-asr/src/asr/config.rs:12`) — feeds `load_materials()` (`src/cli/fix/vd-fix-asr/src/context/materials.rs`), the *fuzzy Stage-6 vocabulary* layer. This is a low-level, unnamed, per-invocation path list.
- `vd-meeting`'s `resolve_context_dir()` (`src/cli/process/vd-meeting/src/paths.rs:23-46`) — auto-detects a literal sibling folder named `context/`. Unrelated mechanism, unrelated meaning.
- `SpanContext` (`src/cli/fix/vd-fix-asr/src/context/neighbors.rs`) — per-span neighbor window during cleanup. Unrelated to both of the above; already a naming overload internal to vd-fix-asr's own `context/` module.

**Decision:** reserve the bare word "Context" (capital C, as a noun) for the new named/taggable bundle concept defined by this ADR. To make room:

- `vd-fix-asr --context` is renamed to `--materials` (its actual meaning — matches `context/materials.rs`'s own name). Old flag kept as a deprecated hidden alias for one release cycle, emits a one-line stderr warning, then removed.
- `vd-meeting`'s `resolve_context_dir()` / literal `context/` folder convention is untouched — different mechanism, different code path, and disambiguated in prose by always saying "the `context/` folder" (lowercase, folder-shaped) rather than bare "context."
- `SpanContext` is untouched — internal, never user-facing.

## Decision

### What a Context is

A **Context** is a named, case-insensitive tag pointing at a directory of ingested materials:

```
.voxdecoder/contexts/<slug>/
  manifest.yml          # name, description, tags, created/updated timestamps
  terms.yml             # merged vd-fix-terms glossary (if any *.yaml term files were added)
  dictionaries/          # Hunspell .aff/.dic pairs, copied as-is
  materials/              # vd-assets ConvertResult output: markdown_dir + text_sources for fuzzy Stage-6 vocabulary
  raw/                    # original ingested files, untouched, for re-conversion / audit
```

`<slug>` = the context name, lowercased, non-alphanumeric runs collapsed to `-` (so `"IT Backend"` and `"it-backend"` name the same Context — case-insensitivity is a hard requirement per the request that spawned this ADR).

`manifest.yml` is where "extra info attached to a context" (per the request) lives — freeform at first:

```yaml
name: coaching
description: Psychology/coaching session vocabulary
tags: [ru, coaching]
created: 2026-08-07T00:00:00Z
```

This directory layout lives under the same `.voxdecoder/` root that already holds `dictionaries/` and (per ADR 0010) `asr-dictionary.yml` — it does not invent a new root, and it is gitignored for the same reason those are (external/generated content, not repo source).

### CLI: `vdctl context add|remove|list`

Modeled directly on `vdctl`'s existing `Assets{ action: AssetsAction }` nested-subcommand pattern (`src/cli/manage/vdctl/src/cli/mod.rs:44-115`, `src/cli/manage/vdctl/src/assets/mod.rs`) — new `Context{ action: ContextAction }` variant, new `src/cli/manage/vdctl/src/context/mod.rs` module.

```
vdctl context add <name> <file>...     # ingest files into a (new or existing) context
vdctl context remove <name>            # delete a context (confirm unless --yes)
vdctl context list                     # name, tags, file count, size, updated — table output
vdctl context show <name>              # manifest + file listing detail
```

`add` ingestion rules:

- `.yaml`/`.yml` matching the `vd-fix-terms` `TermEntry` schema → copied into `terms.yml` (merged if the context already has one — same last-wins semantics `vd-fix-terms` already uses for repeated `--terms`).
- `.aff`+`.dic` pairs → copied into `dictionaries/<lang>.{aff,dic}` as-is (already the target format, no conversion).
- Anything else (docx/pdf/xlsx/plain text/markdown/etc.) → routed through `vd_assets::convert::run()` (`src/cli/process/vd-assets/src/convert/mod.rs:54`), same pipeline `vd-assets` already exposes for office-file ingestion; output lands in `materials/`. Unsupported formats (**`.pptx` is a known current gap** — vd-assets has no extractor for it yet) error with an actionable message rather than silently skipping.
- Original file is always preserved in `raw/` regardless of path taken, so re-running conversion after a `vd-assets` extractor improves doesn't require re-supplying the source.

### `vd-audio --context <name>` (repeatable)

No such flag exists today (confirmed: `src/cli/process/vd-audio/src/cli/mod.rs:6-85` has no `--context`). Add it as repeatable — multiple Contexts can be combined for one run, unioned in the order given (later wins on key collision, consistent with every other last-wins merge rule already in this codebase). Each resolves to the same `--terms` / `--materials` / `--dictionary` paths a manual invocation would pass, just pre-bundled and named.

`--docs` (existing, "Context materials (docs folder or file)" per its own doc comment) stays as the ad hoc, unnamed, one-off equivalent — not persisted, not reusable. `--context` and `--docs` are both allowed on the same invocation and simply add to the same combined materials set; no precedence conflict because there's no overlapping identity between a path and a name.

### Skill / wizard integration

`vd-audio`'s interactive wizard (ADR 0018) gets a new step after its existing prompts: *"Use a context? [Skip / Use default / Choose...]"*

- **Skip** — no context, current behavior, unchanged default.
- **Use default** — a designated default Context (mechanism TBD: likely a `default: true` field in one context's `manifest.yml`, or a `.voxdecoder/contexts/.default` pointer file — open question, not decided here).
- **Choose...** — lists `vdctl context list` output via `vd_cli::choose` (the same arrow-key select primitive already shipped this session for the accept/edit/drop prompt), multi-select if more than one Context should stack.

`vd-meeting`'s wizard gets the same step for consistency, since it shares the materials/terms pipeline downstream — not explicitly requested but a direct consequence of not wanting two different context-selection UIs in sibling tools.

### Delivery path: `vdctl` → `vd-context` service, or direct file writes?

Open question, not resolved here. Two shapes considered:

1. **Direct**: `vdctl context add` writes straight to `.voxdecoder/contexts/<slug>/` on the local filesystem, no daemon involved — matches how `--terms`/`--dictionary` work today (plain files, no service).
2. **Through `vd-srv`**: a new `vd-context` capability/module on the existing local daemon (`vd-srv`), so remote/MCP-driven context management is possible the same way job submission already is.

**Leaning direct (1)** for the first cut — it's strictly simpler, matches every other dictionary/materials mechanism in the codebase today (all plain files, no daemon round-trip), and a service wrapper can be added later without changing the on-disk format if MCP-driven context management turns out to be wanted. Not committing to this in the Decision section above because it wasn't explicitly settled in the request that spawned this ADR.

## Non-goals (this pass)

- Do not implement anything yet — this ADR is planning only, matching how ADR 0020 shipped (drafted first, Tier 0 implemented later on explicit go-ahead).
- Do not decide the "default context" mechanism — flagged as an open question above.
- Do not extend `vd-assets` to support `.pptx` — out of scope, just noted as a pre-existing gap this feature will surface.
- Do not fix `vd-fix-terms`'s stale doc comment claiming automatic "nearest `.voxdecoder`" discovery (`src/cli/fix/vd-fix-terms/src/cli/mod.rs:70`) that was never implemented — this ADR's Context resolution supersedes the need for that specific behavior, but the stale doc comment itself is a separate, tiny cleanup.

## Consequences

- `vd-fix-asr --context` → `--materials` rename touches every call site that passes it (the plan/job builder in `vd-pipeline`, any skill/doc referencing `--context`) — a real, if mechanical, migration once implemented.
- Contexts, like the dictionaries that motivated this ADR, are gitignored — a fresh clone or CI environment has none. Every consumer (Stage 4 dedupe, `--terms` glossary lookups, wizard's "Choose..." list) must already degrade gracefully on empty/missing, not error — `.voxdecoder/dictionaries/`'s runtime-load-with-graceful-miss behavior (ADR 0020) is the precedent to follow, not the old embedded-at-compile-time approach.
- `vdctl context list` with zero contexts should render as an empty, non-error table/list — the wizard's "Choose..." branch needs a sensible fallback (e.g. falls back to offering "Skip" only) when there's nothing to choose from.
