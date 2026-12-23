# Spec Delta

## ADDED Requirements

### Requirement: Zstd published bundle
The published converted GigaAM bundle SHALL be a `tar.zst` archive named `gigaam-{name}-safetensors.tar.zst`. The archive SHALL contain `model.safetensors` and `model.json`, plus `tokenizer.model` when that catalog model needs a tokenizer.

#### Scenario: CTC zstd bundle
- **WHEN** a converted bundle for `v3_e2e_ctc` is published
- **THEN** the file name is `gigaam-v3_e2e_ctc-safetensors.tar.zst`
- **AND** it contains `model.safetensors`, `model.json`, and `tokenizer.model`

### Requirement: In-process zstd unpack
`vd-gigaam install` SHALL unpack the published `tar.zst` bundle in-process. The install SHALL NOT require a host `zstd` binary, Python, or torch.

#### Scenario: Termux zstd install
- **WHEN** Termux runs `vd-gigaam install v3_e2e_ctc` with no `zstd` package and no Python
- **THEN** install writes `model.safetensors` and `model.json` under the models directory
- **AND** a later `run` can load those converted weights

#### Scenario: Missing host zstd
- **WHEN** `zstd` is absent from `PATH` and the published bundle is reachable
- **THEN** install still unpacks the bundle

### Requirement: Zstd bundle checksum
`vd-gigaam install` SHALL verify the SHA-256 of the published `tar.zst` bundle before unpacking it.

#### Scenario: Zstd checksum mismatch
- **WHEN** the downloaded `tar.zst` hash does not match the catalog SHA-256
- **THEN** install fails
- **AND** converted weights from that download are not installed
