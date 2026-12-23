# Tasks

## 1. Zstd GigaAM bundle

- [x] 1.1 Change the catalog bundle name to `gigaam-{name}-safetensors.tar.zst` and keep a gzip fallback URL — verify: catalog unit test resolves the `.tar.zst` name and still knows the old `.tar.gz` fallback
- [x] 1.2 Unpack published `tar.zst` in-process in `vd-gigaam install` without a host `zstd` binary — verify: install unit test writes `model.safetensors` from a zstd fixture while `zstd` is absent from `PATH`
- [x] 1.3 Verify SHA-256 of the zstd bundle before unpack and fail closed on mismatch — verify: checksum unit test refuses a bad zstd archive and does not install converted weights
- [x] 1.4 Pack `v3_e2e_ctc` as `tar.zst`, record the new SHA-256, and publish it on `gigaam-weights` — verify: HTTP GET of the catalog zstd URL returns an archive whose SHA-256 matches the catalog
- [x] 1.5 Update `cli.md`, `scripts/README.md`, and install e2e fixtures from `tar.gz` to `tar.zst` — verify: docs name `.tar.zst`, and `vd-gigaam` e2e install from a local zstd fixture succeeds

## 2. Model catalog

- [x] 2.1 Add the catalog map for `gigaam/v3_e2e_ctc` and Whisper `tiny`, `base`, `small`, and `large-v3-turbo` under `$VD_MODELS_DIR/<engine>/<name>/` — verify: unit test lists those five entries and omits Whisper `medium` and `large` from the phone wizard set
- [x] 2.2 Resolve Termux default catalog root to `$HOME/.cache/voxdecoder/models` when `VD_MODELS_DIR` is unset — verify: path unit test with Termux-like env returns that default
- [x] 2.3 Install GigaAM catalog entries through published-bundle `vd-gigaam install` into `$VD_MODELS_DIR/gigaam/<name>/` — verify: catalog e2e with a local zstd fixture writes `model.safetensors` under `gigaam/v3_e2e_ctc/`
- [x] 2.4 Download Whisper safetensors files into `$VD_MODELS_DIR/whisper/<name>/` and record Hugging Face file lists plus SHA-256 — verify: catalog e2e with a local fixture writes Whisper files and does not add a `vd-whisper` binary
- [x] 2.5 Fail catalog download on SHA-256 mismatch — verify: catalog test with a bad hash leaves the model unmarked as installed

## 3. Android CLI Release and Termux installer

- [x] 3.1 Cross-compile the Termux Runtime set for `aarch64-linux-android` and pack `voxdecoder-android-aarch64.tar.gz` without model weights — verify: archive lists the Termux binaries and contains no `.safetensors` files
- [x] 3.2 Add CI that builds that archive, writes `checksums.txt`, and attaches `install-termux.sh` on a versioned GitHub Release — verify: workflow file builds the Android archive and names those three Release assets
- [x] 3.3 Write `install-termux.sh` to install missing `curl`/`ffmpeg`, verify the archive SHA-256, and place binaries in `$PREFIX/bin` — verify: installer e2e against a local HTTP fixture installs runnable stub or host binaries and rejects a bad checksum
- [x] 3.4 Run the model wizard after binary install, defaulting to `gigaam/v3_e2e_ctc` — verify: non-interactive installer e2e with `VD_INSTALL_MODEL=gigaam/v3_e2e_ctc` downloads that catalog entry
- [x] 3.5 Document the Termux one-liner in README, including `pkg install -y curl` before `curl .../install-termux.sh | bash` — verify: README Termux section no longer requires clone, `rust`, or `./scripts/build.sh --cpu` for the user install path

## 4. Integration Verification

- [x] 4.1 Run unit and e2e tests for zstd install, catalog download, and the Termux installer fixture
- [x] 4.2 If S21 is connected, run the Termux installer path, install default GigaAM weights, and transcribe a WAV with `vd-gigaam run`

## Workflow follow-up

- Archive the change after the project's review requirements are satisfied.
- Verify the archived result.
