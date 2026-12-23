# Spec Delta

## ADDED Requirements

### Requirement: Native install without compile
A user on Termux, Linux, macOS, or Windows MUST be able to install VoxDecoder from the GitHub Release bootstrap without cloning the workspace or compiling on that machine.

#### Scenario: Unix bootstrap
- **WHEN** a Termux, Linux, or macOS user runs the documented Unix installer
- **THEN** the matching CLI binaries are installed
- **AND** the install does not require `rust`, `clang`, or `git`

#### Scenario: Windows bootstrap
- **WHEN** a Windows user runs the documented Windows installer
- **THEN** the Windows CLI binaries are installed
- **AND** the install does not require a local compile
