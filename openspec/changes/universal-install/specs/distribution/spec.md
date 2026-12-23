# Spec Delta

## ADDED Requirements

### Requirement: Native CLI release archives
A versioned GitHub Release MUST publish lite CLI archives for Android aarch64, Linux x86_64 CPU, Linux x86_64 CUDA, macOS aarch64, macOS x86_64, and Windows x64. Each archive MUST contain that host's CLI binaries and MUST NOT contain model weights.

#### Scenario: Release archives present
- **WHEN** a versioned CLI Release is published
- **THEN** those six archives are present
- **AND** GigaAM and Whisper weights are absent from every archive

### Requirement: Weights stay on a separate tag
GigaAM converted bundles MUST stay on the `gigaam-weights` Release tag. A versioned CLI Release MUST NOT be the only host for those weights.

#### Scenario: Separate channels
- **WHEN** a user installs CLI binaries and then installs `v3_e2e_ctc`
- **THEN** the binaries come from the CLI Release
- **AND** the weights come from the `gigaam-weights` channel

### Requirement: Unix bootstrap installer
The Unix bootstrap MUST be `install.sh` on the latest CLI Release. The documented one-line install MUST fetch that script and run it on Termux, Linux, and macOS. `install-termux.sh` MUST NOT remain the documented bootstrap.

#### Scenario: Unix one-line start
- **WHEN** a Termux, Linux, or macOS user runs the documented `curl` of `install.sh`
- **THEN** the installer starts without a local clone or Rust toolchain

### Requirement: Windows bootstrap installer
The Windows bootstrap MUST be `install.ps1` on the latest CLI Release. Native Windows MUST use that script and MUST NOT require the Unix `install.sh`.

#### Scenario: Windows start
- **WHEN** a Windows user runs the documented `install.ps1`
- **THEN** the installer starts without a local clone or Rust toolchain

### Requirement: Installer host packages
The bootstrap MUST install `curl` and `ffmpeg` when they are missing and a host package manager can install them. If no package manager can install a missing tool, the installer MUST fail and name that tool.

#### Scenario: Termux missing packages
- **WHEN** Termux runs the installer and `curl` or `ffmpeg` is absent
- **THEN** it installs those packages with `pkg`

#### Scenario: Desktop missing ffmpeg
- **WHEN** Linux or macOS runs the installer, `ffmpeg` is absent, and no package manager install succeeds
- **THEN** the installer fails
- **AND** the failure names `ffmpeg`

### Requirement: Installer places binaries
The bootstrap MUST download the archive for the current host, verify its SHA-256, and place the binaries on that host's user path.

#### Scenario: Fresh binary install
- **WHEN** the installer finishes on a supported host with network access
- **THEN** `vd-gigaam`, `vd-srv`, and `vd-audio` are runnable from that install
- **AND** no on-device compile ran

### Requirement: Linux CUDA archive selection
On Linux x86_64 the installer MUST select the CUDA archive when an NVIDIA GPU is present and MUST select the CPU archive otherwise.

#### Scenario: NVIDIA Linux
- **WHEN** the installer runs on Linux x86_64 and an NVIDIA GPU is present
- **THEN** it downloads the Linux CUDA archive

#### Scenario: CPU Linux
- **WHEN** the installer runs on Linux x86_64 and no NVIDIA GPU is present
- **THEN** it downloads the Linux CPU archive

### Requirement: Installer wizard
After binaries are in place, the bootstrap MUST run a model wizard that can download a catalog model. The default choice MUST be GigaAM `v3_e2e_ctc`.

#### Scenario: Wizard download
- **WHEN** the operator accepts the wizard default
- **THEN** the catalog installs GigaAM `v3_e2e_ctc`

### Requirement: CLI archive checksum
Every CLI archive MUST be verified with SHA-256 from `checksums.txt` before binaries are installed.

#### Scenario: Bad archive hash
- **WHEN** the downloaded CLI archive fails SHA-256 verification
- **THEN** the installer does not replace the installed binaries
- **AND** the failure names the checksum mismatch

### Requirement: Catalog stays off CLI archives
Catalog model files MUST stay out of every CLI release archive.

#### Scenario: Lite archive
- **WHEN** any published CLI archive is unpacked
- **THEN** it contains binaries
- **AND** it does not contain GigaAM or Whisper weights

### Requirement: Desktop catalog root
When `VD_MODELS_DIR` is unset, the installer catalog root MUST be `$HOME/.cache/voxdecoder/models` on Termux, Linux, and macOS, and `%LOCALAPPDATA%\voxdecoder\models` on Windows.

#### Scenario: Windows default root
- **WHEN** Windows runs the installer with no `VD_MODELS_DIR`
- **THEN** catalog files land under `%LOCALAPPDATA%\voxdecoder\models`

## MODIFIED Requirements

### Requirement: Acceleration features
Platform acceleration MUST be enabled with Cargo features, with `metal` wired to `candle-core/metal` and `candle-nn/metal`, with `cuda` wired to `candle-core/cuda` and `candle-nn/cuda`, and with `rocm` empty until wired.

#### Scenario: Metal feature
- **WHEN** the metal feature is enabled
- **THEN** it enables `candle-core/metal` and `candle-nn/metal`

#### Scenario: CUDA feature not wired
- **WHEN** the cuda feature is enabled
- **THEN** it enables `candle-core/cuda` and `candle-nn/cuda`
- **AND** the build matrix still lists Linux plus CUDA as a supported platform row

#### Scenario: CUDA feature wired
- **WHEN** the cuda feature is enabled
- **THEN** it enables `candle-core/cuda` and `candle-nn/cuda`

#### Scenario: ROCm feature not wired
- **WHEN** the documented Cargo features are read
- **THEN** `rocm` is an empty feature until it is wired

### Requirement: Isolated platform code
Platform-specific code MUST stay behind feature and target gates such as `feature = "metal"`, `feature = "cuda"`, and `target_os = "macos"`.

#### Scenario: Metal module
- **WHEN** code is macOS Metal specific
- **THEN** it is gated by the metal feature and `target_os = "macos"`

#### Scenario: CUDA module
- **WHEN** code is CUDA specific
- **THEN** it is gated by the cuda feature

### Requirement: Build script selects the host
`scripts/build.sh` MUST detect the host and select features, so developers do not pass platform feature flags for the default build. A CUDA build MUST require an explicit CUDA request.

#### Scenario: macOS build
- **WHEN** the host is macOS
- **THEN** the script runs `cargo build --release` with `--features vd-gigaam/metal`

#### Scenario: Linux build
- **WHEN** the host is Linux
- **THEN** the script runs `cargo build --release` without that Metal feature

#### Scenario: Windows build
- **WHEN** the host is Windows
- **THEN** the script runs `cargo build --release` through CI or the native toolchain

#### Scenario: Docker build
- **WHEN** the build is Docker
- **THEN** it runs `./scripts/build.sh --cpu` on Linux with no Metal

#### Scenario: CUDA build
- **WHEN** a developer requests a CUDA build on Linux
- **THEN** the script builds with the `vd-gigaam` cuda feature

### Requirement: CI platform matrix
CI MUST build every supported platform independently, and each job MUST select its own features so the artifacts are native binaries. Release CI MUST also build the Linux CUDA archive and the Android aarch64 archive.

#### Scenario: Ubuntu job
- **WHEN** the Ubuntu job runs
- **THEN** it runs `cargo build --release` through `scripts/build.sh --cpu`

#### Scenario: macOS job
- **WHEN** the macOS job runs
- **THEN** it runs `cargo build --release` with Metal through `scripts/build.sh`

#### Scenario: Windows job
- **WHEN** the Windows job runs
- **THEN** it runs `cargo build --release`

#### Scenario: CUDA release job
- **WHEN** a versioned CLI Release is built
- **THEN** CI builds the Linux x86_64 CUDA archive with the cuda feature
