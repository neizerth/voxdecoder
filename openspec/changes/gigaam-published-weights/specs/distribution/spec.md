# Spec Delta

## ADDED Requirements

### Requirement: Termux native host
A native Termux build on Android aarch64 MUST come from the same workspace and MUST be CPU-only.

#### Scenario: Termux build
- **WHEN** the product is built for Termux on an aarch64 Android device
- **THEN** the binaries come from the one workspace
- **AND** Metal and CUDA are not part of that build

## MODIFIED Requirements

### Requirement: How platforms differ
Platform differences MUST be expressed only as Cargo features, conditional compilation, or runtime backend selection.

#### Scenario: No second codebase
- **WHEN** macOS, Linux, Windows, Termux, or a container build needs different acceleration
- **THEN** the difference is a Cargo feature, a `cfg` gate, or a runtime backend
- **AND** it is not a forked tree

### Requirement: Native versus container products
A native build MUST target the host operating system, and a container build MUST target Linux only.

#### Scenario: Native hosts
- **WHEN** the build is native
- **THEN** the target is macOS, Linux, Windows, or Android Termux

#### Scenario: Docker target
- **WHEN** the build is a Docker image
- **THEN** the target is Linux
