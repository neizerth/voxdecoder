# Design

## Context

See `proposal.md` for motivation. `gigaam-published-weights` already ships Termux CPU runtime and `vd-gigaam install` of a published `tar.gz` bundle from the `gigaam-weights` GitHub tag. Current Termux docs still clone the repo and run `./scripts/build.sh --cpu`. CI builds Ubuntu, macOS, and Windows only. `vdctl assets install` is unimplemented. `vd-gigaam` unpacks gzip in-process with `flate2`. Measured sizes: lite Android bins about 18.5 MiB as `tar.gz`; current GigaAM `tar.gz` 522931757 bytes; `zstd -19` of the same tree about 422.4 MiB; unpacked FP32 weights about 843 MB.

## Goals / Non-Goals

**Goals:**
- Termux install from GitHub Releases with no on-device compile.
- Lite CLI archive plus separate catalog downloads.
- In-process zstd unpack on Termux.
- Catalog map for GigaAM and Whisper files.
- Unit and e2e coverage for installer, catalog, and zstd install.

**Non-Goals:**
- Shipping `vd-whisper` inference.
- Full `vdctl` updater, Desktop, or Play Store.
- Putting weights inside the CLI archive.
- Whisper `medium` or `large` on the phone wizard.
- Archiving `gigaam-published-weights` in this change.

## Decisions

### Decision 1: Versioned CLI Release, weights stay on `gigaam-weights`

CLI binaries change with product versions. GigaAM weights change rarely and are large. Keep weights on tag `gigaam-weights`. Publish CLI archives, `checksums.txt`, and `install-termux.sh` on versioned Releases. `releases/latest/download/install-termux.sh` is the bootstrap URL.

Alternative: one Release with bins and weights. Rejected: every CLI bump would re-upload ~422 MiB of weights.

### Decision 2: Lite Android `tar.gz` archive

Name the archive `voxdecoder-android-aarch64.tar.gz`. Contents are the Termux Runtime set already used on S21: `vd-gigaam`, `vd-srv`, `vd-audio`, `vd-pipeline`, `vd-preprocess`, `vd-assets`, `vd-postprocess`, and `vd-fix-*`. Cross-compile `aarch64-linux-android` with NDK 27 on Ubuntu CI. CLI archive stays gzip because Termux `tar` already unpacks it and the download is about 19 MiB.

Alternative: ship `vdctl` in the lite set. Rejected for this change: Termux bootstrap does not need the unimplemented assets manager, and `vdctl` has no Android `cfg` work yet.

Install destination is `$PREFIX/bin` so Termux `PATH` already finds the binaries.

### Decision 3: `install-termux.sh` bootstrap

Documented start:

```bash
pkg install -y curl
curl -fsSL https://github.com/neizerth/voxdecoder/releases/latest/download/install-termux.sh | bash
```

Termux may lack `curl`, so the one-liner installs it first. The script then `pkg install`s `ffmpeg` if missing, downloads the Android archive, checks SHA-256 from `checksums.txt`, installs binaries, sets `VD_MODELS_DIR` default when unset, and runs the wizard.

Non-interactive tests set `VD_INSTALL_NONINTERACTIVE=1` and `VD_INSTALL_MODEL=gigaam/v3_e2e_ctc`.

Alternative: require the user to install `ffmpeg` by hand. Rejected: the user asked for one flow that installs what is needed.

### Decision 4: Catalog layout and GigaAM path

Catalog root is `$VD_MODELS_DIR`, Termux default `$HOME/.cache/voxdecoder/models`. Entries live at `<engine>/<name>/`. GigaAM install keeps the existing resolver: `VD_GIGAAM_MODELS_DIR` or `$VD_MODELS_DIR/gigaam`. The wizard sets `VD_MODELS_DIR` and calls `vd-gigaam install`.

Whisper files come from Hugging Face `openai/whisper-tiny`, `openai/whisper-base`, `openai/whisper-small`, and `openai/whisper-large-v3-turbo`. Download `model.safetensors` plus the companion JSON/tokenizer files those repos publish. Record SHA-256 at apply. No transcription CLI is added.

Alternative: invent a new catalog CLI binary. Rejected: wizard plus `vd-gigaam install` covers GigaAM; a small catalog helper or script can fetch Whisper files until `vdctl assets` exists.

### Decision 5: GigaAM bundle becomes `tar.zst`

Canonical name `gigaam-{name}-safetensors.tar.zst`. Pack with `zstd -19`. `vd-gigaam` links a Rust zstd decoder and keeps the existing tar member allow-list. Termux does not `pkg install zstd`.

Install prefers `.tar.zst`. If that URL is missing, it may still unpack the current `.tar.gz` so the already published bundle keeps working until the zstd asset is uploaded. After republish, catalog SHA-256 is the zstd hash.

Alternative: xz. Rejected: user chose zstd after the compression compare.

### Decision 6: Tests

Unit: catalog URL/filename/SHA, zstd unpack, checksum fail, catalog root resolution, wizard default and omitted Whisper names.

E2e: local HTTP fixture serves CLI archive, installer script, and zstd bundle; installer places fake or real host-runnable artifacts where possible; `vd-gigaam install` writes converted files from a zstd fixture with `zstd` absent from `PATH`. Device e2e on S21 runs when the phone is connected: one-line or scripted install, wizard default model, WAV `vd-gigaam run`.

## Risks / Trade-offs

- [Unpacked weights still ~843 MB] → Keep lite CLI archive; download one model; document free space.
- [GitHub Release or HF rate limits] → SHA-256 fail closed; `VD_GIGAAM_WEIGHTS_BASE` and catalog URL overrides for mirrors.
- [NDK cross-compile breaks a crate] → CI job fails before publish; keep the existing desktop Android target.
- [`curl | bash` trust] → HTTPS GitHub Release plus SHA-256 of the CLI archive; script is a Release asset.
- [Old `tar.gz` clients after rename] → Temporary gzip fallback in install; docs name `.tar.zst`.
- [Whisper files unused until `vd-whisper`] → Catalog marks Whisper as files only; master keeps `vd-whisper` reserved.

## Migration Plan

1. Switch pack/install to `tar.zst` and keep gzip fallback.
2. Publish zstd bundle and new SHA-256 on `gigaam-weights`.
3. Add Android CI archive, checksums, and `install-termux.sh`.
4. Land catalog map and wizard.
5. Update README Termux path to the one-liner.
6. Run unit, e2e, and S21 install if the device is attached.

Rollback: restore `tar.gz` catalog name and README build-from-source Termux path. Unpacked `model.safetensors` trees stay valid.

## Open Questions

- Exact Hugging Face file list and pinned revisions for each Whisper name are recorded at apply, as long as the catalog stores safetensors files and SHA-256.
