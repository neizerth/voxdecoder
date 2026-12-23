# Tasks

## 1. Published weights

- [x] 1.1 Convert `v3_e2e_ctc` with `scripts/convert_ckpt.py` and pack `gigaam-v3_e2e_ctc-safetensors.tar.gz` containing `model.safetensors`, `model.json`, and `tokenizer.model` — verify: archive lists those three files
- [x] 1.2 Record the bundle SHA-256 and a default weights base URL in the `vd-gigaam` catalog, with `VD_GIGAAM_WEIGHTS_BASE` override — verify: catalog unit test resolves the default URL and the env override
- [x] 1.3 Publish the `v3_e2e_ctc` bundle to the chosen host — verify: HTTP GET of the catalog URL returns the archive whose SHA-256 matches the catalog
- [x] 1.4 Document maintainer convert and publish in `src/cli/transcribe/vd-gigaam/scripts/README.md` — verify: the documented convert command writes the three bundle files

## 2. Install without torch

- [x] 2.1 Change `vd-gigaam install` to fetch, checksum, and unpack the published bundle into `download_root/{name}/` before any `.ckpt` convert — verify: install test with a local `VD_GIGAAM_WEIGHTS_BASE` writes `model.safetensors` and `model.json` and never spawns Python
- [x] 2.2 Keep `.ckpt` convert as fallback only when the published bundle is unavailable and a convert environment exists — verify: fallback test converts when the bundle URL fails and convert tooling is present
- [x] 2.3 Fail install with missing converted SafeTensors and no torch instruction when neither bundle nor convert environment exists — verify: error text names converted SafeTensors and does not mention torch
- [x] 2.4 Keep already-installed and `--force` behavior against the published bundle — verify: second install is a no-op; `--force` re-fetches the bundle
- [x] 2.5 Update `cli.md` and `README.md` so user install is binary plus published weights — verify: docs no longer require torch for a normal `install`

## 3. Termux device and audio

- [x] 3.1 Gate CUDA and FlashAttention off for `target_os = "android"` and Termux runtime detection; make `auto` select CPU — verify: Android/Termux unit or cfg test rejects `--device cuda` and resolves `auto` to CPU
- [x] 3.2 Make non-WAV `vd-gigaam` decode use `$VD_FFMPEG` or `ffmpeg` on `PATH`, and name missing `ffmpeg` in the error — verify: decode test fails with an error that contains `ffmpeg` when the binary is absent
- [x] 3.3 Keep Termux default models directory at `~/.cache/gigaam` unless XDG or an override is set — verify: path unit test with Termux-like env returns `~/.cache/gigaam`
- [x] 3.4 Document Termux `vd-gigaam` device and ffmpeg rules in `cli.md` — verify: docs list CPU/`auto` only and `pkg install ffmpeg`

## 4. Termux build and Runtime stack

- [x] 4.1 Spike-compile `vd-gigaam`, `vd-preprocess`, `vd-pipeline`, `vd-srv`, and `vd-audio` for the Termux/Android target — verify: `cargo check` for those packages succeeds or remaining `cfg` errors are listed and fixed in this group
- [x] 4.2 Keep `vd-srv` auto transport as a Unix domain socket on Termux — verify: transport selection test or cfg path chooses UDS for Android/Termux
- [x] 4.3 Confirm `vd-preprocess` uses Termux `ffmpeg` via `$VD_FFMPEG` or `PATH` and names it when missing — verify: missing-ffmpeg error contains `ffmpeg`
- [x] 4.4 Document Termux packages and build (`rust`, `clang`, `ffmpeg`, `git`, CPU workspace build) — verify: the documented package and build commands are complete enough to follow on Termux

## 5. Integration Verification

- [x] 5.1 On Termux, run `vd-gigaam install v3_e2e_ctc` with no Python and confirm converted SafeTensors land in the models directory
- [x] 5.2 On Termux, transcribe a WAV and an `.ogg` with `vd-gigaam run` after `pkg install ffmpeg`
- [x] 5.3 On Termux, start `vd-srv`, submit with `vd-audio`, and confirm the Job runs through the local Runtime

## Workflow follow-up

- Archive the change after the project's review requirements are satisfied.
- Verify the archived result.
