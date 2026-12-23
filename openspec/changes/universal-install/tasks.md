# Tasks

## 1. CUDA feature and device gate

- [x] 1.1 Wire `vd-gigaam` `cuda` to `candle-core/cuda` and `candle-nn/cuda`, and make `scripts/build.sh --cuda` build that feature — verify: a Linux CUDA build succeeds, and a default Linux CPU build still succeeds without the cuda feature
- [x] 1.2 Offer `--device cuda` only on a cuda-featured non-Termux binary, and keep Termux on `cpu`/`auto` — verify: CPU unit or CLI test rejects `--device cuda`, and Termux tests still reject CUDA
- [x] 1.3 Keep `--device auto` on a CUDA binary as CUDA when the device opens and CPU otherwise — verify: unit test covers both auto outcomes, or a no-GPU host asserts the CPU fallback
- [x] 1.4 Document CPU versus CUDA Linux binaries in `vd-gigaam` CLI docs — verify: docs say a CPU binary rejects `cuda` and the CUDA archive is the CUDA path

## 2. Host archives and Release CI

- [x] 2.1 Pack Linux x86_64 CPU, Linux x86_64 CUDA, macOS aarch64, macOS x86_64, and Windows x64 archives from the desktop package set plus `vd-catalog`, with no weights — verify: each archive lists the expected binaries and contains no `.safetensors` files
- [x] 2.2 Keep the Android aarch64 archive on the current Termux set plus `vd-catalog` — verify: the Android archive still lists `vd-gigaam`, `vd-srv`, and `vd-audio` and contains no weights
- [x] 2.3 Extend Release CI to build every archive, write one `checksums.txt`, and upload `install.sh` plus `install.ps1` — verify: the workflow names those six archives, `checksums.txt`, `install.sh`, and `install.ps1`, and does not upload `install-termux.sh`
- [x] 2.4 Document archive names and pack commands in `docs/build.md` — verify: the build doc lists the six archive names and the CUDA pack command

## 3. Unix and Windows bootstraps

- [x] 3.1 Replace `install-termux.sh` with `install.sh` that detects Termux, Linux, and macOS, selects the matching archive, verifies SHA-256, and installs binaries — verify: installer e2e against a local HTTP fixture installs the host archive and rejects a bad checksum
- [x] 3.2 Select the Linux CUDA archive when `nvidia-smi` succeeds and the CPU archive otherwise — verify: installer unit or e2e test covers both Linux selections
- [x] 3.3 Install missing `curl`/`ffmpeg` with the host package manager when possible, and fail with the missing tool name otherwise — verify: Termux fixture still installs via `pkg`, and a desktop fixture without a package manager fails naming `ffmpeg`
- [x] 3.4 Add `install.ps1` for Windows x64 with the same checksum, PATH, and wizard flow — verify: Windows installer e2e or a PowerShell fixture installs stub binaries and rejects a bad checksum
- [x] 3.5 Run the catalog wizard after install, defaulting to `gigaam/v3_e2e_ctc`, with Windows catalog root `%LOCALAPPDATA%\voxdecoder\models` — verify: non-interactive installer e2e downloads the default GigaAM entry
- [x] 3.6 Point README at the Unix and Windows one-liners and remove clone/build commands from the main page — verify: README shows `install.sh` and `install.ps1`, and build commands live in `docs/build.md`

## 4. Integration verification

- [x] 4.1 Run unit and e2e tests for CUDA gating, archive selection, Unix install, and Windows install fixtures
- [x] 4.2 If S21 is connected, run the Unix installer on Termux, install default GigaAM weights, and transcribe a WAV with `vd-gigaam run`
- [x] 4.3 If a Linux NVIDIA host is available, install the CUDA archive and run `vd-gigaam run --device cuda` on a WAV

## Workflow follow-up

- Archive the change after the project's review requirements are satisfied.
- Verify the archived result.
