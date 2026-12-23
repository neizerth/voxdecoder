# Spec Delta

## MODIFIED Requirements

### Requirement: Automatic transport selection
Automatic transport selection MUST use a Unix domain socket on Linux, macOS, and Termux, and TCP `127.0.0.1:7701` on Windows. Named Pipe is not shipped.

#### Scenario: Linux and macOS
- **WHEN** transport is `auto` on Linux or macOS
- **THEN** the transport is a Unix domain socket

#### Scenario: Termux auto
- **WHEN** transport is `auto` on Termux
- **THEN** the transport is a Unix domain socket

#### Scenario: Windows
- **WHEN** transport is `auto` on Windows
- **THEN** the transport is TCP `127.0.0.1:7701`

#### Scenario: Overrides
- **WHEN** the operator overrides transport
- **THEN** the shipped values are `--transport uds` and `--transport tcp`
- **AND** config may set `transport.type` to `auto`

#### Scenario: Native clients
- **WHEN** Desktop, `vd-pipeline`, `vd-meeting`, or `vd-mcp` connects with defaults
- **THEN** they use auto transport: a Unix domain socket on Linux, macOS, and Termux, and TCP `127.0.0.1:7701` on Windows

### Requirement: Platform behavior
Behavior MUST be identical on Windows, Linux, macOS, and Termux, with no platform-specific services required. Windows transport is TCP `127.0.0.1:7701`. Named Pipe is not shipped.

#### Scenario: Same behavior
- **WHEN** README platform support is applied
- **THEN** behavior is identical on Windows, Linux, macOS, and Termux
- **AND** no platform-specific service is required
