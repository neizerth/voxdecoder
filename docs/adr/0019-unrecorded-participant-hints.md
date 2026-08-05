# ADR 0019 — Unrecorded-Participant Hints (Count / Gender / Child)

**Status:** Implemented — `vd-audio` wizard + skill prose capture the metadata and thread it through `meeting.participants`; diarization does **not** consume any of it yet (see Non-goals / Future work)
**Type:** ADR
**Date:** 2026-08-05

**Related:**

- [`vd-audio`](../../src/cli/process/vd-audio/) · [`vd-meeting`](../../src/cli/process/vd-meeting/) · [`vd-diarize`](../../src/cli/process/vd-diarize/)
- [ADR 0016 — Participant-Grounded Meeting Assembly](0016-participant-grounded-meeting-assembly.md)
- [ADR 0017 — Job-Scoped Workspaces / Interactive Local Run](0017-job-scoped-workspaces-and-interactive-local-run.md)
- [ADR 0018 — vd-audio Unified Runtime Entrypoint](0018-vd-audio-unified-runtime-entrypoint.md)

---

## Motivation

A meeting recording often has fewer **tracks** than actual **people in the room** — a room mix plus two lapel tracks, but five people spoke. Nothing in `vd-audio`'s interactive wizard or the `vd-meeting` skill previously asked about this; the `meeting.participants` schema already had `expected: CountBounds` and `known[].constraints.{gender, age}` fields for exactly this case (ADR 0016), but no caller ever populated `expected`, and `known` was only ever populated from *recorded* tracks (never from participants the user just knows about but didn't get separate audio for).

Two unrelated things got tangled together during implementation and are worth separating explicitly:

1. **Participant count** (`expected`) — a genuine, plausible diarization input. Real diarization backends (pyannote.audio, NeMo) accept a speaker-count hint (`num_speakers` / `min_speakers` / `max_speakers`) directly in their clustering step — this is not speculative, it's documented behavior of those libraries.
2. **Gender / child markers** (`known[].constraints`) — these do **not** feed pyannote/NeMo's clustering algorithm. Diarization there clusters on learned voice embeddings, not on a declared demographic label. Gender/age were originally motivated as "helps diarization," which is not accurate for how these backends actually work.

This ADR records the corrected mental model and what was actually built.

---

## Decision

### 1. `vd-audio` meeting wizard asks one extra question

After the existing per-track accept/edit/drop step, `vd-audio` asks:

```text
Were there other participants in the conversation besides the ones above? [No/Yes, default No]
```

If yes:

```text
How many more (roughly)? e.g. 4, 5-7, 8+
```

Parsed by `vd_audio::participants::parse_count_hint` into `{min, max: Option}` — exact (`4` → min=max=4), range (`5-7`), or open-ended (`8+` → min=8, max=None). Combined with the recorded-track count to produce `meeting.participants.expected`.

Then, optionally:

```text
Optional: name any of them, comma-separated. Format: Name[:tag] — tag letters:
  m = male, f = female, c = child (combine freely, e.g. fc)
This won't change diarization itself — it only labels the transcript once a voice
is matched to a person. Press Enter to skip.
Example: Ivan:m, Maria:fc, Alex
```

Parsed by `vd_audio::participants::parse_extra_participants` into `known[]` entries with `optional: true` (no recorded track) and `constraints.gender` / `constraints.age`.

**Format rationale:** a single-letter tag suffix (`:m`, `:f`, `:c`, freely combinable — `:mc`, `:fc`) keeps the common case (`Ivan, Maria, Alex` — no markers) exactly as terse as plain names, while staying parseable and readable when markers are used. No JSON, no separate prompts per person.

### 2. "Child" reuses the existing `AgeBounds` field, no new schema

`ParticipantConstraints.age: Option<AgeBounds>` already existed (ADR 0016) but had no producer. Rather than add a new `is_child: bool` field, a child marker serializes as `age: { max: 12 }` — 12 is a documented convention here, not a clinical cutoff, and keeps the wire schema unchanged.

### 3. Bug fix: `known_to_arg` was silently dropping `age`

While wiring this, found that `vd-meeting`'s `known_to_arg` (`planner/graph/merge.rs`) serialized `constraints.gender` into the `meeting-merge` step's options but never read `constraints.age` at all — any caller that *had* set an age bound (none did, until this feature) would have had it silently vanish. Fixed to serialize both; regression test added (`known_participant_age_bounds_survive_into_merge_step_options`).

### 4. Wire shape

```json
{
  "inputs": [ ... ],
  "meeting": {
    "participants": {
      "expected": { "min": 7, "max": 9 },
      "known": [
        { "name": "Ivan", "optional": true, "constraints": { "gender": "male" } },
        { "name": "Timmy", "optional": true, "constraints": { "gender": "male", "age": { "max": 12 } } }
      ]
    }
  }
}
```

`expected.min`/`max` already include the recorded-track count, not just the hint — a caller reading `expected` alone gets the full expected head-count.

---

## Non-goals (explicitly, for now)

- **No diarization algorithm changes.** Neither `vd-diarize`'s stub backend nor the unwired pyannote/NeMo backends read `meeting.participants` at all today. This ADR is metadata capture + correct plumbing, not a diarization-quality improvement — do not represent it as one in skill prose or UI copy.
- **No `num_speakers` wiring to `vd-diarize`.** `expected` reaches the `meeting-merge` step's options (for future use) but is never passed to the `diarize` capability step (`vd-meeting/src/planner/graph/diarize.rs` only sets `overwrite`). Wiring `expected` → a real backend's `num_speakers`/`min_speakers`/`max_speakers` is real, scoped future work, gated on those backends actually being implemented (currently: "not wired in this build").
- **No pitch/F0-based gender or child verification.** A plausible future refinement: after diarization produces clusters, estimate F0 per cluster (adult male ~85–180Hz, female ~165–255Hz) and cross-check against `known[].constraints` to disambiguate borderline cluster merge/split decisions. Nothing today extracts pitch anywhere in this pipeline. Worth a dedicated ADR if/when it's built — do not assume it exists.

## Future work

- Wire `meeting.participants.expected` into the `diarize` step once a real backend (pyannote/NeMo) is implemented, mapping to that backend's native speaker-count parameter.
- If a pitch-based refinement layer is built, use `known[].constraints.gender`/`age` as its input and update this ADR (or add a successor) rather than silently changing behavior.

---

## Tests

- `vd-meeting`: `known_participant_age_bounds_survive_into_merge_step_options` (`tests/integration/plan_dag.rs`) — age round-trips through `plan_job` into the merge step's options.
- `vd-audio`: `src/participants.rs` unit tests — count-hint parsing (exact/range/open-ended/whitespace/invalid), name/tag parsing (gender/child markers, order-independence, unknown markers, blank entries), and the full prompt sequence (default-No, count-then-names, EOF/invalid handling, and an assertion that the printed copy says diarization is unaffected).
- `vd-audio`: `src/runtime.rs` — `build_meeting_request` with/without `extra_participants`, verifying `expected` adds recorded-track count to the hint, and `known[]` constraints shape (gender only / gender+child / no markers → no `constraints` key at all).
