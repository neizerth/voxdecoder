# Spec Delta

## Purpose

The model catalog is the download map and on-disk store for ASR model files. It keeps models separate from CLI binaries and places each model under `$VD_MODELS_DIR/<engine>/<name>/`.

## ADDED Requirements

### Requirement: Catalog root
The model catalog SHALL store models under `$VD_MODELS_DIR/<engine>/<name>/`. When `VD_MODELS_DIR` is unset on Termux, the catalog root SHALL be `$HOME/.cache/voxdecoder/models`.

#### Scenario: Explicit models root
- **WHEN** `VD_MODELS_DIR` is set
- **THEN** catalog files land under that directory

#### Scenario: Termux default root
- **WHEN** Termux has no `VD_MODELS_DIR`
- **THEN** the catalog root is `$HOME/.cache/voxdecoder/models`

### Requirement: Catalog entries
The catalog SHALL list GigaAM `v3_e2e_ctc` and Whisper `tiny`, `base`, `small`, and `large-v3-turbo`. The phone wizard SHALL omit Whisper `medium` and `large`.

#### Scenario: Listed models
- **WHEN** the catalog is listed
- **THEN** the entries include `gigaam/v3_e2e_ctc`, `whisper/tiny`, `whisper/base`, `whisper/small`, and `whisper/large-v3-turbo`

#### Scenario: Phone wizard omissions
- **WHEN** the Termux wizard shows download choices
- **THEN** Whisper `medium` and `large` are absent

### Requirement: Default wizard model
The Termux wizard SHALL default the GigaAM choice to `v3_e2e_ctc`.

#### Scenario: Default GigaAM
- **WHEN** the wizard starts with no model already chosen
- **THEN** the default GigaAM model is `v3_e2e_ctc`

### Requirement: GigaAM catalog install
A GigaAM catalog install SHALL place converted weights at `$VD_MODELS_DIR/gigaam/<name>/` using the published converted bundle. The install SHALL NOT require Python or torch.

#### Scenario: GigaAM files
- **WHEN** catalog install of `gigaam/v3_e2e_ctc` succeeds
- **THEN** `model.safetensors` and `model.json` exist under `$VD_MODELS_DIR/gigaam/v3_e2e_ctc/`
- **AND** `tokenizer.model` exists because that model needs a tokenizer

### Requirement: Whisper catalog download
A Whisper catalog download SHALL store the published safetensors files under `$VD_MODELS_DIR/whisper/<name>/`. That download SHALL NOT claim that Whisper transcription is available.

#### Scenario: Whisper files only
- **WHEN** catalog install of `whisper/tiny` succeeds
- **THEN** the Whisper files exist under `$VD_MODELS_DIR/whisper/tiny/`
- **AND** the product still has no `vd-whisper` transcription CLI

### Requirement: Catalog checksum
A catalog download SHALL verify the published SHA-256 of each fetched archive or file before treating the model as installed.

#### Scenario: Checksum mismatch
- **WHEN** a downloaded catalog artifact fails SHA-256 verification
- **THEN** the model is not marked installed
- **AND** the failure names the checksum mismatch

### Requirement: Catalog stays off CLI archive
Catalog model files SHALL stay out of the Android CLI release archive.

#### Scenario: Lite archive
- **WHEN** the Android CLI archive is unpacked
- **THEN** it contains binaries
- **AND** it does not contain GigaAM or Whisper weights
