# Spec Delta

## ADDED Requirements

### Requirement: Termux CLI release archive
A GitHub Release MUST publish a lite Android aarch64 CLI archive for Termux. That archive MUST contain the Termux Runtime and capability binaries and MUST NOT contain model weights.

#### Scenario: Android archive present
- **WHEN** a Termux CLI Release is published
- **THEN** the Release contains an Android aarch64 archive
- **AND** that archive unpacks to the Termux binaries
- **AND** GigaAM and Whisper weights are absent from the archive

### Requirement: Weights stay on a separate tag
GigaAM converted bundles MUST stay on the `gigaam-weights` Release tag. A versioned CLI Release MUST NOT be the only host for those weights.

#### Scenario: Separate channels
- **WHEN** a user installs Termux binaries and then installs `v3_e2e_ctc`
- **THEN** the binaries come from the CLI Release
- **AND** the weights come from the `gigaam-weights` channel

### Requirement: Termux bootstrap installer
The Termux bootstrap MUST be `install-termux.sh` on the latest CLI Release. After `pkg install -y curl`, the documented one-line install MUST fetch that script and run it.

#### Scenario: One-line start
- **WHEN** Termux runs `pkg install -y curl` and then the documented `curl` of `install-termux.sh`
- **THEN** the installer starts without a local clone or Rust toolchain

### Requirement: Installer packages
`install-termux.sh` MUST install Termux `curl` and `ffmpeg` when they are missing.

#### Scenario: Missing packages
- **WHEN** the installer runs and `curl` or `ffmpeg` is absent
- **THEN** it installs those packages with `pkg`

### Requirement: Installer places binaries
`install-termux.sh` MUST download the Android CLI archive, verify its SHA-256, and place the binaries on the Termux user path.

#### Scenario: Fresh binary install
- **WHEN** the installer finishes on a Termux host with network access
- **THEN** `vd-gigaam`, `vd-srv`, and `vd-audio` are runnable from that install
- **AND** no on-device compile ran

### Requirement: Installer wizard
After binaries are in place, `install-termux.sh` MUST run a model wizard that can download a catalog model.

#### Scenario: Wizard download
- **WHEN** the operator accepts the wizard default
- **THEN** the catalog installs GigaAM `v3_e2e_ctc`

### Requirement: Termux CLI checksum
The Termux CLI archive MUST be verified with SHA-256 before binaries are installed.

#### Scenario: Bad archive hash
- **WHEN** the downloaded Android archive fails SHA-256 verification
- **THEN** the installer does not replace the Termux binaries
- **AND** the failure names the checksum mismatch
