# ADR 0020 — Tiered Local Cleanup: Chunk Stitching, Compact Classifier, Optional Generative Polish

**Status:** Tier 0 implemented (all 4 items). Tier 1 blocked — three real model candidates researched 2026-08-07 (not from memory), none viable (unpublished weights / ONNX-only+unconfirmed Russian / 49.6GB undocumented checkpoint dump); see Decision §Tier 1 for specifics. **Tier 2 implemented** (2026-08-07): new `vd-fix-ai` crate/binary (Ollama HTTP client, ADR 0011-verbatim prompt scoped to the two Optional strategies, non-destructive `{stem}.ai-clean.{ext}` sibling output), wired as `Capability::FixAi` in `vd-pipeline` (own `llm: 1` resource claim, appended after `fix-layout` only when `AudioRequest.ai_clean`/`DefaultJobArgs.ai_clean` is explicitly set — confirmed off by default via `vdctl api plan.audio` with and without it). **Not yet wired**: `MeetingPlanRequest.ai_clean` (meeting path), MCP tool schema exposure, `vd-audio`/`vd-meeting` CLI flags — `plan.audio`/`AudioRequest` only for now. Resolved default model is `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M` (`vd-fix-ai` `DEFAULT_OLLAMA_MODEL`). The earlier `qwen2.5:3b` placeholder is not the default. Swap via `--model` / `options.model`. Meeting `plan.meeting` still has no `ai_clean` field; the audio path does. Revises an earlier draft of this ADR that centered on a single Ollama-backed 7B+ model; real transcript inspection (see Motivation) showed most visible defects don't need a generative model at all, and the architecture below reflects that.
**Type:** ADR
**Date:** 2026-08-05

**Related:**

- [`vd-gigaam`](../../src/cli/transcribe/vd-gigaam/) · [`vd-fix-casing`](../../src/cli/fix/vd-fix-casing/) · [`vd-fix-asr`](../../src/cli/fix/vd-fix-asr/) · [`vd-fix-disfluency`](../../src/cli/fix/vd-fix-disfluency/) · [`vd-fix-terms`](../../src/cli/fix/vd-fix-terms/) · [`vd-fix-layout`](../../src/cli/fix/vd-fix-layout/) · [`vd-fix-overlap`](../../src/cli/fix/vd-fix-overlap/) · [`vd-pipeline`](../../src/cli/process/vd-pipeline/) · [`vd-meeting`](../../src/cli/process/vd-meeting/)
- [ADR 0001 — Platform Refactoring Plan](0001-platform-refactoring-plan.md) (resource-pool sketch, incl. `llm`)
- [ADR 0010 — vd-fix-asr Local Transcript Cleanup](0010-vd-fix-asr-local-transcript-cleanup.md) (local-first, no-LLM philosophy; Stage 4 merge/split is currently a 2-entry placeholder table — see Tier 0)
- [ADR 0011 — Conservative AI Transcript Cleanup in Skills](0011-conservative-ai-transcript-cleanup-in-skills.md) (chat-agent-driven cleanup; Tier 2 is its automated successor for the two Optional strategies specifically)
- [ADR 0012 — fix-disfluency / fix-overlap](0012-local-cleanup-disfluency-and-overlap.md) (`vd-fix-disfluency` shipped but not wired into the default Job graph — see Tier 0)
- [ADR 0013 — Local Linguistic Infrastructure](0013-local-linguistic-infrastructure.md) (subprocess-isolation precedent; sidecar optional)

---

## Motivation

The original draft of this ADR proposed one step: route the final transcript through a local 7B+ LLM via Ollama for holistic cleanup. Before committing to that, a real transcript was inspected end-to-end — the raw GigaAM output, its 20-second-windowed segment JSON, and the current `fix-*` chain's actual output on it. That changed the picture substantially.

**Raw GigaAM segments are literally windowed on a fixed clock (0–20s, 20–40s, 40–60s, ...), decoded independently per window:**

```text
[0.0–20.0]  ...Так,.
[20.0–40.0] — Очень-очень хорошо! ...Сейчас мне надо твой
[40.0–60.0] План отчётик открыть. ...Ого Поменяется.
[60.0–80.0] С программой.. Ой, господи...
```

Sentences get sliced mid-word at every window boundary (`твой` | `План`), and because each window is decoded independently, its first word gets capitalized regardless of whether it's actually a sentence start (`План` mid-sentence, `Ого` after a period that shouldn't be there). This is the single largest source of visible garbage in the sample — and it's a **decoding/stitching defect in `vd-gigaam`**, not a text-cleanup problem at all.

The current `fix-*` chain's actual output on the same file, run today:

```text
О, ты выздоровел. Е тебя рад слышать       ← "Е" now capitalized — looks intentional, is worse
Привет, Видно, ня?                          ← space inserted, meaning still broken ("Видно меня?")
отличноно                                   ← untouched (duplicated syllable, not in any table)
Так, Хмм.\n\nУгу.                           ← fillers NOT removed, and split across paragraphs
```

Three further findings from reading the actual code, not just the docs:

- **`vd-fix-disfluency` is shipped (ADR 0012/0014) but not wired into `default_job()`'s static pipeline** — `хмм`/`угу`/`э-э` should already be gone and aren't, for a wiring reason, not a capability gap.
- **`vd-fix-asr` Stage 4 (merge/split) is a 2-entry placeholder table** (`SPLIT_TABLE`/`MERGE_TABLE` in `stages/merge_split.rs`), explicitly documented as a placeholder for a real dictionary-driven mechanism that doesn't exist yet. `отличноно` (duplicated trailing syllable) is exactly the shape Stage 4 is meant to catch and currently can't.
- **GigaAM's e2e variants already emit punctuation** (`v3_e2e_rnnt`/`v3_e2e_ctc`, per its own catalog docs) and it's not bad — it just gets corrupted at window boundaries. A generic punctuation-restoration pass would be solving a problem that's mostly already solved, if the boundaries didn't corrupt it.

**Revised defect taxonomy**, from the actual sample:

| Class | Example | What actually fixes it |
|---|---|---|
| **A. Chunk-boundary corruption** | `твой` \| `План`, `Так,.` \| `—`, `Поменяется.` \| `С программой..` | `vd-gigaam` decoding change (overlap + stitch) — not a text-cleanup step |
| **B. Duplicated trailing syllable** | `отличноно` → `отлично` | Frequency-dictionary segmentation, deterministic |
| **C. Swallowed words** | `.е тебя` (← "Очень тебя"), `,ня?` (← "меня?") | Needs the **audio** (re-ASR of the damaged span) or a generative guess — the only class where a model's judgment (not just its pattern-matching) is doing real work |
| **D. Punctuation/casing noise at boundaries** | `Так,.`, `программой..`, mid-sentence `План` capitalized | Rule-based, partially exists |
| **E. Fillers/backchannels** | `хмм угу`, `э-э` | `vd-fix-disfluency` — shipped, just not wired in |
| **F. Style polish** ("make it read more natural") | — | The one class that genuinely needs generative judgment, per ADR 0011's own Optional-strategy framing |

Given this: routing everything through a 7B model would have the model re-doing work that a boundary fix, a real dictionary, and a wiring fix already handle for free — and for the one class (C) it might actually help with, an LLM's blind guess at a swallowed word (no audio access) is exactly the kind of unconstrained hallucination this repo's `vd-fix-*` philosophy (ADR 0010: "never guesses," "no LLM") was built to avoid. This ADR replaces the single-model plan with a tiered one, generative only where nothing else can do the job, and constrained (structurally, not just by prompt) everywhere else.

---

## Decision

### Tier 0 — No model. Fix the actual majority of the visible garbage.

1. **`vd-gigaam`: overlapping windows, stitched on trim, not agreement.** ~~Decode with a 2–4s overlap between consecutive windows; where overlapping regions produce matching (or fuzzy-matching) text, merge on that agreement instead of a hard cut.~~ **Implemented differently than originally planned**: GigaAM's CTC decoder is stateless per forward pass — there's no hidden state to make the two overlapping decodes agree or disagree over, so agreement-voting doesn't apply. Instead: each chunk's core span is widened by 2s of extra audio context on each side before decoding (`chunk::CONTEXT_SAMPLES`), giving the encoder real acoustic material at the cut; the resulting words are then trimmed back to the chunk's core span by word-timestamp midpoint (`trim_words_to_core`), discarding the context-only words. Closes class A. Shipped in `vd-gigaam`'s `chunk.rs`/`model.rs`.
2. **Wire `vd-fix-disfluency` into `default_job()`'s static pipeline.** It's implemented and tested (ADR 0012/0014); it's just missing from the planner's step list. Closes class E. Scope: a planner change, not new capability work.
3. **Replace `vd-fix-asr` Stage 4's 2-entry placeholder table with real dictionary-backed segmentation.** Closes class B (`отличноно` → `отлично`) and generalizes the existing `этотоже`/`дата сет` cases instead of special-casing them: strip a candidate repeated trailing syllable (or split/merge a candidate boundary) and accept the result only if it's a known Russian wordform.

   **Dictionary format decision:** a Hunspell-format dictionary (lemma list + declarative affix rules — the same format LibreOffice/Firefox spellcheckers ship for `ru_RU`, decades-mature, freely licensed), consumed via a pure-Rust Hunspell-compatible checker crate (believed to be `zspell` — **name unverified from memory, confirm it exists and is maintained on crates.io before implementation**), not:
   - a raw flat wordform list (same eventual coverage, but no existing lookup-structure crate to lean on — we'd be building an FST/perfect-hash lookup engine ourselves for no benefit over a maintained one), or
   - lemma + a real morphological analyzer (pymorphy/Natasha-class) — available optionally via ADR 0013's `vd-text-py` sidecar, but pulling that into Stage 4's word-validity check as a hard dependency would break ADR 0010's "fully local, deterministic, single static binary" guarantee for a comparatively small piece of functionality.

   Affix rules generate the full wordform surface from a compact lemma list at lookup time — smaller bundled asset than a pre-expanded wordform list, same coverage. Ships as a downloadable/bundled data asset via the same "install / catalog / manifests / cache" pattern already named (not yet built) in `vd-fix-asr`'s own `STRUCTURE.md` for exactly this kind of payload, matching `vd-diarize`'s existing model-asset pattern.

   **Frequency data is a separate, optional, secondary layer** — a much smaller wordform-frequency list (top tens/hundreds of thousands of forms by corpus frequency) to disambiguate borderline cases (technically-valid-but-vanishingly-rare forms) — layered on top of the Hunspell validity check, not a blocking requirement for Stage 4's core "is this a real word" test.
4. **Extend existing punctuation/casing rules for the boundary-adjacent noise class D** that Tier 0's boundary fix (#1) doesn't already eliminate (e.g. stray `..` from two adjacent sentence-enders, a leftover capital where #1's stitch didn't fully resolve it).

None of Tier 0 touches wording or needs a model. All of it is deterministic, testable, and fits squarely inside the existing ADR 0010 "no LLM" commitment — it's closing gaps in that plan, not deviating from it.

### Tier 1 — Compact classifier, deterministic output, no generative model.

For whatever presentation-level noise survives Tier 0 (punctuation restoration, casing, sentence-boundary detection at a level frequency-rule-tables can't reach), use a **small local token-classification (seq-labeling) model** — the "ML later" half of `vd-fix-casing`'s own documented contract (its README already states: *"Backend (rules today; ML later) stays private,"* and its **core rule is structural**: *"Never changes words. Rewrites only presentation."*).

This matters architecturally, not just as a phrasing choice: a token-classification model's output space is a fixed label set (punctuation mark / casing tag per token boundary) — it is **structurally incapable of rewriting a word**, unlike a generative model whose output space is "any token sequence." Paired with deterministic decoding (argmax over labels, no sampling), the result stays byte-reproducible given the same input and model version, same guarantee every other `fix-*` stage already gives. This is not a generative-model-with-a-tight-leash; it's a different, more constrained class of model, chosen specifically because it can't do the thing this repo's whole `vd-fix-*` design has been avoiding.

- **Runtime: `candle`, already a workspace dependency** (`vd-gigaam`'s `Cargo.toml`, with a `metal` feature already wired for Apple Silicon). A BERT-class encoder for token classification runs on the same runtime already in the tree — no ONNX Runtime, no Python, no Ollama, no new inference stack to integrate.
- Lives inside `vd-fix-casing` (or a sibling stage on the same `fix-*` contract) — the capability boundary doesn't change, only what's inside "rules today; ML later" does.
- **Model identity: researched, no viable candidate found yet (2026-08-07).** Three real candidates were checked, not from memory:
  - `kotikkonstantin/ru-autopunctuation` (RU, punctuation+casing, DeepPavlov `rubert-base-cased-sentence` backbone) — architecture matches this tier exactly, but **no published weights on HF**; 14 commits, no maintenance signal. Nothing to download.
  - `1-800-BAD-CODE/punct_cap_seg_47_language` (punctuation+casing+segmentation, 47 languages) — **ONNX-only** (no safetensors), Russian's presence among the 47 languages is **not confirmed** in the model card, and the author's own README calls the results "could be better" and points to newer alternatives.
  - `MTS-AI-SearchSkill/ru-punctuation-capitalization-checkpoints` (real repo name — search engines index it under a different, non-existent slug) — turned out to be a **49.6GB raw training-checkpoint dump** (many snapshots of `rubert-base-cased-conversational`, not one deployable model), **empty README**, mismatched pipeline tag (`text2text-generation` for what's actually token classification), 0 likes. Not usable as a dependency.
  - **Conclusion: Tier 1 stays unimplemented.** No safetensors-format, Russian-verified, appropriately-sized (hundreds of MB, not tens of GB), documented candidate exists today. Revisit by re-checking these three (maintenance/publication status changes) or searching again — don't re-derive this list from memory, it's already been done once.

### Tier 2 — Optional generative pass, narrowly scoped, off by default.

Reserved for exactly the two things Tier 0/1 structurally cannot do:

- **Class F** — ADR 0011's Optional strategies ("make spoken language more natural," "remove filler words" beyond what deterministic disfluency rules already catch) — genuinely need generative judgment, and ADR 0011 already scoped these as opt-in / user-consented.
- **Class C** (swallowed words) — *only* if implemented as constrained re-ASR of the damaged audio span (the model gets the actual audio, not just a blind guess at missing text from context alone). A pure text-only LLM guess at what a swallowed word "should" have been has no grounding and is exactly the unconstrained hallucination ADR 0010 rules out; this ADR does **not** endorse that shape. Re-ASR-of-span is a real option but is its own scoped piece of future work, not decided here.

Design carried over from the original draft, still applicable to this narrower Tier 2:

- **Backend:** local, not cloud — Ollama (HTTP, `localhost:11434`) remains the pragmatic choice over building an embedded inference stack from scratch, consistent with ADR 0013's subprocess/HTTP-isolation precedent. `vd-postprocess`'s `validate_runner_type()` already recognizes `"ollama"` as a known-but-unwired type string.
- **Model size:** given the narrowed scope (style polish on already-mostly-clean text, not general-purpose holistic rewriting), a much smaller model is plausible than the original 7B+ assumption — on the order of 1.5–3B, ideally Russian-tuned (community fine-tunes such as Saiga/Vikhr, or Qwen2.5's documented multilingual coverage). **Unverified from memory** — needs a real Russian-fluency comparison before any default is picked, exactly as flagged in the original draft.
- **Own capability, own binary** (`vd-fix-ai` or similar), not folded into `vd-postprocess`'s generic runner system — same reasoning as the original draft: that system's runner types (`http`/`grpc`/`mcp`/`python`/`bash`/cloud APIs) read as a general external-processor mechanism for a different problem shape.
- **Wire contract:** same as every other `fix-*` stage (`run -i -o -q [-l lang] [--overwrite] [--model <name>]`, file-path args, `run_fix()`'s existing dispatch pattern in `vd-pipeline/src/exec/subprocess.rs` — one new `match` arm).
- **Non-destructive output:** writes a new sibling (`{stem}.ai-clean.txt` / `.ai-clean.md`), never overwrites the deterministic `.fixed`/`.md` artifacts — the only tier whose output isn't byte-reproducible, so it stays clearly separated.
- **Pipeline placement:** single audio — appended after `fix-layout` (current end of `default_job()`). Meeting — appended after the meeting graph's last step (`fix-overlap` if diarized, else `meeting-merge` directly), on the **final merged transcript**, never per-track.
- **Prompt:** ADR 0011's checklist content, scoped down to just the two Optional strategies this tier actually covers (not the three Recommended ones — those are Tier 0/1's job now). Single source of truth with ADR 0011's text, not re-authored independently.
- **Opt-in, off by default** — real wall-time/RAM cost shouldn't be paid unknowingly, same reasoning as this repo's other default-to-cheaper choices (1× speed default, `overwrite: false` default).
- **Resourcing:** `Step.resources` requests `llm: 1`, claiming the pool ADR 0001 already sketched (`resources: { llm: 1, ... }`) and nothing has used yet.

**Default model — resolved 2026-08-07, live-tested, not from memory:**

- **Default: `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`** (~4.9GB). Trained from scratch by Yandex (not a fine-tune), 8B, plain `llama` architecture — pulled and ran cleanly via Ollama on the dev machine (Apple M1, 16GB), ~12s for a short style-polish prompt, correct Russian output preserving meaning. License: non-exclusive, worldwide, free for research/non-commercial/**commercial** use, with a 10M-output-tokens/month threshold that triggers a 30-day negotiation window with Yandex (`cloud-sales@yandex-team.ru`) before auto-termination — generous for this project's expected volume, but not an unconditional-commercial grant; document this constraint wherever the model choice is surfaced to downstream server operators.
- **Rejected: `ai-sage/GigaChat3-10B-A1.8B-GGUF`** (Sber, MIT license, no usage cap — the strongest license on paper). Live-tested (`q6_k` quant, ~8.8GB): **crashes on load** — `llama-server process no longer running: exit status 1, error: Unexpected token: - of type 24`. Root cause: GigaChat3's MoE/MLA (DeepSeek-V3-style Multi-head Latent Attention) architecture isn't correctly supported by Ollama's bundled llama.cpp yet — a community-requant repo (`ubergarm/GigaChat3-10B-A1.8B-GGUF`) tagged for `ik_llama.cpp` (a fork built specifically for better MLA support) was a warning sign confirmed correct by this crash. Re-check when Ollama/mainline llama.cpp catch up on MLA; do not re-attempt with the same quant without checking upstream support first.
- **Documented fallback (not installed by default): `hf.co/Vikhrmodels/Vikhr-Qwen-2.5-1.5B-Instruct-GGUF:Q4_K_M`** (~985MB). Real, Qwen-architecture (safe Ollama compatibility), RU-tuned. Live-tested: works, ~2s, but noticeably lower fidelity than YandexGPT on the same prompt (paraphrased and dropped a clause instead of a faithful rewrite). Intended for constrained-hardware or low-RAM deployments where the 8B default doesn't fit — install on demand (`ollama pull hf.co/Vikhrmodels/Vikhr-Qwen-2.5-1.5B-Instruct-GGUF:Q4_K_M`), not bundled or pre-pulled.
- **Future work, explicitly deferred, not started:** an init/setup wizard for deploying this project on other machines (model selection included) — flagged by the project owner as a later concern, out of scope for this ADR entry.

---

## Consequences

- **Most of the planned work has nothing to do with AI.** Tiers 0 closes the majority of visible defects in the sample transcript with zero new models — a decoding fix in `vd-gigaam`, a planner wiring fix, and a real dictionary replacing a 2-entry placeholder. This should land first and independently of Tier 1/2, since it's the highest-value, lowest-risk piece and doesn't depend on picking or validating any model.
- **Tier 1 is new territory for this repo** (first token-classification model, though on an already-vendored runtime) but stays inside ADR 0010's determinism guarantee — this isn't a departure from "no LLM," it's filling in the "ML later" half of `vd-fix-casing`'s own long-stated contract.
- **Tier 2 is substantially narrower than the original draft** — style polish (and, longer-term, span-level re-ASR) only, not general holistic cleanup, because Tier 0/1 now cover what was previously assumed to need a generative pass. Supersedes ADR 0011's manual chat-driven flow only for the strategies Tier 2 actually automates (the two Optional ones); the three Recommended strategies move to Tier 0/1 instead of Tier 2, which ADR 0011 didn't anticipate.
- **Stage 4's dictionary format is decided (Hunspell `ru_RU` via a pure-Rust checker crate); the Tier 1 model is not.** Both still need a real Russian-language quality check before shipping, but the dictionary's format/mechanism is no longer an open question — only the exact crate/asset source is (see below). Tier 1's model identity remains fully open — this ADR explicitly declines to pick it from memory without verification.

## Open questions (for implementation, not resolved here)

- Exact overlap window size and stitching-agreement threshold for `vd-gigaam` (Tier 0 #1).
- Confirm the Hunspell-compatible Rust crate (believed `zspell`) actually exists, is maintained, and handles Russian affix rules correctly; confirm license and exact source for the `ru_RU` `.dic`/`.aff` pair; confirm/build the optional frequency-list layer (Tier 0 #3).
- Exact Tier 1 model (punctuation/casing restoration, Russian-verified) and how it's packaged/installed (bundled weights vs. `vd-fix-casing install`-style asset pull, matching `vd-diarize`'s existing asset pattern).
- Whether class C (swallowed words) is worth pursuing at all given it requires re-ASR-of-span (new, nontrivial mechanism) rather than being folded into Tier 2's text-only pass — or left as a known, accepted gap.
- Exact Tier 2 default model and `vd-fix-ai install` / `vd-srv doctor` Ollama-reachability check, carried over unresolved from the original draft.
