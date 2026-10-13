# vd-fix-ai

## Purpose

Tiered local cleanup from ADR 0020. There is no `cli.md`. Tier 0 is implemented. Tier 1 stays blocked. Tier 2 audio path is shipped through `plan.audio` / `AudioRequest`. `MeetingPlanRequest` has no `ai_clean` field. The default model is `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`. `qwen2.5:3b` is not the default. Do not treat a text-only guess at swallowed words as endorsed. Disfluency is in the default audio job: `fix-casing` → `fix-asr` → `fix-disfluency` → `fix-terms` → `fix-layout`.

Source: `docs/adr/0020-local-ai-transcript-cleanup-pass.md`.

The Hunspell crate name stays unnamed. The shipped GigaAM stitch is 2s of extra context per side and word-timestamp trim, not agreement voting.

## Requirements

### Requirement: Tier 0 has no generative model
Tier 0 SHALL fix the majority of the sampled defects with deterministic local changes and no new model, ahead of Tier 1 and Tier 2.

#### Scenario: Four items
- **WHEN** Tier 0 is enumerated
- **THEN** the items are the GigaAM stitch, wiring `vd-fix-disfluency` into `default_job()`, dictionary-backed `vd-fix-asr` stage 4, and residual punctuation or casing rules for class D

#### Scenario: No wording invention
- **WHEN** Tier 0 runs
- **THEN** it does not touch wording by generative rewrite and stays inside the ADR 0010 no-LLM commitment

### Requirement: GigaAM stitch
Tier 0 SHALL widen each GigaAM chunk core by 2 seconds of audio context on each side, trim words back to the core by word-timestamp midpoint, and not use overlap agreement voting.

#### Scenario: Why not agreement
- **WHEN** the CTC decoder is stateless per forward pass
- **THEN** agreement voting does not apply, and context-only words are discarded by `trim_words_to_core`

#### Scenario: Class A
- **WHEN** the defect is a hard window cut such as `твой` | `План` or a boundary `Так,.`
- **THEN** this stitch is what closes class A, and it is a `vd-gigaam` decode change rather than a text-cleanup step

#### Scenario: Open window size
- **WHEN** Open questions still ask for an overlap size and stitching threshold
- **THEN** the Decision's shipped description is 2s context per side, and this spec does not add a second numeric threshold

### Requirement: Disfluency wiring
Tier 0 SHALL place shipped `vd-fix-disfluency` on `default_job()` so class E fillers are removed by that capability rather than by a new model.

#### Scenario: Planner-only change
- **WHEN** item 2 is scoped
- **THEN** `vd-fix-disfluency` is in `default_job()` between `fix-asr` and `fix-terms`, and the change is planner wiring rather than new disfluency rules

### Requirement: ASR stage 4 segmentation
Tier 0 SHALL replace `vd-fix-asr` stage 4's two-entry placeholder with dictionary-backed segmentation that accepts a trailing-syllable strip or a boundary split or merge only when the result is a known Russian wordform.

#### Scenario: Class B
- **WHEN** the token is `отличноно`
- **THEN** the intended repair is `отлично` when that form is a known wordform

#### Scenario: Checker shape
- **WHEN** the dictionary format is chosen
- **THEN** it is Hunspell lemma plus affix rules via a pure-Rust checker, not a hand-built flat list and not a hard dependency on ADR 0013's Python sidecar

#### Scenario: Frequency layer
- **WHEN** a form is technically valid but vanishingly rare
- **THEN** an optional wordform-frequency list may disambiguate it and is not required for the core validity test

#### Scenario: Crate not named
- **WHEN** the ADR mentions `zspell`
- **THEN** that name is unverified, and Open questions still require a real crate, license, and `ru_RU` asset check

### Requirement: Class D residue
Tier 0 SHALL extend existing punctuation and casing rules for boundary noise that the stitch does not already remove, such as stray `..` or a leftover capital.

#### Scenario: Not a new binary
- **WHEN** class D is fixed in Tier 0
- **THEN** it stays rule-based inside the existing punctuation and casing tools, and a generic punctuation-restoration model is not the plan

### Requirement: Tier 1 blocked
Tier 1 SHALL stay unimplemented: no safetensors, Russian-verified, appropriately sized, documented token-classification candidate is accepted.

#### Scenario: Intended shape if a model appears
- **WHEN** Tier 1 is described
- **THEN** it is a local seq-labeling model for punctuation, casing, and sentence boundaries, argmax decoding, byte-reproducible for a fixed model version, on Candle, inside `vd-fix-casing` or a sibling on the same fix contract, and structurally unable to rewrite a word

#### Scenario: Rejected kotikkonstantin model
- **WHEN** `kotikkonstantin/ru-autopunctuation` is considered
- **THEN** it matches the architecture but has no published weights

#### Scenario: Rejected 47-language model
- **WHEN** `1-800-BAD-CODE/punct_cap_seg_47_language` is considered
- **THEN** it is ONNX-only, Russian coverage is not confirmed, and the author calls the results something that could be better

#### Scenario: Rejected MTS dump
- **WHEN** `MTS-AI-SearchSkill/ru-punctuation-capitalization-checkpoints` is considered
- **THEN** it is a 49.6GB checkpoint dump with an empty README and a mismatched pipeline tag, not a deployable model

#### Scenario: Do not invent a model
- **WHEN** Tier 1 is revisited
- **THEN** the three candidates are re-checked or searched again, and a model is not picked from memory

### Requirement: Tier 2 audio path
`vd-fix-ai` SHALL be an optional local generative pass on the shipped audio path (`plan.audio` / `AudioRequest`), limited to ADR 0011's two Optional strategies and not to a text-only guess at swallowed words. Tier 1 stays blocked.

#### Scenario: Class F
- **WHEN** the task is style polish ("make spoken language more natural" or filler removal past deterministic disfluency rules)
- **THEN** that is the generative scope, and it stays opt-in

#### Scenario: Class C not endorsed as text-only
- **WHEN** a word was swallowed, as in `.е тебя` or `,ня?`
- **THEN** a blind text-only LLM guess is not endorsed; re-ASR of the damaged audio span is future work and is not decided here

#### Scenario: Off unless asked
- **WHEN** `AudioRequest.ai_clean` / `DefaultJobArgs.ai_clean` is unset
- **THEN** the audio plan does not append `vd-fix-ai`

### Requirement: Tier 2 binary contract
`vd-fix-ai` SHALL be its own binary, not a `vd-postprocess` runner, talking to local Ollama over HTTP at `localhost:11434`, with the same file-path shape as other fix stages: `run -i -o -q [-l lang] [--overwrite] [--model <name>]`.

#### Scenario: Ollama already known
- **WHEN** runner type strings are considered
- **THEN** `vd-postprocess` may already recognize `"ollama"` as known but unwired, and this capability still does not fold into that generic runner

#### Scenario: Resource claim
- **WHEN** the pipeline step runs
- **THEN** `Step.resources` requests `llm: 1`

### Requirement: Non-destructive sibling output
`vd-fix-ai` SHALL write `{stem}.ai-clean.txt` or `{stem}.ai-clean.md` and never overwrite deterministic `.fixed` or `.md` artifacts.

#### Scenario: Not byte-reproducible
- **WHEN** this tier's output is compared with earlier fix stages
- **THEN** it is the only tier whose output is not byte-reproducible, so the sibling name keeps it separate

### Requirement: Audio pipeline placement
On the single-audio path, `vd-fix-ai` SHALL append after `fix-layout` only when `ai_clean` is explicitly set, as `Capability::FixAi`.

#### Scenario: Confirmed off by default
- **WHEN** `vdctl api plan.audio` is planned with and without the flag
- **THEN** the step is absent unless `ai_clean` is set

#### Scenario: Meeting request has no ai_clean field
- **WHEN** a caller inspects `MeetingPlanRequest`
- **THEN** that request has no `ai_clean` field

### Requirement: Audio plan is the shipped switch
The Tier 2 audio path MUST be shipped on `plan.audio` / `AudioRequest`. `MeetingPlanRequest` MUST NOT have an `ai_clean` field.

#### Scenario: Audio request
- **WHEN** an operator enables the pass on the audio path
- **THEN** the switch is `plan.audio` / `AudioRequest`

#### Scenario: No meeting field
- **WHEN** a meeting plan request is formed
- **THEN** `MeetingPlanRequest` does not carry `ai_clean`

### Requirement: Prompt source
`vd-fix-ai` SHALL use ADR 0011's checklist scoped to the two Optional strategies only, as the single prompt source, and leave the three Recommended strategies on Tier 0 and Tier 1.

#### Scenario: No second prompt
- **WHEN** the prompt is authored
- **THEN** it is not rewritten independently of ADR 0011's Optional-strategy text

### Requirement: Default model
`vd-fix-ai` SHALL default to `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`, overridable with `--model` or `options.model` and without a code change. `qwen2.5:3b` is not the default.

#### Scenario: Default model
- **WHEN** `--model` and `options.model` are unset
- **THEN** the model is `hf.co/yandex/YandexGPT-5-Lite-8B-instruct-GGUF:Q4_K_M`

#### Scenario: License constraint
- **WHEN** the Yandex default is surfaced to operators
- **THEN** the documented license is free for research, non-commercial, and commercial use, with a 10M output-tokens per month threshold that opens a 30-day negotiation with `cloud-sales@yandex-team.ru` before auto-termination

#### Scenario: Rejected GigaChat
- **WHEN** `ai-sage/GigaChat3-10B-A1.8B-GGUF` is selected
- **THEN** it is rejected because load crashes with `Unexpected token: - of type 24` under current Ollama llama.cpp MLA support, and the same quant is not retried until upstream MLA support exists

#### Scenario: Vikhr fallback
- **WHEN** the 8B default does not fit
- **THEN** the documented fallback is `hf.co/Vikhrmodels/Vikhr-Qwen-2.5-1.5B-Instruct-GGUF:Q4_K_M`, installed on demand and not pre-pulled, with lower fidelity than the default on the tested prompt

#### Scenario: Setup wizard deferred
- **WHEN** an init wizard for other machines is requested
- **THEN** ADR 0020 marks that wizard out of scope and not started

### Requirement: Defect classes this ADR assigns elsewhere
Class A SHALL be the GigaAM stitch, class B stage 4, class D existing punctuation and casing rules, class E `vd-fix-disfluency`, class F Tier 2, and class C only a possible future re-ASR.

#### Scenario: Sample chain is not the spec of record for flags
- **WHEN** the Motivation shows current `fix-*` output still containing `Е тебя`, `Видно, ня?`, `отличноно`, or `Хмм` / `Угу`
- **THEN** those lines are the inspection that motivated the tiers, not extra CLI flags
