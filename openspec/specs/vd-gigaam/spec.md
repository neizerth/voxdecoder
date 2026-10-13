# vd-gigaam

## Purpose

`vd-gigaam` is the local GigaAM transcription CLI (Conformer + CTC, Candle in-process). CTC models decode. RNNT catalog names are accepted by `-m`, `install`, and `info`. RNNT decode is a stub. A run that selects an RNNT model does not perform RNNT inference and does not produce an RNNT transcript. Long audio is split into ≤20s non-overlapping windows.

Sources: `src/cli/transcribe/vd-gigaam/cli.md`, `src/cli/transcribe/vd-gigaam/README.md`.

## Requirements

### Requirement: In-process GigaAM transcription
`vd-gigaam` SHALL transcribe local audio or video in-process with GigaAM CTC on Candle, as a Rust binary plus converted weights and with no Python dependency at runtime. RNNT decode is a stub and does not produce a transcript.

#### Scenario: Runtime has no Python dependency
- **WHEN** an operator runs a release `vd-gigaam` binary
- **THEN** transcription uses the binary and converted weights only, with Python limited to maintainer or CI conversion and golden dumps

#### Scenario: No foreign ASR flags
- **WHEN** an operator looks for Whisper, Parakeet, or Qwen load flags on `vd-gigaam`
- **THEN** those flags are absent; `-m`, `--device`, `--flash`, `--no-fp16-encoder`, `--download-root`, and `--word-timestamps` stay first-class only on this binary

### Requirement: Command set
`vd-gigaam` SHALL provide `run`, `config`, `install`, `remove`, `list`, and `info`.

#### Scenario: Shorthand input
- **WHEN** the operator runs `vd-gigaam -i FILE`
- **THEN** that invocation is equivalent to `vd-gigaam run -i FILE`

#### Scenario: Background jobs stay outside this binary
- **WHEN** the operator needs a queue or multi-run state
- **THEN** that work belongs to `vd-srv`, not `vd-gigaam`

### Requirement: Run input
`vd-gigaam run` SHALL require `--input` / `-i` as a path to local audio or video.

#### Scenario: Missing input option
- **WHEN** `run` is invoked without a required input path
- **THEN** the usage is invalid CLI usage

### Requirement: Output path resolution
`vd-gigaam run` SHALL write `{input_dir}/{input_stem}.{ext}` unless `--output` / `-o` sets an explicit file or `--output-dir` / `-d` sets a directory for `{input_stem}.{ext}`, where `{ext}` follows `--format`.

#### Scenario: Default beside the input
- **WHEN** the operator runs `vd-gigaam run -i /path/meeting.ogg` with default format
- **THEN** the transcript is `/path/meeting.txt`

#### Scenario: Explicit file
- **WHEN** the operator passes `-o ./out/result.txt`
- **THEN** the transcript is `./out/result.txt`

#### Scenario: Output directory
- **WHEN** the operator passes `-d ./transcripts/` for input `meeting.ogg` and format `txt`
- **THEN** the transcript is `./transcripts/meeting.txt`

#### Scenario: Subtitle directory
- **WHEN** the operator runs `-i lecture.mp4 --format srt -d ./subs/`
- **THEN** the subtitle file is written under `./subs/` with the input stem and `.srt`

### Requirement: Output flags are mutually exclusive
`vd-gigaam run` SHALL reject setting both `--output` and `--output-dir` with exit 2.

#### Scenario: Both output flags
- **WHEN** `-o` and `-d` are both set
- **THEN** the process exits 2

### Requirement: Transcript formats
`vd-gigaam run` SHALL accept `--format` values `txt`, `json`, `srt`, and `vtt`, defaulting to `txt`.

#### Scenario: Plain text
- **WHEN** format is `txt`
- **THEN** the file contains plain transcript text

#### Scenario: JSON body
- **WHEN** format is `json`
- **THEN** the file contains structured text, segments, and optional words

#### Scenario: Subtitles
- **WHEN** format is `srt` or `vtt`
- **THEN** the file contains SubRip or WebVTT subtitles respectively

### Requirement: Segments sidecar
`vd-gigaam run` SHALL, when `--segments` is set, also write `{output_stem}.segments.json` beside the resolved main output, using the same schema as the `--format json` body and independent of `--format`.

#### Scenario: Sidecar follows explicit output
- **WHEN** the main output is `-o out/foo.txt` and `--segments` is set
- **THEN** the sidecar is `out/foo.segments.json`

#### Scenario: Sidecar follows output directory
- **WHEN** the operator passes `-d out/` for input `meeting.ogg` and `--segments`
- **THEN** the sidecar is `out/meeting.segments.json`

#### Scenario: Sidecar follows default output
- **WHEN** input is `/path/meeting.ogg`, output is default, and `--segments` is set
- **THEN** the sidecar is `/path/meeting.segments.json`

### Requirement: Refusing to overwrite
`vd-gigaam run` SHALL exit 2 when an output file already exists unless `--overwrite` is set.

#### Scenario: Existing output
- **WHEN** the resolved output exists and `--overwrite` is absent
- **THEN** the process exits 2 and does not replace the file

#### Scenario: Overwrite allowed
- **WHEN** `--overwrite` is set and the output exists
- **THEN** the existing output may be replaced

### Requirement: Dry-run plan
`vd-gigaam run --dry-run` SHALL print the resolved load and output plan and exit 0 without transcribing.

#### Scenario: Text plan
- **WHEN** `--dry-run` is used without `--json`
- **THEN** stdout reports model, device, flash, FP16 encoder, download root, output, overwrite, and word timestamps, plus the segments path when a sidecar is part of the plan

#### Scenario: JSON plan
- **WHEN** `--dry-run --json` is used
- **THEN** stdout is a JSON object with `model`, `device`, `flash`, `fp16_encoder`, `download_root`, `output`, `segments`, `overwrite`, and `word_timestamps`

### Requirement: Model selection
`vd-gigaam` SHALL default `--model` / `-m` to `v3_e2e_ctc`, accepting either a catalog name or a path to `.ckpt` or `.pt`.

#### Scenario: Catalog default
- **WHEN** `-m` and config `model` are unset
- **THEN** the resolved model is `v3_e2e_ctc`

#### Scenario: Local checkpoint
- **WHEN** the operator passes `-m` with a path to `.ckpt` or `.pt`
- **THEN** that path is accepted as the model selector, and an RNNT checkpoint does not perform RNNT inference

#### Scenario: Catalog rows
- **WHEN** `-m` is `v3_e2e_rnnt`, `v3_e2e_ctc`, `v3_rnnt`, `v3_ctc`, `v2_rnnt`, `v2_ctc`, `v1_rnnt`, or `v1_ctc`
- **THEN** that catalog name is accepted

#### Scenario: Short aliases
- **WHEN** `-m` is `rnnt`, `ctc`, `e2e_rnnt`, or `e2e_ctc`
- **THEN** it resolves to `v2_rnnt`, `v2_ctc`, `v3_e2e_rnnt`, or `v3_e2e_ctc` respectively

#### Scenario: RNNT selection does not decode
- **WHEN** a run selects an RNNT or e2e RNNT catalog name
- **THEN** the name is accepted and the run does not perform RNNT inference or write an RNNT transcript

### Requirement: CTC decodes and RNNT stays a stub
CTC models MUST decode. RNNT catalog names MUST be accepted by `-m`, `install`, and `info`. RNNT decode MUST stay a stub. A run that selects an RNNT model MUST NOT perform RNNT inference.

#### Scenario: CTC transcript
- **WHEN** the selected model is a CTC catalog model and weights are loaded
- **THEN** the run decodes a transcript with the CTC decoder

#### Scenario: Install and info accept RNNT
- **WHEN** the operator runs `install` or `info` with an RNNT catalog name
- **THEN** that catalog name is accepted

#### Scenario: RNNT run
- **WHEN** a run selects an RNNT model
- **THEN** RNNT inference does not run and no RNNT transcript is produced

### Requirement: Device selection
`vd-gigaam` SHALL default `--device` to `auto` and accept `cpu`, `cuda`, or `auto`, with `auto` using Metal where available.

#### Scenario: Explicit device
- **WHEN** the operator passes `--device cuda` or `--device cpu`
- **THEN** that device is selected

### Requirement: FP16 encoder
`vd-gigaam` SHALL enable the FP16 encoder unless `--no-fp16-encoder` is set.

#### Scenario: FP16 left on
- **WHEN** `--no-fp16-encoder` is absent
- **THEN** the FP16 encoder is on

### Requirement: FlashAttention
`vd-gigaam` SHALL leave FlashAttention off unless `--flash` is set.

#### Scenario: Flash enabled
- **WHEN** `--flash` is set
- **THEN** FlashAttention is requested

### Requirement: Download root flag
`vd-gigaam` SHALL use the GigaAM cache as the checkpoint directory unless `--download-root` is set on `run` or `install`.

#### Scenario: Explicit download root
- **WHEN** `--download-root ~/models/gigaam` is set
- **THEN** checkpoints are taken from that directory

### Requirement: Word timestamps need a sink
`vd-gigaam` SHALL keep `--word-timestamps` off by default, attach words only to `--format json` or the `--segments` sidecar, and exit 2 for `txt`, `srt`, or `vtt` without `--segments`.

#### Scenario: Words in JSON
- **WHEN** `--word-timestamps --format json` is set
- **THEN** words are included in the JSON output

#### Scenario: Words in sidecar
- **WHEN** `--word-timestamps --segments` is set
- **THEN** words are included in the sidecar

#### Scenario: Words would be discarded
- **WHEN** `--word-timestamps` is set with `txt`, `srt`, or `vtt` and without `--segments`
- **THEN** the process exits 2

### Requirement: Run exit codes
`vd-gigaam run` SHALL use exit 0 for success, 1 for a transcription error, 2 for invalid arguments or invalid CLI usage, 3 when the input file is missing or unreadable, and 4 when model loading fails.

#### Scenario: Exit 2 causes
- **WHEN** the operator passes an unknown option, combines `-o` with `-d`, requests word timestamps without a sink, or the output exists without `--overwrite`
- **THEN** the process exits 2

#### Scenario: Unreadable input
- **WHEN** the input file is missing or unreadable
- **THEN** the process exits 3

#### Scenario: Model load failure
- **WHEN** loading fails because of missing dependencies, a bad checkpoint, or CUDA
- **THEN** the process exits 4

### Requirement: Install models
`vd-gigaam install` SHALL download one catalog model, or every catalog model with `--all`, into the checkpoint directory, re-downloading or reconverting when `--force` is set.

#### Scenario: Single model
- **WHEN** the operator runs `vd-gigaam install v2_rnnt`
- **THEN** that catalog model is installed

#### Scenario: Install all
- **WHEN** `--all` is set and `MODEL` is omitted
- **THEN** every catalog model is installed

#### Scenario: Already converted
- **WHEN** converted SafeTensors are already present and `--force` is absent
- **THEN** install is a no-op that reports already installed

#### Scenario: Interrupted temp files
- **WHEN** a later install runs after an interrupted download
- **THEN** leftover `*.tmp` files are deleted

#### Scenario: Reuse cache checkpoint
- **WHEN** `--download-root` points somewhere other than the GigaAM cache and a catalog `.ckpt` is already in that cache
- **THEN** the `.ckpt` is reused without a second CDN download and converted weights still land in the chosen download root

### Requirement: Models directory
`vd-gigaam` SHALL default the models directory to `~/.cache/gigaam` on Linux and macOS, `$XDG_CACHE_HOME/gigaam` when XDG is set on Linux, and `%LOCALAPPDATA%\gigaam` on Windows, overridable by `VD_GIGAAM_MODELS_DIR`, `config set download_root`, or `--download-root`.

#### Scenario: Empty config download root
- **WHEN** config `download_root` is empty and no environment or flag override is set
- **THEN** the GigaAM cache path for the platform is used

### Requirement: Remove model
`vd-gigaam remove` SHALL remove a catalog model or path, skipping the confirmation prompt when `--yes` / `-y` is set.

#### Scenario: Confirmed remove
- **WHEN** the operator runs `vd-gigaam remove v2_rnnt -y` or `--yes`
- **THEN** the model is removed without a prompt

### Requirement: List models
`vd-gigaam list` SHALL show the models directory and catalog rows, include models that are not installed only with `--all`, and accept `--format text` (default) or `json`.

#### Scenario: Ready, checkpoint, and missing marks
- **WHEN** list prints a row
- **THEN** `✓` means converted and run-ready, `·` means a `.ckpt` is present, and `○` means missing

#### Scenario: Separate GigaAM cache
- **WHEN** `download_root` differs from the GigaAM cache
- **THEN** list also prints `GigaAM cache: …` and may label a row `ckpt (GigaAM cache)`

#### Scenario: Default list hides missing
- **WHEN** `--all` is omitted
- **THEN** the listing shows available rows such as ready and ckpt, and `--all` adds missing catalog rows

### Requirement: Model info
`vd-gigaam info` SHALL show catalog or install metadata for a catalog name or local checkpoint path without loading the model onto a GPU, using `--json` for machine-readable metadata.

#### Scenario: Text metadata
- **WHEN** info is printed as text
- **THEN** it includes name, decoder, line, language, installed, downloaded, and path, plus size and sha256 when known

### Requirement: Config keys
`vd-gigaam config` SHALL support `list`, `get`, `set`, and `path`, store booleans as `on`/`off`, and keep keys `model` (`v3_e2e_ctc`), `device` (`auto`), `fp16_encoder` (`on`), `flash` (`off`), `download_root` (empty means cache), `word_timestamps` (`off`), and `format` (`txt`).

#### Scenario: Set flash and encoder
- **WHEN** the operator runs `config set flash on` and `config set fp16_encoder off`
- **THEN** those boolean settings are stored as on and off

### Requirement: Option priority
`vd-gigaam` SHALL resolve settings with priority CLI over config over default.

#### Scenario: CLI overrides config
- **WHEN** config `model` is `v3_e2e_rnnt` and the CLI passes `-m v3_e2e_ctc`
- **THEN** the resolved model is `v3_e2e_ctc`

### Requirement: Progress channel
`vd-gigaam` SHALL emit `run` and `install` progress on stderr as `text` by default or NDJSON when `--progress=json`, and omit it when `-q` / `--quiet` is set.

#### Scenario: Stdout stays free during work
- **WHEN** `run` or `install` is producing progress and the command is not `--dry-run`, `info`, or `list` text
- **THEN** progress is on stderr and stdout stays free

#### Scenario: Run JSON events
- **WHEN** `run --progress=json` emits events
- **THEN** events include `start` (input, output, model, device), `phase` `loading_model`, `phase` `transcribing` with `segment` and `segment_total`, `done` (output, `duration_sec`, `char_count`), and `error` with code `model_load_failed`

#### Scenario: Install JSON events
- **WHEN** `install --progress=json` emits events
- **THEN** events include `start` (model, path), `phase` `downloading` with percent and byte counts, `done` (model, path), and `error` with code `download_failed`

### Requirement: GigaAM audio front-end
If the official preprocessor is bypassed, `vd-gigaam` SHALL use 16 kHz mono, 64 HTK mel bins, `n_fft` 512, hop length 160, natural-log mel, center padding off, and no dynamic-range normalization.

#### Scenario: HTK mel formula
- **WHEN** mel bins are computed
- **THEN** the scale is HTK `f_mel = 2595 * log10(1 + f_hz / 700)`, not Slaney

#### Scenario: Whisper mel is rejected
- **WHEN** a Whisper-style Slaney, 128-bin, center-padded, or dynamic-range feature extractor would be reused
- **THEN** that extractor is not the GigaAM audio path

#### Scenario: STFT has no center pad
- **WHEN** STFT features are built for GigaAM
- **THEN** center padding is off

### Requirement: Long audio windows
`vd-gigaam` SHALL split inputs longer than the official ≤25s clip limit into ≤20s non-overlapping windows, concatenate text, offset timestamps, and leave VAD-based longform out of scope.

#### Scenario: Short clip
- **WHEN** the input is at most 25 seconds and fits the official transcribe limit
- **THEN** it does not need the long-audio window split

#### Scenario: Long input
- **WHEN** the input is longer than 25 seconds
- **THEN** it is split into ≤20s non-overlapping windows and the text is concatenated with timestamp offsets

### Requirement: Model line roles
`vd-gigaam` SHALL treat `v*_ctc` and `v*_e2e_ctc` as the greedy CTC decode path, `v*_rnnt` and `v*_e2e_rnnt` as catalog names whose decode is a stub, and SSL or emotion models as out of scope.

#### Scenario: No second quality enum
- **WHEN** the operator names an RNNT catalog model
- **THEN** they select it with `-m`, `install`, or `info`, and that selection does not perform RNNT inference

#### Scenario: CTC collapse
- **WHEN** the CTC line detokenizes
- **THEN** blank and repeat removal happen before detokenize

#### Scenario: RoPE order
- **WHEN** Conformer attention applies rotary embeddings
- **THEN** embeddings are rotated before Q and K projection

### Requirement: Checkpoint layout
`vd-gigaam` SHALL store catalog downloads in `download_root` as `{name}.ckpt`, convert once to SafeTensors or load by an explicit mapping, and resolve a local `.pt` finetune by path as `cli.md` describes.

#### Scenario: Foreign mel filters
- **WHEN** weights from another family store their own mel filters
- **THEN** those filters are not copied into the GigaAM path

### Requirement: Product boundaries
`vd-gigaam` SHALL NOT provide diarization, Hugging Face token handling, pyannote, a job queue, or a universal `--model-type`.

#### Scenario: Progress and files stay on this CLI
- **WHEN** the operator needs progress or result files
- **THEN** progress is stderr `--progress` and files are selected with `-o`, `-d`, and `--segments`

### Requirement: Performance orientation
`vd-gigaam` SHALL treat the published Metal orientation (CTC RTF about 0.017 and peak RAM about 1.7 GB on roughly 60s of Russian audio) as device-dependent rather than a fixed SLA.

#### Scenario: Numbers are not a fixed SLA
- **WHEN** device, FP16, flash, or the CTC model changes
- **THEN** exact RTF and RAM may differ from that orientation
