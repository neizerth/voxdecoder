# Design

## Context

See `proposal.md` for motivation. Current install downloads a GigaAM `.ckpt` from the official CDN, then runs `scripts/convert_ckpt.py` with torch. `run` loads only converted SafeTensors. Non-WAV decode shells out to `ffmpeg`. Device help and CUDA gates treat every non-macOS target as CUDA-capable. Native hosts in distribution are macOS, Linux, and Windows. Termux on S21 Ultra is aarch64 Android; Rust `target_os` is `android`, and `cfg(unix)` is true, so Unix sockets can stay the Runtime transport.

## Goals / Non-Goals

**Goals:**
- User install of catalog models with no Python and no torch.
- Termux CPU execution of `vd-gigaam`, preprocess, pipeline, Runtime, and `vd-audio`.
- Same workspace, Android/`cfg` gates, no fork.

**Non-Goals:**
- Shipping a Play Store app or Desktop/Tauri on Android.
- On-device torch, RNNT decode, Metal, or CUDA on the phone.
- Publishing a GitHub Release archive in this change unless the weights bundle itself needs a host URL.

## Decisions

### Decision 1: Publish converted bundles; do not convert on the phone

Install fetches a published converted bundle first. Maintainer machines still convert `.ckpt` with `convert_ckpt.py`. A Rust `.ckpt` loader is rejected: the checkpoint is a Python pickle with OmegaConf metadata, and rewriting that loader is larger than publishing the already-required SafeTensors layout.

Bundle layout matches the run-ready tree: `model.safetensors`, `model.json`, and `tokenizer.model` when the catalog name needs a tokenizer. Archive format is `tar.gz` named `gigaam-{name}-safetensors.tar.gz`, with SHA-256 in the catalog. Base URL is a VoxDecoder-controlled host, overridable by `VD_GIGAAM_WEIGHTS_BASE` for a local mirror. The official GigaAM CDN stays the `.ckpt` source for maintainer fallback only.

### Decision 2: Install order

1. Converted tree already present and `--force` absent: already installed.
2. Fetch and unpack the published bundle, verify SHA-256, land files in `download_root/{name}/`.
3. If the bundle is unavailable and a convert environment exists: current `.ckpt` download plus `convert_ckpt.py`.
4. Otherwise fail, naming missing converted SafeTensors, without telling the operator to install torch.

`--force` re-fetches the published bundle. `.ckpt` reuse stays for the fallback path.

### Decision 3: Detect Termux/Android at compile time and runtime

CUDA, FlashAttention, and `--device cuda` are gated off when `target_os = "android"`. `auto` selects CPU. Runtime Termux detection (`TERMUX_VERSION` or `$PREFIX` containing `com.termux`) covers a Linux binary run inside Termux if that ever happens. `scripts/build.sh` already does a CPU build when `uname -s` is not Darwin; Termux reports Linux, so Metal stays off.

### Decision 4: Build on the phone or cross-compile

Primary path: build inside Termux with `pkg install rust clang ffmpeg git` and the existing workspace CPU build. Secondary path: cross-compile `aarch64-linux-android` with the NDK from a desktop. Both produce the same crates. A spike task checks that the Termux package set compiles `vd-gigaam`, `vd-preprocess`, `vd-pipeline`, `vd-srv`, and `vd-audio`.

### Decision 5: ffmpeg from Termux packages

Non-WAV `vd-gigaam` decode and `vd-preprocess` use `$VD_FFMPEG` or `ffmpeg` on `PATH`. Termux docs say `pkg install ffmpeg`. Missing ffmpeg fails with an error that names `ffmpeg`. WAV decode stays on the native WAV reader.

### Decision 6: Runtime transport on Termux

`vd-srv` auto transport on Termux uses a Unix domain socket, same as Linux. Android is a Unix target, so the existing UDS module applies. TCP remains available as an override.

## Risks / Trade-offs

- [Published bundle URL does not exist yet] → Catalog points at a VoxDecoder host; apply includes publishing at least `v3_e2e_ctc` and a checksum. Until that host exists, install cannot succeed on Termux.
- [Workspace crate fails to compile for `aarch64-linux-android`] → Spike first; fix `cfg` gates rather than forking.
- [S21 RAM / thermal limits] → CPU CTC is the supported path; long audio already chunks to ≤20s windows. No phone SLA.
- [UDS path length or Termux home permissions] → Keep socket under the Runtime data dir; document `VD_HOME` if the default data dir is not writable.
- [SHA-256 mismatch or truncated download] → Reuse existing temp-file scrub; refuse to unpack a bad archive.

## Migration Plan

1. Convert catalog models on a maintainer machine and publish bundles plus checksums.
2. Ship install that prefers those bundles; keep convert fallback for maintainers.
3. Land Android device/ffmpeg/`cfg` changes and Termux docs.
4. Verify on Termux: `install v3_e2e_ctc`, WAV `run`, ogg `run` with ffmpeg, `vd-srv` + `vd-audio`.

Rollback: revert install to `.ckpt` plus convert; Termux remains unsupported. Already-converted trees stay valid.

## Open Questions

- Exact public host for the first published bundles can be chosen at apply time, as long as `VD_GIGAAM_WEIGHTS_BASE` can override it.
