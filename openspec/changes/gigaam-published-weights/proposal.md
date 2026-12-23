# Proposal

## Why

The product must run on Android through Termux, including Galaxy S21 Ultra. Today `vd-gigaam install` converts `.ckpt` with torch, which Termux cannot run, and the rest of the native stack is specified only for macOS, Linux, and Windows. A Termux install therefore fails at converted SafeTensors, and CUDA/ffmpeg/build/Runtime assumptions are not defined for that host.

## What Changes

- Publish converted GigaAM bundles and make `vd-gigaam install` fetch them without Python or torch.
- Treat Android Termux aarch64 as a native host of the same workspace, CPU-only, with no platform fork.
- Require Termux `ffmpeg` on `PATH` (or `$VD_FFMPEG`) for non-WAV decode and preprocess.
- Hide or reject CUDA and FlashAttention on Termux; `auto` uses CPU.
- Make `vd-srv`, `vd-audio`, `vd-pipeline`, and `vd-preprocess` usable on Termux with the same Runtime contract, using a Unix domain socket like Linux.
- Document the Termux install path: packages, build or binaries, published weights.
- Leave Desktop/Tauri, Metal, Docker-on-phone, and RNNT decode out of this change.

## Capabilities

### New Capabilities

- none

### Modified Capabilities

- `vd-gigaam`: published SafeTensors install, Termux CPU device surface, ffmpeg decode, Termux models directory.
- `distribution`: Android Termux as a native host of the one workspace.
- `master`: Termux is a supported local host.
- `vd-preprocess`: Termux ffmpeg provider path.
- `vd-audio`: Termux Runtime client path.
- `vd-srv`: Termux host behavior and auto transport.
- `vd-pipeline`: local Termux execution of the Job DAG.

## Impact

- `vd-gigaam` install, catalog, device gates, audio decode, docs
- Release/publish path for converted weights
- `scripts/build.sh` and Android/Termux build docs
- Runtime and client binaries that must compile and run under Termux
- Tests for install without Python and for Termux-facing device/ffmpeg errors
