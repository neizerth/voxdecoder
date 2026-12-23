# Spec Delta

## ADDED Requirements

### Requirement: CUDA binary gate
`vd-gigaam` SHALL offer CUDA only when the binary is built with the cuda feature and the host is not Termux. A CPU binary SHALL reject `--device cuda`.

#### Scenario: CPU Linux binary
- **WHEN** a Linux CPU `vd-gigaam` receives `--device cuda`
- **THEN** the process rejects that device

#### Scenario: CUDA Linux binary
- **WHEN** a Linux CUDA `vd-gigaam` receives `--device cuda` on a host with a usable NVIDIA GPU
- **THEN** that device is selected

### Requirement: CUDA auto fallback
On a CUDA-featured binary, `--device auto` SHALL use CUDA when the device opens and SHALL use CPU when CUDA is unavailable.

#### Scenario: CUDA auto with GPU
- **WHEN** a CUDA-featured `vd-gigaam` resolves `--device auto` and CUDA opens
- **THEN** the selected device is CUDA

#### Scenario: CUDA auto without GPU
- **WHEN** a CUDA-featured `vd-gigaam` resolves `--device auto` and CUDA does not open
- **THEN** the selected device is CPU

## MODIFIED Requirements

### Requirement: Device selection
`vd-gigaam` SHALL default `--device` to `auto` and accept `cpu`, `cuda`, or `auto`, with `auto` using Metal where available. CUDA SHALL be accepted only by a cuda-featured binary on a non-Termux host. On Termux, accepted devices SHALL be `cpu` and `auto`, and `auto` SHALL use CPU.

#### Scenario: Explicit device
- **WHEN** the operator passes `--device cuda` or `--device cpu`
- **THEN** that device is selected when the binary and host allow it

#### Scenario: Termux auto device
- **WHEN** Termux resolves `--device auto`
- **THEN** the selected device is CPU
