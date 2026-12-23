# Spec Delta

## ADDED Requirements

### Requirement: Termux install without compile
A Termux user MUST be able to install VoxDecoder from the GitHub Release bootstrap without cloning the workspace or compiling on the phone.

#### Scenario: Phone bootstrap
- **WHEN** a Termux user runs the documented one-line installer
- **THEN** the Android CLI binaries are installed
- **AND** the install does not require `rust`, `clang`, or `git`

### Requirement: Capability map model-catalog
The `model-catalog` capability MUST own the ASR model download map and `$VD_MODELS_DIR` layout in `openspec/specs/model-catalog/spec.md`.

#### Scenario: Catalog lookup
- **WHEN** a change needs model download or catalog layout behavior
- **THEN** the owning contract is `openspec/specs/model-catalog/spec.md`

### Requirement: Whisper catalog is files only
Catalog download of Whisper files MUST NOT create a `vd-whisper` capability spec. `vd-whisper` MUST remain reserved.

#### Scenario: Whisper files without CLI
- **WHEN** Whisper catalog files are installed
- **THEN** `vd-whisper` is still reserved
- **AND** no `openspec/specs/vd-whisper/spec.md` contract is claimed
