# Spec Delta

## ADDED Requirements

### Requirement: Published converted bundle
A published catalog bundle SHALL contain `model.safetensors` and `model.json`, plus `tokenizer.model` when that catalog model needs a tokenizer.

#### Scenario: CTC bundle contents
- **WHEN** a converted bundle for `v3_e2e_ctc` is published
- **THEN** it contains `model.safetensors` and `model.json`
- **AND** it contains `tokenizer.model` because that catalog name needs a tokenizer

### Requirement: Install fetches published weights
`vd-gigaam install` SHALL install a catalog model from the published converted bundle and SHALL NOT require Python or torch for that install.

#### Scenario: Fresh install without Python
- **WHEN** the operator runs `vd-gigaam install v3_e2e_ctc` on a host with no Python and no torch
- **THEN** install writes `download_root/v3_e2e_ctc/model.safetensors` and `model.json`
- **AND** a later `run` can load those converted weights

#### Scenario: Termux install
- **WHEN** `vd-gigaam install` runs under Termux and the published bundle is reachable
- **THEN** install completes without converting a `.ckpt`

### Requirement: Maintainer convert fallback
When a published converted bundle is unavailable, `vd-gigaam install` SHALL convert a catalog `.ckpt` only if a local convert environment is present.

#### Scenario: Maintainer convert
- **WHEN** the published bundle cannot be fetched and `convert_ckpt.py` plus a Python with convert dependencies are available
- **THEN** install downloads or reuses the `.ckpt` and writes converted SafeTensors under `download_root/{name}/`

### Requirement: Install fails without converted weights
When converted weights are missing and neither a published bundle nor a convert environment is available, `vd-gigaam install` SHALL fail and SHALL name the missing converted weights. The failure text SHALL NOT instruct the operator to install torch.

#### Scenario: Termux missing bundle
- **WHEN** install runs with no published bundle, no converted SafeTensors, and no convert environment
- **THEN** install fails
- **AND** the error names the missing converted SafeTensors
- **AND** the error does not tell the operator to install torch

### Requirement: Termux CPU device
On Termux, `vd-gigaam` SHALL run on CPU. `auto` SHALL select CPU. CUDA and FlashAttention SHALL NOT be offered as Termux devices.

#### Scenario: Termux auto
- **WHEN** `vd-gigaam run` uses `--device auto` under Termux
- **THEN** the device is CPU

#### Scenario: Termux CUDA rejected
- **WHEN** the operator passes `--device cuda` under Termux
- **THEN** the process rejects that device

### Requirement: Termux non-WAV decode
On Termux, `vd-gigaam run` SHALL decode non-WAV input with `ffmpeg` from `$VD_FFMPEG` or `PATH`. WAV SHALL still decode without ffmpeg.

#### Scenario: Termux ogg
- **WHEN** Termux `run` receives an `.ogg` file and `ffmpeg` is available
- **THEN** the file is decoded and transcribed

#### Scenario: Termux missing ffmpeg
- **WHEN** Termux `run` receives a non-WAV file and `ffmpeg` is missing
- **THEN** the process fails the decode
- **AND** the error names the missing `ffmpeg`

## MODIFIED Requirements

### Requirement: Device selection
`vd-gigaam` SHALL default `--device` to `auto` and accept `cpu`, `cuda`, or `auto`, with `auto` using Metal where available. On Termux, accepted devices SHALL be `cpu` and `auto`, and `auto` SHALL use CPU.

#### Scenario: Explicit device
- **WHEN** the operator passes `--device cuda` or `--device cpu`
- **THEN** that device is selected

#### Scenario: Termux auto device
- **WHEN** Termux resolves `--device auto`
- **THEN** the selected device is CPU

### Requirement: Models directory
`vd-gigaam` SHALL default the models directory to `~/.cache/gigaam` on Linux, macOS, and Termux, `$XDG_CACHE_HOME/gigaam` when XDG is set on Linux or Termux, and `%LOCALAPPDATA%\gigaam` on Windows, overridable by `VD_GIGAAM_MODELS_DIR`, `config set download_root`, or `--download-root`.

#### Scenario: Empty config download root
- **WHEN** config `download_root` is empty and no environment or flag override is set
- **THEN** the GigaAM cache path for the platform is used

#### Scenario: Termux default cache
- **WHEN** Termux has no models-directory override
- **THEN** the default models directory is `~/.cache/gigaam`

### Requirement: Install models
`vd-gigaam install` SHALL install one catalog model, or every catalog model with `--all`, into the checkpoint directory from the published converted bundle, re-downloading when `--force` is set. Convert of a `.ckpt` remains a fallback when the published bundle is unavailable and a local convert environment exists.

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

#### Scenario: Force reinstall
- **WHEN** `--force` is set and converted SafeTensors are already present
- **THEN** install fetches the published converted bundle again

### Requirement: Checkpoint layout
`vd-gigaam` SHALL treat `download_root/{name}/model.safetensors` plus `model.json` as the run-ready catalog layout. `vd-gigaam` SHALL still accept a catalog `.ckpt` stored in `download_root` as `{name}.ckpt` for maintainer convert. A local `.pt` finetune is resolved by path as `cli.md` describes.

#### Scenario: Foreign mel filters
- **WHEN** weights from another family store their own mel filters
- **THEN** those filters are not copied into the GigaAM path

#### Scenario: Run-ready layout
- **WHEN** `download_root/{name}/model.safetensors` and `model.json` are present
- **THEN** `run` loads that converted model without converting a `.ckpt`
