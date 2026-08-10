# ADR 0022 — Prompt-File-Driven Cloud Postprocess

**Status:** Proposed. Decisions locked in (2026-08-08) — no code yet.
**Type:** ADR
**Date:** 2026-08-08

**Related:**

- [ADR 0020 — Tiered Local Cleanup](0020-local-ai-transcript-cleanup-pass.md) (Tier 2 `vd-fix-ai`/Ollama — local-only generative pass; this ADR is the cloud-provider counterpart, reusing `vd-postprocess` rather than `vd-fix-ai`)
- [ADR 0011 — Conservative AI Transcript Cleanup in Skills](0011-conservative-ai-transcript-cleanup-in-skills.md) (prompt scoping discipline this ADR should reuse, not re-derive)
- [ADR 0021 — Named Contexts](0021-named-contexts.md) (established pattern: auto-discover files from a well-known folder next to the audio, wizard asks before using them)
- `vd-postprocess`'s existing runner registry (`src/cli/process/vd-postprocess/src/postprocess/runner.rs`) — `validate_runner_type()` already recognizes `"openai" | "anthropic" | "gemini" | "ollama" | "qwen" | "gigachat"` as known types but returns `Unavailable` (never wired) for all but `"stub"`. `RunnerSpec { type, model, command, temperature, url, tool, options }` is the schema this ADR reuses for custom provider registration too. This ADR is the wiring-up.

---

## Motivation

Run an *additional*, optional cloud-LLM postprocess pass over a transcript/meeting artifact — different from ADR 0020 Tier 2's local Ollama pass — driven by **prompt files**, not a CLI flag or config field. Multiple prompt files can coexist (different providers, different prompts).

## Decisions

1. **Chaining vs parallel, by filename numbering.**
   - Numbered prompt files (`1.chatgpt.md`, `2.claude.md`, ... — leading zeros allowed and equivalent, `01.claude.md` == `1.claude.md`, sorted numerically not lexically so `2` still comes before `10`) run as a **pipeline** in that numeric order — each step's output text becomes the next step's input, on top of (or instead of, TBD at implementation time) the original transcript.
   - Unnumbered prompt files run **independently in parallel**, one output file per provider, suffixed with the provider name (e.g. `meeting.chatgpt.md`, `meeting.claude.md`).
   - Either way, **generated outputs must never be picked back up as prompt-file inputs on a re-run** — satisfied structurally by Decision 2 (outputs and prompts live in different folders, so there's no filename-pattern exclusion list to maintain).

2. **Folder layout — two new well-known folders next to the audio, no filename tagging needed.**
   - `prompts/` holds the prompt files. Since the folder itself scopes intent, the `.prompt.md` suffix from the original ask is dropped — a file is just `<name>.<provider>.md` (or `<n>.<provider>.md` for the numbered/chained case). Matches the `materials/` precedent (ADR 0018/0021 folder-scoped auto-discovery, not bare-next-to-audio scanning — avoids the same pollution-risk class of bug fixed earlier this session for `--docs`).
   - Related: an `out/` subfolder for the final transcript — narrowed and settled as Decision 9 below (only the finished `.md`, not every artifact).

3. **Config layering — git-style, local overrides global, no separate precedence rule to invent.**
   - Global: `~/.config/voxdecoder/config.json` (or equivalent per-OS convention) — defaults available to every project.
   - Local: `voxdecoder.config.json` next to `.voxdecoder/` in a project — same shape, values here override the same-named key from global (git's own global-vs-local config layering is the precedent, so this needs no new documentation burden). Gitignored by default (holds credentials).
   - Because it's a plain JSON file with git-style layering, no separate "which wins" doc is needed beyond "local overrides global, like git" — resolved by construction, not by a rule someone has to remember.

4. **Providers to actually wire (real HTTP, not just registry stubs): OpenAI, Anthropic, GigaChat.** These are the three the user actually wants working first. `vd-postprocess`'s registry already has stub type strings for `openai`/`anthropic`/`gigachat` (plus `gemini`/`qwen`/`ollama` unwired) — implement real request/response handling for these three; leave the rest as `Unavailable` until asked for.

5. **Data egress consent.** Sending a transcript to a third-party cloud API is a different trust boundary than ADR 0020's local-only Ollama pass. Wizard must say explicitly what's about to happen ("this will send the transcript to OpenAI") before running, not just "run postprocessing?". Confirmed acceptable as originally scoped — no change from the first draft.

6. **Reuse `vd-postprocess` directly — no new binary/capability.** `vd-postprocess` already has the runner abstraction (`ExecutionRunner`, `resolve_runner()`, `RunnerSpec`) this needs; the prompt-file discovery + wizard-consent step is new glue in front of it (likely in `vd-audio`'s CLI layer, mirroring how `materials/`/Named Contexts are discovered), not a reason to fork a second binary. `vd-fix-ai` stays Ollama-only (ADR 0020 Tier 2) and is not extended for this.

7. **Custom provider registration reuses `RunnerSpec`'s shape, credentials included, all under one `providers` key.** In `voxdecoder.config.json` (and the global config, same layering as Decision 3): `providers: { "<type>": { model, url, options: {...}, credentials: { "default": "<token>", "<label>": "<token>" } } }`. A `providers` entry can be a wholly custom name (self-hosted endpoint, proxy) or one of the built-in names (`openai`/`anthropic`/`gigachat`) to override just its model/url/credentials without redefining the whole thing.
   - **Multiple credentials per provider type are supported** (e.g. two OpenAI accounts) as named labels inside that same `credentials` map — no separate top-level secrets key. Prompt-file filenames can select a non-default label with a third dot-segment (e.g. `1.openai.personal.md`); omitting it uses `"default"`.
   - **Credential resolution, in priority order:** (1) environment variable, convention `VOXDECODER_<TYPE>_API_KEY` (always the default-slot secret — the common single-account/CI case, no env-var-per-label scheme); (2) `providers.<type>.credentials.<label>` (or `"default"`) from `voxdecoder.config.json`, local then global.

8. **Duplicate step numbers are a hard error.** Two prompt files sharing the same leading number (`1.openai.md` and `1.claude.md` both present) fail planning with a clear message ("duplicate step number 1 — rename one file") rather than guessing an order or running them in parallel. Cheapest to implement, no hidden ordering rule to document or get wrong.

9. **Numbered and unnumbered prompt files coexist independently.** A `prompts/` folder can hold both a numbered chain (`1.openai.md`, `2.claude.md`) and unnumbered parallel files (`summary.gigachat.md`) at the same time — they don't interact. The chain runs `raw → openai → claude → out.md` (Decision 10); each unnumbered file runs independently against the raw transcript and produces its own `<name>.<provider>.md`. No merge, no implied ordering between the two groups.

10. **Chaining semantics — each step sees only the previous step's output**, not the original transcript. `raw text → openai → claude → out text`: OpenAI's step reads the raw transcript, produces its output; Claude's step reads *that* output (not the raw transcript again) and produces the final. Simple, linear, no branching-input ambiguity.

11. **`out/` scope — final `.md` only.** Only the finished, user-facing transcript (whatever cloud-postprocess or Tier 2 produced as the *last* step) lands in `out/`. Everything else — prepared audio, raw ASR segments, intermediate `.fixed.*`, per-provider prompt-chain intermediates — stays exactly where it lands today, next to the audio / in `.voxdecoder/work/`. This shrinks Decision 2's broader "all artifacts move" idea down to a single well-defined output file, which also removes most of the migration risk flagged below.

## Non-decisions (still open, deferred to implementation)

- No code, no crate, no wizard copy is written yet.

---

## Consequences (anticipated, not exhaustive)

- Reuses `vd-postprocess`'s existing (currently-stub) runner-type registry instead of inventing a parallel cloud-dispatch path — lower risk, and now explicitly the chosen direction (Decision 6), not just a candidate.
- Introduces the project's first *required-consent-for-external-egress* UX pattern — precedent-setting; ADR 0011's "conservative, opt-in, never silent" philosophy applies.
- Credential storage is new surface area (secrets on disk) — git-style local/global config (Decision 3) is a familiar pattern for users but still needs the same care as any secrets-on-disk feature: gitignore by default, never echo values in logs/progress output.
- `out/` (Decision 9) is now scoped to just the final `.md`, not a full artifact-layout migration — small enough to land in the same pass as the prompt-file feature rather than needing its own separate slice.
