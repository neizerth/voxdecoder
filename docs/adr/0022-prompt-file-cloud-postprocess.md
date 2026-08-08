# ADR 0022 — Prompt-File-Driven Cloud Postprocess

**Status:** Proposed. Planning only — no code yet.
**Type:** ADR
**Date:** 2026-08-08

**Related:**

- [ADR 0020 — Tiered Local Cleanup](0020-local-ai-transcript-cleanup-pass.md) (Tier 2 `vd-fix-ai`/Ollama — local-only generative pass; this ADR is the cloud-provider counterpart, separate binary/capability, not a Tier 2 extension)
- [ADR 0011 — Conservative AI Transcript Cleanup in Skills](0011-conservative-ai-transcript-cleanup-in-skills.md) (prompt scoping discipline this ADR should reuse, not re-derive)
- [ADR 0021 — Named Contexts](0021-named-contexts.md) (established pattern: auto-discover files from a well-known folder next to the audio, wizard asks before using them)
- `vd-postprocess`'s existing runner registry (`src/cli/process/vd-postprocess/src/postprocess/runner.rs`) — `validate_runner_type()` already recognizes `"openai" | "anthropic" | "gemini" | "ollama" | "qwen" | "gigachat"` as known types but returns `Unavailable` (never wired) for all but `"stub"`. This ADR is the wiring-up.

---

## Motivation

User wants to run an *additional*, optional cloud-LLM postprocess pass over a transcript/meeting artifact — different from ADR 0020 Tier 2's local Ollama pass — driven by a **prompt file dropped next to the audio**, not a CLI flag or config field. Concretely:

- A file named `<name>.prompt.md` (provider-agnostic) or `<name>.<provider>.prompt.md` (e.g. `prompt1.chatgpt.prompt.md`, `prompt22.claude.prompt.md`) sitting in the same folder as the input audio should be auto-discovered and, if the user opts in, sent to the named provider's API with the transcript as context.
- Multiple prompt files can coexist (different providers, different prompts) — each one is its own postprocess step, not a single global prompt.
- API keys/tokens must be configurable two ways: `vdctl config set <key> <value>` (imperative), or a `voxdecoder.config.json` file (declarative, presumably project- or workspace-scoped next to `.voxdecoder/`).
- The interactive wizard (same one ADR 0021 taught to ask about Contexts) should detect prompt file(s) in the audio folder and ask the user whether to run postprocessing through provider 1..N, rather than running silently or requiring a flag.
- The provider list must not be a fixed, closed set. Users need to register their **own** providers (self-hosted endpoints, a proxy in front of a different API, a provider this ADR didn't anticipate) via project config (`voxdecoder.config.json` next to `.voxdecoder/`, scoped to one project) or global config (`~/.config/voxdecoder/config.json` or equivalent, scoped to the machine/user) — not just the handful of names `vd-postprocess`'s existing runner registry already knows (`openai`/`anthropic`/`gemini`/`qwen`/`gigachat`). A custom provider entry needs at minimum: a name (the token used in `<name>.<provider>.prompt.md`), a base URL / endpoint, an auth scheme (bearer token, header-based API key, etc.), and a credential reference (key name resolved via `vdctl config get`/the config file — never the raw secret inline in this registration). Global config supplies defaults available to every project; project config can add project-specific providers or override a global one by name — precedence order (project wins over global, presumably) needs to be explicit here too, same open issue as credential precedence above.

## Open questions (to resolve before implementation, not decided here)

1. **Filename→provider parsing rule.** `<name>.<provider>.prompt.md` vs bare `<name>.prompt.md` (provider unspecified — ask at wizard time? require a `--provider` override? error?). Need an unambiguous grammar; `chatgpt` vs `openai` vs `gpt-4` as the provider token in the filename needs a canonical alias list (matches `validate_runner_type()`'s existing type strings — `openai`/`anthropic`/`gemini` — or introduces new user-facing aliases that map onto them).
2. **Where does the prompt file live relative to Named Contexts (ADR 0021)?** Same "auto-discover from a well-known folder next to the input" pattern as Contexts and `materials/` (ADR 0018/0021) — should prompt files live in that same `materials/` folder, a new dedicated folder, or bare next to the audio file as literally described here? Precedent (`materials/` fix from this session) argues against bare-next-to-audio scanning (pollution risk); needs explicit resolution, not silently copied from the raw ask.
3. **Credential storage shape.** `vdctl config set key value` — global (`~/.config/voxdecoder/` or similar) or per-project? `voxdecoder.config.json` — same scope question, plus: does its presence in a project folder get gitignored by default (almost certainly yes, it holds tokens)? Precedence order when both exist (`vdctl config set` vs the JSON file) needs to be explicit and documented, not implicit-last-writer-wins.
4. **Provider transport.** `vd-postprocess`'s runner registry already has stub type strings for `openai`/`anthropic`/`gemini`/`qwen`/`gigachat` — reuse that registry (`resolve_runner()`) rather than building a second cloud-dispatch mechanism. Needs real HTTP client wiring per provider (auth header shape differs: `Authorization: Bearer` for OpenAI/Anthropic-style vs API-key-in-header for others) — scope this to 1-2 providers first (likely OpenAI + Anthropic, matching the user's own example filenames `chatgpt`/`claude`) rather than all six stub types at once.
5. **Data egress consent.** Sending a transcript to a third-party cloud API is a meaningfully different trust boundary than ADR 0020's local-only Ollama pass — the wizard prompt must make this explicit ("this will send the transcript to OpenAI/Anthropic," not just "run postprocessing?"), and should probably be opt-in per-run, not a one-time silent preference, given transcripts may contain sensitive coaching/meeting content (see the real transcript this session worked with).
6. **Relationship to ADR 0020 Tier 2.** Is this a third tier, a sibling to Tier 2, or does it fold into `vd-fix-ai`'s existing `--host`/`--model` flags (pointing at a cloud endpoint instead of local Ollama)? `vd-fix-ai`'s current design (ADR 0020) is Ollama-HTTP-specific (`OllamaClient`, `/api/generate` shape) — cloud providers have different request/response shapes, so likely a **separate** capability/binary reusing `vd-postprocess`'s existing runner abstraction, not a `vd-fix-ai` extension. Needs a real decision, not assumed.

## Non-decisions (explicitly deferred)

- Exact filename grammar, config file schema, and provider list are **not fixed by this ADR** — captured as open questions above for a follow-up implementation pass.
- No code, no crate, no wizard copy is written yet. This ADR exists to hold the shape of the idea so it isn't lost, not to greenlight implementation.

---

## Consequences (anticipated, not exhaustive)

- Reuses `vd-postprocess`'s existing (currently-stub) runner-type registry instead of inventing a parallel cloud-dispatch path — lower risk, but requires validating that registry's shape actually fits a prompt-file-driven trigger (it was originally designed for job-file-declared postprocess steps, not auto-discovered files).
- Introduces the project's first *required-consent-for-external-egress* UX pattern — precedent-setting; ADR 0011's "conservative, opt-in, never silent" philosophy applies but nothing in this repo has sent user data to a third party yet, so the wizard copy/consent flow needs care.
- Credential storage is new surface area (secrets on disk) — must not repeat the mistake of unencrypted tokens landing in a git-tracked file; explicit gitignore + a loud warning if `voxdecoder.config.json` is about to be committed is likely necessary, not optional.
