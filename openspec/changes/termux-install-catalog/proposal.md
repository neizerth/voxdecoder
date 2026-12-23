# Proposal

## Why

Termux on S21 Ultra can already run published GigaAM weights, but a phone install still needs a desktop cross-compile or an on-device Rust build. Users need a GitHub Release of Android binaries, a one-line Termux installer with a model wizard, and a catalog that downloads models separately from the CLI archive.

## What Changes

- Publish a lite Android aarch64 CLI archive on GitHub Releases, separate from the `gigaam-weights` tag.
- Add `install-termux.sh` so Termux can install `curl` and `ffmpeg`, fetch that archive, place binaries, and run a model wizard.
- Keep model files out of the CLI archive. Download them into a catalog under `$VD_MODELS_DIR/<engine>/<name>/`.
- **BREAKING**: publish GigaAM converted bundles as `tar.zst`. `vd-gigaam install` unpacks zstd in-process so Termux does not need a `zstd` package.
- Catalog GigaAM `v3_e2e_ctc` and Whisper `tiny`, `base`, `small`, and `large-v3-turbo`. Whisper download stores files only. `vd-whisper` stays reserved.
- Phone wizard omits Whisper `medium` and `large`. Default GigaAM choice is `v3_e2e_ctc`.
- Require unit and e2e tests for the installer, catalog, and zstd install path.
- This change depends on the applied `gigaam-published-weights` Termux runtime and published-bundle install.

## Capabilities

### New Capabilities

- `model-catalog`: download map and on-disk layout for GigaAM and Whisper model files under `$VD_MODELS_DIR`.

### Modified Capabilities

- `distribution`: Android Termux GitHub Release archive, Termux bootstrap installer, and models kept off the CLI archive.
- `vd-gigaam`: published converted bundle format becomes zstd; install unpacks it without a host `zstd` binary.
- `master`: Termux install without on-device compile; catalog map; Whisper files do not claim a Whisper CLI.

## Impact

- GitHub Release workflow for `aarch64-linux-android` binaries and `install-termux.sh`
- `vd-gigaam` catalog, download, unpack, and pack docs
- New model catalog download path used by the Termux wizard
- README Termux install path
- Unit and e2e tests for zstd install, catalog layout, and installer behavior
