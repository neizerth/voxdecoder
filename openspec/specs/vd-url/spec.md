# vd-url

## Purpose

`vd-url` is the online-media importer: URL to `ImportResult` artifacts. It downloads media, metadata, and optional subtitles. It does not transcribe, diarize, summarize, or choose a Runtime execution strategy. The CLI and `use: import-url` share one import library.

Status: v1 implemented (CLI + library). `inspect` and `run` require `-i` / `--input`. A bare positional URL is not the contract. `plan.audio` and `plan.meeting` resolve `InputSource.url` to a local path before planning and do not insert `use: import-url`. An explicit Job step `use: import-url` still runs the `vd-url` library.

Sources: `src/cli/process/vd-url/cli.md`, `src/cli/process/vd-url/README.md`.

## Requirements

### Requirement: Importer identity

The `vd-url` binary and its one shared import library MUST expose capability `import-url` (`use: import-url`), never `use: vd-url`, and treat `run` as import rather than Job execution.
#### Scenario: Capability name

- **WHEN** a Job step imports a URL
- **THEN** the step is `use: import-url` and is not `use: vd-url`

#### Scenario: Run is import

- **WHEN** the user invokes `vd-url run`
- **THEN** the CLI imports a URL into an `ImportResult` and does not execute a Job

### Requirement: Commands

The CLI MUST provide `run`, `inspect` (required for Desktop and tooling), `validate`, `providers`, `doctor`, `config` (effective configuration), `version`, and `help`.
#### Scenario: Inspect is present

- **WHEN** a tool needs metadata without a media download
- **THEN** it can call `vd-url inspect`

#### Scenario: Config shows effective settings

- **WHEN** the user invokes `vd-url config`
- **THEN** the CLI shows the effective configuration

### Requirement: Global output and quiet

Global flags MUST include `-q`/`--quiet`, `-o`/`--output` of `text` (default) or `json`, and progress through `vd-progress`.
#### Scenario: Text is the default report

- **WHEN** `-o` / `--output` is omitted
- **THEN** the report format is `text`

#### Scenario: Quiet

- **WHEN** the user passes `-q` or `--quiet`
- **THEN** quiet mode is on

### Requirement: Run flags

`vd-url run` MUST require `-i`/`--input` (`InputSource.url`), default `--output-dir` to cwd/work, accept `--subtitles` `ignore`|`prefer`|`require` (default `ignore`), take `--provider` as an open hint defaulting to `auto` (`auto`, `youtube`, `direct`, and others), and default `--metadata-only` and `--overwrite` off, with `--metadata-only` equal to `inspect`.
#### Scenario: URL required

- **WHEN** `run` is invoked without `-i` / `--input`
- **THEN** the URL input is missing

#### Scenario: Bare positional URL is not the contract

- **WHEN** `run` is invoked with a bare positional URL and without `-i` / `--input`
- **THEN** that positional URL is not accepted as the input

#### Scenario: Output directory default

- **WHEN** `--output-dir` is omitted
- **THEN** artifacts are written under cwd / work

#### Scenario: Subtitle default

- **WHEN** `--subtitles` is omitted
- **THEN** the policy is `ignore`

#### Scenario: Provider hint

- **WHEN** the user passes `--provider`
- **THEN** it is a hint such as `auto`, `youtube`, or `direct`, and other hints remain allowed

#### Scenario: Metadata-only flag

- **WHEN** the user passes `--metadata-only`
- **THEN** the run matches `inspect` and does not download audio

#### Scenario: Overwrite

- **WHEN** the user passes `--overwrite`
- **THEN** existing outputs are replaced; when the flag is omitted they are not

### Requirement: Run success and failure

`run` MUST exit 0 on success and non-zero when the download fails or `--subtitles require` finds no subtitles.
#### Scenario: Successful import

- **WHEN** the import completes
- **THEN** the exit code is `0`

#### Scenario: Download failure

- **WHEN** the media download fails
- **THEN** the exit code is non-zero

#### Scenario: Required subtitles missing

- **WHEN** the subtitle policy is `require` and no subtitles are available
- **THEN** the exit code is non-zero

### Requirement: Reports are artifact identities

A JSON report MUST list `ok`, `provider`, and `artifacts` of `id` plus `kind` (`audio`, `metadata`, and `subtitle` when present), omit `audio` when metadata-only, and leave filesystem paths to text mode as a convenience rather than the machine contract.
#### Scenario: JSON full import

- **WHEN** a successful import is reported with `-o json` and audio was downloaded
- **THEN** the object lists artifact ids and kinds and does not use paths as the machine contract

#### Scenario: JSON metadata only

- **WHEN** the run is `--metadata-only` or `inspect` and the format is json
- **THEN** the artifact list includes metadata and omits audio

#### Scenario: Text paths

- **WHEN** the format is text
- **THEN** human-readable paths under `--output-dir` may be printed

### Requirement: Inspect

`inspect -i URL` MUST match `run -i URL --metadata-only`: resolve duration, language when known, subtitle tracks, chapters, and title/channel without downloading audio, write a Metadata Artifact with `import.provider`, and use the artifact-list shape for `-o json`.
#### Scenario: No audio download

- **WHEN** the user runs `vd-url inspect -i` with a URL
- **THEN** metadata is resolved, audio is not downloaded, and a Metadata Artifact with `import.provider` is written

#### Scenario: Inspect requires the input flag

- **WHEN** `inspect` is invoked with a bare positional URL and without `-i` / `--input`
- **THEN** that positional URL is not accepted as the input

#### Scenario: Equivalent run flag

- **WHEN** the user runs `vd-url run -i URL --metadata-only`
- **THEN** the result matches `inspect` for that URL

### Requirement: Validate is offline

`validate` MUST check the URL, resolver hint, and subtitle policy offline with no download, fail on a malformed URL, an unmatched hint, or a policy the provider cannot honor (including `require` on `direct`), and on success report that the URL is valid, the provider resolved, and the subtitles policy is supported.
#### Scenario: Offline success

- **WHEN** the URL, hint, and subtitle policy are locally acceptable
- **THEN** validate reports those three checks and does not contact the network

#### Scenario: Malformed URL

- **WHEN** the URL is malformed
- **THEN** validate fails

#### Scenario: Hint matches nothing

- **WHEN** no resolver matches the provider hint
- **THEN** validate fails

#### Scenario: Require on direct

- **WHEN** the provider is `direct` and the subtitle policy is `require`
- **THEN** validate fails because that provider cannot honor the policy

### Requirement: Provider list

`vd-url providers` MUST list v1 `youtube` as `audio`, `metadata`, `subtitles`, and `inspect`, and v1 `direct` as `audio` and `metadata`, with `direct` inspect limited to HTTP headers and filename.
#### Scenario: YouTube capabilities

- **WHEN** the user runs `vd-url providers`
- **THEN** `youtube` shows audio, metadata, subtitles, and inspect

#### Scenario: Direct capabilities

- **WHEN** the user runs `vd-url providers`
- **THEN** `direct` shows audio and metadata, and its inspect data is HTTP headers and filename only

### Requirement: YouTube and direct import

v1 import MUST give YouTube audio, metadata, optional subtitles, and metadata-only inspect, and give a direct URL (`mp3`, `wav`, `m4a`, or `mp4`) a media download that keeps only the audio stream of a video, with HTTP-only metadata and no subtitles.
#### Scenario: YouTube full support

- **WHEN** the URL is a supported YouTube URL
- **THEN** the importer can download audio, extract metadata, optionally download subtitles, and inspect metadata without downloading media

#### Scenario: Direct audio

- **WHEN** the URL is a direct audio file such as `.mp3`, `.wav`, or `.m4a`
- **THEN** the importer downloads that media

#### Scenario: Direct video

- **WHEN** the direct URL is a video such as `.mp4`
- **THEN** only the audio stream is extracted

#### Scenario: Direct has no subtitles

- **WHEN** the provider is `direct`
- **THEN** subtitle download is unsupported and metadata is limited to what HTTP provides

### Requirement: Future providers keep the CLI

Vimeo, RuTube, and VK Video MUST stay planned rather than v1, and be addable without a CLI surface change.
#### Scenario: Not v1

- **WHEN** the importer is v1
- **THEN** Vimeo, RuTube, and VK Video are not required providers

### Requirement: Doctor

`doctor` MUST check `yt-dlp` and `ffmpeg`, honor `VD_YTDLP` and `VD_FFMPEG`, print path and version when a tool is present, and exit non-zero when a required tool is missing.
#### Scenario: Tools present

- **WHEN** both required tools are found
- **THEN** doctor reports each path and version

#### Scenario: Env overrides

- **WHEN** `VD_YTDLP` or `VD_FFMPEG` is set
- **THEN** doctor uses that location

#### Scenario: Tool missing

- **WHEN** a required tool is missing
- **THEN** the exit code is non-zero

### Requirement: On-disk layout is not fixed here

The CLI MUST write artifacts under `--output-dir` while leaving layout, filenames, and ids to `vd-artifact` and keeping those paths out of JSON.
#### Scenario: Directory chosen by flag

- **WHEN** `--output-dir` is set
- **THEN** artifacts are written under that directory using `vd-artifact` layout rules

### Requirement: Default plans resolve URLs before planning

`plan.audio` and `plan.meeting` MUST resolve `InputSource.url` to a local path before planning and MUST NOT insert `use: import-url`.
#### Scenario: Audio plan

- **WHEN** `plan.audio` receives an `InputSource.url`
- **THEN** the URL is resolved to a local path before planning, and the default Job does not contain `use: import-url`

#### Scenario: Meeting plan

- **WHEN** `plan.meeting` receives an `InputSource.url`
- **THEN** the URL is resolved to a local path before planning, and the default meeting DAG does not contain `use: import-url`

### Requirement: Explicit import-url step

An explicit Job step `use: import-url` MUST run the `vd-url` library. The step takes the URL as an InputSource on `inputs` and keeps `subtitles` and optional `provider` in step options.
#### Scenario: Explicit step runs the library

- **WHEN** a Job step sets `use: import-url`
- **THEN** that step runs the `vd-url` import library

#### Scenario: Options stay on the step

- **WHEN** a Job requests `use: import-url`
- **THEN** `subtitles` and `provider` are options and the URL is an input

### Requirement: InputSource url only

Online media MUST use shared `InputSource.url` beside `path`, `uri`, `artifact`, and `blob`, not a separate `source:` type, with `subtitles` and `provider` on the request or step rather than inside InputSource (`docs/input-source.md` holds the rest of that type).
#### Scenario: Audio URL form

- **WHEN** a request carries online media as `audio.url`
- **THEN** that value is `InputSource.url`

#### Scenario: Meeting URL form

- **WHEN** a meeting input carries `role` plus `url`
- **THEN** that `url` is `InputSource.url` and subtitle policy is not stored inside the InputSource

### Requirement: ImportResult

Every provider MUST resolve to one `ImportResult` (`audio` omitted in metadata-only, `metadata`, optional `subtitle`, `provider`) so a full import always has Audio and Metadata, metadata-only has Metadata only, and callers depend on artifact kinds rather than the backend.
#### Scenario: Full import

- **WHEN** import is not metadata-only
- **THEN** the result includes an Audio Artifact and a Metadata Artifact

#### Scenario: Subtitle optional

- **WHEN** no subtitle is downloaded
- **THEN** `subtitle` is absent

#### Scenario: Metadata-only result

- **WHEN** metadata-only mode is requested
- **THEN** the result has a Metadata Artifact and no Audio Artifact

### Requirement: Subtitle policy

Subtitle download MUST be YouTube-only in v1, limited to `ignore` (default: audio only), `prefer` (a Subtitle Artifact when tracks exist, otherwise audio and no subtitle), and `require` (error when none are available).
#### Scenario: Ignore

- **WHEN** `subtitles` is `ignore`
- **THEN** audio is downloaded and subtitles are not requested

#### Scenario: Prefer hit

- **WHEN** `subtitles` is `prefer` and subtitles exist
- **THEN** a Subtitle Artifact is produced

#### Scenario: Prefer miss

- **WHEN** `subtitles` is `prefer` and subtitles do not exist
- **THEN** audio is downloaded and there is no Subtitle Artifact

#### Scenario: Require miss

- **WHEN** `subtitles` is `require` and subtitles are unavailable
- **THEN** the import errors

#### Scenario: Direct does not expose the policy

- **WHEN** the provider does not support subtitles
- **THEN** subtitle download is not offered as a successful provider feature

### Requirement: Metadata provenance and fields

A Metadata Artifact MUST carry `import.provider` (optional `import.version`) plus YouTube fields `url`, `video_id`, `title`, `channel`, `published_at`, `duration`, `language`, `chapters`, `thumbnail`, and `subtitles_available`, or direct fields `url`, `filename`, `mime_type`, and `content_length`, and remain in the Runtime pipeline.
#### Scenario: Provenance always

- **WHEN** a Metadata Artifact is produced
- **THEN** it contains `import.provider`

#### Scenario: YouTube fields

- **WHEN** the provider is YouTube
- **THEN** the metadata can include the YouTube fields listed above

#### Scenario: Direct fields

- **WHEN** the provider is `direct`
- **THEN** the metadata can include `url`, `filename`, `mime_type`, and `content_length` with `import.provider: direct`

### Requirement: Importer does not process or plan

`vd-url` MUST stop at URL validation, provider detection, media discovery, audio download, metadata, supported subtitle download, and `ImportResult` assembly, and not transcribe, clean subtitles, correct ASR, diarize, process meetings, summarize, execute Jobs, or choose a domain plan.
#### Scenario: No speech recognition

- **WHEN** an import finishes
- **THEN** no transcription or other media-processing decision has been made

#### Scenario: Domain-neutral result

- **WHEN** artifacts are returned
- **THEN** they are an `ImportResult` with no audio-versus-meeting plan attached

### Requirement: Subtitle versus transcription is not an importer decision

Skipping transcription because a Subtitle Artifact exists MUST be a Planning API choice, not a `vd-url` choice; the importer only returns artifacts (Planning may omit transcription when a subtitle exists, otherwise send audio to transcription).
#### Scenario: Importer stops at artifacts

- **WHEN** subtitles and audio both exist
- **THEN** `vd-url` still only returns artifacts and does not drop or schedule transcription

### Requirement: URL resolver boundary

`vd-url` / `import-url` MUST resolve `InputSource.url` only, leaving `path` / `file://`, `artifact`, and `blob` to other resolvers so Planning need not special-case YouTube.
#### Scenario: URL maps here

- **WHEN** an input is `InputSource.url` on a default audio or meeting plan
- **THEN** the `vd-url` library resolves it to a local path before planning, and the plan does not insert `use: import-url`

#### Scenario: Other input kinds

- **WHEN** an input is `path`, `artifact`, or `blob`
- **THEN** `vd-url` is not the resolver for that kind
