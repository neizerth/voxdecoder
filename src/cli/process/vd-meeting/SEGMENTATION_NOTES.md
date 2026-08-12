# Speech Segmentation — Working Notes

Accumulated algorithm/principle notes on how VoxDecoder splits, merges, and
chunks speech across the pipeline. Not an ADR — a living reference for the
next person (or session) working on merge/chunking bugs, so investigation
doesn't have to be re-derived from scratch each time.

---

## 1. ASR segment windows overlap on purpose

Each participant track's `*.segments.json` (raw ASR output, before any
merge/fix stage) has sliding, **overlapping** windows — not clean
non-overlapping sentence boundaries. Example (`Владимир 20260729 1559
.segments.json`):

```
{"text": "Николай, привет! О, ты выздоровел! Привет, привет. Да, отлично.", "start": 0.0,  "end": 22.0}
{"text": "Спасибо. Чтото мы увиделись?",                                    "start": 18.0, "end": 42.0}
{"text": "Аго.",                                                            "start": 38.0, "end": 62.0}
```

~4s overlap between consecutive windows. This is intentional (ASR context
continuity), but it means **every downstream consumer of segments must
expect duplicate/overlapping text at window boundaries** — it is not a bug
in the ASR layer, it's the input shape everything else has to handle.

`vd-gigaam`'s own chunker (`gigaam/chunk.rs`) already trims decode context
back to a `core_start..core_end` span before writing the **fixed** transcript
sidecar (confirmed earlier this session, not re-verified here) — so the
`.fixed.txt`/`.text` artifacts participants' turns are built from should
already be de-windowed. The raw `.segments.json` overlap is still visible to
anything that reads segments directly (e.g. a future merge redesign using
segment timestamps — see §4).

## 2. Meeting-merge: mix-anchored word claiming (as of 2026-08-08)

`src/cli/process/vd-pipeline/src/meeting_split.rs` — `split_turns_by_mix`.

Principle: the room-mix track's text carries the *true reply order*
(dialogue markers, sentence boundaries); each participant's own track
carries the *true wording*. The algorithm walks mix "atoms" (sentence/dash-
split fragments of the mix text) in order, and for each atom, greedily
claims a matching prefix of whichever participant's word-queue best matches
it (`best_claim`/`claim_prefix`/`ordered_coverage`).

Known, fixed issues (this session):
- **Duplication across mix windows**: a participant turn spanning two
  mix windows used to get re-tokenized fresh into *both* windows' queues
  (no cross-window consumption tracking). Fixed by skipping turns whose
  `consumed[i]` flag is already set when building a later window's queue
  (`meeting_split.rs`, `build_window_queues`).
- **Cross-track clock drift misordering**: `sort_turns_chronologically`
  (`subprocess.rs`) used to sort primarily by each track's own raw
  `start_sec`, which drifts between two independently-recorded tracks. Fixed
  by anchoring to the mix window index first, raw `start_sec` only as
  fallback for turns the mix never covered (`mix_anchor` now returns
  `(window_index, fraction)`, not just a fraction).

**Known, NOT yet fixed** — word-level bleed across a short interjection:

Example from a real transcript (`meeting_2026-07-29_Владимир_Николай`):

```
raw.md (current merge output):
  Николай: "...Я потому и спрашиваю тебя. Я прямо как чувствоваюл, что именно хер его"
  Владимир: "Хер его знает."
  Николай: "знает, поэтому давай-ка пораскинем мозгами."
```

The actual audio: Николай asks a question, Владимир answers "Хер его
знает" *in full*, Николай continues afterward. The merge instead splits the
shared phrase "хер его знает" literally mid-word across the turn boundary —
Николай's queue claims "...хер его", Владимир's own turn independently says
the complete phrase, and Николай's *next* claimed atom starts mid-phrase at
"знает, поэтому...". This reads as a stutter/echo artifact, not two people
talking.

Root cause (not yet fixed): the atom-claiming algorithm resolves this
purely from **mix-track text overlap**, not from each participant's own
**segment timestamps** — even though those timestamps exist and are precise
(confirmed 2026-08-08: `Владимир 20260729 1559 .segments.json` has a real
segment `{"text": "Хер его знает.", "start": 178.0, "end": 202.0}`, a
complete, correctly-bounded utterance). The merge algorithm never consults
this — it only sees the *retokenized word queue* from the `.fixed.txt`/
`.text` artifact, with no per-word timestamp attached.

**Feasibility for a real fix**: per-participant segment timestamps ARE
available and precise enough (confirmed above) to potentially replace or
supplement the fuzzy mix-text-position claiming with segment-boundary-aware
claiming — e.g. never let a claim span split a participant's own segment in
the middle when that segment's timestamp brackets a rival speaker's
attributed window. This has **not been designed or implemented** — it would
need to thread segment-level timestamps (currently discarded once
`.fixed.txt` is produced) through to the merge step, which today only
consumes the flattened text artifact. Real scope, not a quick fix — flagged
here so it isn't re-investigated from zero next time.

## 3. `vd-fix-ai` chunking: never cut mid-sentence/mid-word

`src/cli/fix/vd-fix-ai/src/chunk.rs`. Principle: split strictly on
paragraph → sentence → (last resort) word boundaries, sized to fit the
Ollama context budget (`DEFAULT_MAX_CHARS = 1_400`). Multiple whole turns
get packed into one chunk/LLM call when they fit; an oversized single turn
gets split via `split_oversized` → `pack_sentences` → `word_split` (each
level only kicks in when the level above still overflows).

Fixed 2026-08-08: `hard_split` used to cut at a raw character offset,
producing mid-word garbage (`"П" `+ `"родолжи"` split across chunks).
Replaced with sentence-boundary splitting (`split_into_sentences`), word-
boundary fallback only for a single sentence that alone exceeds the budget.

**Validation gap found 2026-08-08, not yet fixed**: `accept_chunk` checks
that the output's `**Speaker**` header *sequence* matches the input's
(`speaker_headers(input) == speaker_headers(output)`), but does **not**
check that each individual turn's body is non-empty. Observed real failure:
a chunk containing 3 turns (`Николай`/`Владимир`/`Николай`) came back from
the model with the right header *count* but one `Николай` turn's body
collapsed to nothing — the model redistributed that speaker's words into
the *other* `Николай` turn while still emitting a bare `**Николай**` header
to keep the count/sequence check happy. Output: `**Николай**\n**Владимир**\n`
back-to-back with no text between them. `accept_chunk` should additionally
reject any chunk where the body of some in-sequence header is empty/
whitespace-only after the corresponding header line — **fixed 2026-08-08**
(`has_empty_turn_body`, `chunk.rs`).

## 3b. Merge-level: punctuation-only turns (fixed 2026-08-08)

Same family of bug as §2/§3 but at the merge stage itself, found via a real
transcript: a whole turn whose text is literally `.` (a bare period, no
other content) — e.g. `**Владимир**\n.\n`. Confirmed present in `.raw.md`
(so it predates `fix-ai`, not introduced by chunking) — a merge/`fix-overlap`
dedup pass stripped a duplicate phrase but left the trailing punctuation
mark behind as an orphaned "turn."

Fixed at the single choke point every downstream consumer shares: `run_meeting_merge`
(`src/cli/process/vd-pipeline/src/exec/subprocess.rs`) now filters
`has_spoken_content(&t.text)` (at least one letter/digit) into the same
`turns.retain(...)` call that already drops mix-branch-labeled and
`"Unknown"`-speaker turns — so `meeting.json`, `meeting.md`, `fix-overlap`,
and `fix-ai`'s chunker never see a punctuation-only turn in the first place,
regardless of which upstream step produced it.

**Still open** (confirmed still reproducing after this fix, on a fresh
remerge, 2026-08-08): the "хер его знает" / "знает" word-bleed case from §2
— that one needs the segment-timestamp redesign described there, this
punctuation-only fix does not touch it.

## 3c. `sort_turns_chronologically`: comparator must stay a real total order (fixed 2026-08-12)

`sort_turns_chronologically` (`subprocess.rs`) sorts turns within a mix
window by `mix_anchor`'s `(window_index, fraction)` — `fraction` being the
turn's own earliest text-match position inside that window's mix text
(§2's atom-claiming logic, same underlying idea).

Two real bugs found on the same live meeting job (`job-18cacae8439d8c88-c68`,
coaching call 2026-07-29), back to back:

**Bug 1 — panic, job hangs forever.** An earlier version treated two anchors
within `ANCHOR_MARGIN` (0.10) of each other as "too close to trust the raw
fraction" and fell back to a length-based tie-break ("longer utterance
first"). That "close enough → ignore actual order" branch is **not
transitive** (`a` close to `b`, `b` close to `c` does not imply `a` close to
`c`), which is exactly what Rust's `sort_by` requires — it panicked with
`comparison function does not correctly implement a total order`. Because
this ran on a `thread::spawn`'d worker inside `vd-srv` with no
`catch_unwind`, the panic silently killed the worker thread and the job
record stayed at `running`/frozen-percent forever, with **zero live process**
— nothing in `ps aux`, nothing in the job's stdout/stderr log (diagnosed via
`sample` on the `vd-srv` pid + grepping its own runtime log for `panicked
at`). Fixed two ways:
- `vd-srv`'s job worker thread (`engine/mod.rs`, `Engine::tick`) now wraps
  the invocation in `std::panic::catch_unwind` — any future panic in a
  capability now fails the job cleanly instead of leaking a phantom
  "running forever" record.
- The comparator itself no longer has a non-transitive branch (see Bug 2's
  fix below, which replaced the whole close-anchor handling).

**Bug 2 — even once made transitive, the tie-break was wrong.** The first
fix attempt kept the "longer text wins near a close anchor" *intent* but
made it transitive via single-linkage clustering. That still produced wrong
output, confirmed against the mix track's actual text
(`20260729 1559 Merged.segments.json`, window 19.92–39.96s):

```
"очень-очень хорошо! Спасибо. Что, спасибо? Ты знаешь о чём я?то мы увиделись. — Что мы увиделись..."
```

`Спасибо` (Владимир, short) genuinely appears **before** `Что, спасибо? Ты
знаешь о чём я?` (Николай, long) in the mix — real speech order. The
"longer utterance wins when anchors are close" heuristic overrode this and
put Николай first, reordering real speech backwards. There is no reliable
signal that a short reply chronologically follows a long question rather
than the reverse — that assumption doesn't hold in general and shouldn't be
encoded as a tie-break.

**Fix**: trust the raw fraction directly. `f64::partial_cmp` on a
non-NaN value is already a genuine total order on its own — no
clustering/bucketing needed to keep `sort_by` from panicking, *and* no
heuristic override needed. Same-window ordering is now strictly
`(window_index, fraction)`; length/speaker are fallbacks for a true tie
only (identical window and fraction), which in practice almost never fires.

**Segment-granularity finding relevant here** (extends §1): checked
per-participant `.segments.json` for this same call — they are **coarse
sliding ASR windows** (~20–24s each, ~4s stride, e.g. Владимир has
segments at `0.0–22.0`, `18.0–42.0`, `38.0–62.0`, `58.0–82.0`...), not
fine per-utterance or per-word timestamps. This confirms §2/§4's point:
there is currently no source of truth finer than "which ~20s window" for
ordering — exact within-window order can only come from the mix track's
literal text position (as fixed here), not from participant segment
`start`/`end` (too coarse to distinguish two utterances inside the same
window). A future segment-timestamp-aware redesign (§4) would need finer
per-utterance boundaries than what `.segments.json` currently provides —
today's ASR sidecar isn't enough on its own even if threaded through.

## 4. Open design question for a future merge redesign

If word-level attribution ever gets rebuilt using segment timestamps
(§2's "not yet fixed" case), remember §1: raw segments **overlap by
design**, so a timestamp-aware redesign must de-duplicate overlapping
segment windows *before* using their boundaries for anything, or it'll
reintroduce exactly the duplication bug §2 already fixed once via a
different mechanism (word-consumption tracking, not timestamps). Don't
solve the same problem twice with two different, possibly-conflicting
mechanisms — either fully replace the word-consumption approach with a
timestamp-aware one, or keep them cleanly separated by concern.
