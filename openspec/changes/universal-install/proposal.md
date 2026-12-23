# Proposal

## Why

Termux already has a one-line installer, but that script only fetches the Android archive and cannot install Linux, macOS, or Windows. Users on every supported host need one bootstrap that downloads the matching GitHub Release archive, verifies it, and runs the same model wizard, without cloning or compiling.

## What Changes

- Replace `install-termux.sh` with one Unix bootstrap `install.sh` for Termux, Linux, and macOS. Keep a Windows bootstrap `install.ps1`.
- Publish lite CLI archives for Android aarch64, Linux x86_64 CPU, Linux x86_64 CUDA, macOS aarch64, macOS x86_64, and Windows x64. Archives MUST NOT contain model weights.
- Wire the `cuda` Cargo feature to Candle CUDA so the Linux CUDA archive can run `--device cuda`. CPU archives stay CPU.
- Select the CUDA archive on Linux x86_64 when an NVIDIA GPU is present; otherwise install the CPU archive.
- Keep GigaAM weights on the `gigaam-weights` tag. The installer wizard still downloads catalog models separately.
- Document simple install on the root README. Move clone/build/test instructions to a separate build doc.
- Require unit and e2e tests for host detection, archive selection, checksum failure, CUDA feature gating, and both bootstraps.
- This change depends on the applied `termux-install-catalog` catalog, zstd weights, and Android archive work. `model-catalog` is not yet in main specs because that change is unarchived; catalog layout stays as that change defined it, with a Windows catalog root added here.

## Capabilities

### New Capabilities

- None. Install and release archives belong to `distribution`. CUDA device gating belongs to `vd-gigaam`.

### Modified Capabilities

- `distribution`: native Release archives for every supported host, universal Unix and Windows bootstraps, wired CUDA feature, checksums, and models kept off CLI archives.
- `vd-gigaam`: CUDA is offered only by a CUDA-featured binary on a non-Termux host; `auto` may select CUDA when that binary can open the device.
- `master`: supported native hosts install from the Release bootstrap without a local compile.

## Impact

- Replace `scripts/install-termux.sh` with `scripts/install.sh`; add `scripts/install.ps1`
- Pack scripts and GitHub Release workflow for desktop, Windows, Android, and Linux CUDA archives
- `vd-gigaam` CUDA feature, `scripts/build.sh --cuda`, and device gating
- Root README install path and a separate build doc
- Unit and e2e tests for bootstraps, archive selection, and CUDA gating
