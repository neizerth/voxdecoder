# Distribution Specification

## Purpose

Native and container builds are different products from one workspace, and images are selected by process role. ADR 0002 status is “Accepted” and supplies the build matrix. ADR 0003 status is “Proposed”; its install, update, and release-channel rules are not a shipped updater. docs/runtime.md supplies the current image layout. Sources: docs/adr/0002-build-and-container-strategy.md, docs/adr/0003-distribution-and-update-strategy.md, docs/runtime.md.

## Requirements

### Requirement: One workspace

All binaries MUST be built from the same workspace, and there MUST be no platform-specific fork.

#### Scenario: Shared source tree

- **WHEN** a binary is built for any supported platform
- **THEN** it comes from that one workspace
- **AND** platform differences are not a separate codebase

### Requirement: How platforms differ

Platform differences MUST be expressed only as Cargo features, conditional compilation, or runtime backend selection.

#### Scenario: No second codebase

- **WHEN** macOS, Linux, Windows, or a container build needs different acceleration
- **THEN** the difference is a Cargo feature, a `cfg` gate, or a runtime backend
- **AND** it is not a forked tree

### Requirement: Native versus container products

A native build MUST target the host operating system, and a container build MUST target Linux only.

#### Scenario: Native hosts

- **WHEN** the build is native
- **THEN** the target is macOS, Linux, or Windows

#### Scenario: Docker target

- **WHEN** the build is a Docker image
- **THEN** the target is Linux

### Requirement: Metal stays native

Metal MUST remain a native macOS feature, and a container image MUST NOT be expected to provide Metal.

#### Scenario: Container build

- **WHEN** an image is built
- **THEN** Metal is not part of that image

#### Scenario: Native macOS

- **WHEN** the host is native macOS
- **THEN** Metal remains available as a native feature

### Requirement: Backend names

Every compute-heavy capability MUST expose the runtime backends `auto`, `cpu`, `metal`, `cuda`, and `rocm`.

#### Scenario: Named backends

- **WHEN** a compute-heavy capability selects a backend
- **THEN** the accepted names are `auto`, `cpu`, `metal`, `cuda`, and `rocm`

#### Scenario: Config shape

- **WHEN** backend selection is written in config
- **THEN** the documented shape is `backend.type`

### Requirement: Auto backend

The `auto` backend MUST select the best backend available on the current machine.

#### Scenario: Apple Silicon

- **WHEN** `auto` runs on macOS Apple Silicon
- **THEN** the documented typical choice is Metal

#### Scenario: NVIDIA Linux

- **WHEN** `auto` runs on Linux with NVIDIA
- **THEN** the documented typical choice is CUDA

#### Scenario: Other Linux

- **WHEN** `auto` runs on Linux without that NVIDIA selection
- **THEN** the documented typical choice is CPU

#### Scenario: Windows

- **WHEN** `auto` runs on Windows
- **THEN** the documented typical choice is CPU

### Requirement: Backend is not Job semantics

The backend MUST be a runtime concern and MUST NOT be part of Job semantics.

#### Scenario: Same Job

- **WHEN** the same Job runs on two machines
- **THEN** Job meaning stays the same
- **AND** only the runtime backend may differ

### Requirement: Device flag today

Today the CLI flag MUST be `--device` with values `metal`, `cuda`, `cpu`, or `auto`, and renaming it to `--backend` MUST remain later work.

#### Scenario: Current flag

- **WHEN** `vd-gigaam run` selects a backend today
- **THEN** the flag is `--device metal`, `--device cuda`, `--device cpu`, or `--device auto`

#### Scenario: Future name

- **WHEN** docs show `vd-gigaam run --backend metal`
- **THEN** that name is the unification target
- **AND** ADR 0002 says naming unifies over time

### Requirement: Acceleration features

Platform acceleration MUST be enabled with Cargo features, with `metal` wired to `candle-core/metal` and `candle-nn/metal`, and with `cuda` and `rocm` empty until wired.

#### Scenario: Metal feature

- **WHEN** the metal feature is enabled
- **THEN** it enables `candle-core/metal` and `candle-nn/metal`

#### Scenario: CUDA feature not wired

- **WHEN** the documented Cargo features are read
- **THEN** `cuda` is an empty feature until it is wired
- **AND** the build matrix still lists Linux plus CUDA as a supported platform row

#### Scenario: ROCm feature not wired

- **WHEN** the documented Cargo features are read
- **THEN** `rocm` is an empty feature until it is wired

### Requirement: Per-capability features

Each capability MUST enable only the Cargo features it needs.

#### Scenario: Unused acceleration

- **WHEN** a capability does not need a platform feature
- **THEN** that feature stays off for that capability

### Requirement: Isolated platform code

Platform-specific code MUST stay behind feature and target gates such as `feature = "metal"` and `target_os = "macos"`.

#### Scenario: Metal module

- **WHEN** code is macOS Metal specific
- **THEN** it is gated by the metal feature and `target_os = "macos"`

### Requirement: Portable business logic

Business logic MUST remain platform-independent.

#### Scenario: Shared logic

- **WHEN** business logic is compiled
- **THEN** it is not placed in a platform-specific gate

### Requirement: Build script selects the host

`scripts/build.sh` MUST detect the host and select features, so developers do not pass platform feature flags for the default build.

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

### Requirement: Host build command

`npm run build` MUST apply host defaults, including Metal on macOS.

#### Scenario: macOS npm build

- **WHEN** a developer runs `npm run build` on macOS
- **THEN** the build uses the host default, which is Metal

### Requirement: CPU build command

`npm run build:cpu` MUST force CPU features and MUST match the Docker feature set.

#### Scenario: CPU parity

- **WHEN** a developer runs `npm run build:cpu`
- **THEN** CPU features are forced
- **AND** that feature set matches Docker

### Requirement: CI platform matrix

CI MUST build every supported platform independently, and each job MUST select its own features so the artifacts are native binaries.

#### Scenario: Ubuntu job

- **WHEN** the Ubuntu job runs
- **THEN** it runs `cargo build --release` through `scripts/build.sh --cpu`

#### Scenario: macOS job

- **WHEN** the macOS job runs
- **THEN** it runs `cargo build --release` with Metal through `scripts/build.sh`

#### Scenario: Windows job

- **WHEN** the Windows job runs
- **THEN** it runs `cargo build --release`

### Requirement: Support matrix

The accepted support matrix MUST be macOS Apple Silicon native with Metal and no Docker image, macOS Intel native with CPU and no Docker image, Linux x86_64 native and Docker with CPU, Linux plus CUDA native and Docker with CUDA, and Windows native with CPU and no Docker image.

#### Scenario: Apple Silicon

- **WHEN** the platform is macOS Apple Silicon
- **THEN** native build is supported, Docker is not, and the backend is Metal

#### Scenario: macOS Intel

- **WHEN** the platform is macOS Intel
- **THEN** native build is supported, Docker is not, and the backend is CPU

#### Scenario: Linux x86_64

- **WHEN** the platform is Linux x86_64
- **THEN** native build and Docker are supported, and the backend is CPU

#### Scenario: Linux CUDA

- **WHEN** the platform is Linux with CUDA
- **THEN** native build and Docker are supported, and the backend is CUDA

#### Scenario: Windows

- **WHEN** the platform is Windows
- **THEN** native build is supported, Docker is not, and the backend is CPU

### Requirement: Future matrix backends

Future backends such as ROCm and DirectML MUST be able to extend the support matrix without changing the Job model.

#### Scenario: New backend column

- **WHEN** a future ROCm or DirectML backend is added
- **THEN** the matrix gains that backend
- **AND** the Job model stays the same

### Requirement: One Runtime architecture

The build system MUST keep one Runtime architecture.

#### Scenario: Same architecture

- **WHEN** native and container Runtimes are compared
- **THEN** they are the same Runtime architecture

### Requirement: One Job model

The build system MUST keep one Job model.

#### Scenario: Job model unchanged

- **WHEN** a Job moves from a native Runtime to a container or Kubernetes Runtime
- **THEN** the Job model is unchanged

### Requirement: One Executor

The build system MUST keep one Executor.

#### Scenario: Shared executor

- **WHEN** capabilities run in any supported build
- **THEN** they use that one Executor

### Requirement: Hidden acceleration

Platform-specific acceleration MUST stay behind runtime backends.

#### Scenario: Caller sees a backend

- **WHEN** acceleration differs by machine
- **THEN** the difference is hidden behind the runtime backend

### Requirement: Identical Job behavior

Job behavior MUST be identical between native execution and container execution.

#### Scenario: Native and container

- **WHEN** the same Job runs natively and in a container
- **THEN** Job behavior matches

### Requirement: Linux-only images

Docker images MUST remain Linux-only.

#### Scenario: Image OS

- **WHEN** a Docker image is published or run
- **THEN** it is a Linux image

### Requirement: Canonical images

The canonical images MUST be `voxdecoder/runtime` as the production worker, `voxdecoder/mcp` as the lightweight MCP gateway, and optional `voxdecoder/dev` as a DevContainer that is not production.

#### Scenario: Runtime image role

- **WHEN** the image is `voxdecoder/runtime`
- **THEN** it is the production worker with `vd-srv` and the capabilities
- **AND** it is the Kubernetes worker image

#### Scenario: MCP image role

- **WHEN** the image is `voxdecoder/mcp`
- **THEN** it is the lightweight MCP gateway only

#### Scenario: Dev image role

- **WHEN** the image is `voxdecoder/dev`
- **THEN** it is an optional DevContainer with `vdctl` and the toolchain
- **AND** it is not a production image

### Requirement: No vdctl production image

There MUST be no production `voxdecoder/vdctl` image, because `vdctl` is the host-side platform CLI and container PID 1 is already `vd-srv serve`.

#### Scenario: Accepted image set

- **WHEN** production images are listed under ADR 0002
- **THEN** `voxdecoder/vdctl` is absent

#### Scenario: Proposed strategy agrees

- **WHEN** the proposed ADR 0003 channels are listed
- **THEN** they also omit a production `voxdecoder/vdctl` image

### Requirement: Future runtime variants

Future variants `voxdecoder/runtime-cpu` and `voxdecoder/runtime-cuda` MUST keep the same Job and Runtime API contract, and only native dependencies may differ.

#### Scenario: Variant deps

- **WHEN** a future CPU or CUDA runtime variant is built
- **THEN** native dependencies such as CUDA libraries may differ
- **AND** the Job and Runtime API contract stay the same
- **AND** those variants are future, not the current canonical set

### Requirement: One Runtime per container

A container MUST host one Runtime, ordered as container, then `vd-srv`, then Executor, then capabilities.

#### Scenario: Single PID role

- **WHEN** a production container starts
- **THEN** it hosts one Runtime
- **AND** capability binaries are inside that image

### Requirement: Library or subprocess invoke

The Runtime in the image MUST invoke capabilities through shared libraries where available, with CLI subprocesses as the compatibility fallback.

#### Scenario: In-image invoke

- **WHEN** the container Runtime runs a capability
- **THEN** it uses a shared library when that library is available
- **AND** otherwise it uses a CLI subprocess

### Requirement: Models outside the image

Model assets MUST live outside the container image under `/models`, with `VD_MODELS_DIR=/models`.

#### Scenario: Models mount

- **WHEN** a runtime container needs models
- **THEN** they are mounted at `/models`
- **AND** they are not baked into the image as the model store

### Requirement: Model subdirectories

The current image layout MUST place model subdirectories at `/models/gigaam`, `/models/diarize`, and `/models/postprocess`. A capability MUST resolve its own model subdirectory, and `vd-gigaam` MUST use `/models/gigaam`.

#### Scenario: Image model directories

- **WHEN** the runtime image layout is read
- **THEN** the model directories are `/models/gigaam`, `/models/diarize`, and `/models/postprocess`

#### Scenario: GigaAM path

- **WHEN** `vd-gigaam` resolves weights
- **THEN** the subdirectory is `/models/gigaam`

### Requirement: GigaAM models variable

`VD_GIGAAM_MODELS_DIR` MUST default to `/models/gigaam` and MUST also be derivable from `VD_MODELS_DIR`.

#### Scenario: Explicit GigaAM dir

- **WHEN** `VD_GIGAAM_MODELS_DIR` is unset
- **THEN** the default is `/models/gigaam`
- **AND** that path is also derived from `VD_MODELS_DIR`

### Requirement: Persistent data volume

Persistent Runtime state MUST stay separate from binaries under `/data` and MUST be a persistent volume in Docker and Kubernetes. The current image layout under `/data` MUST be `srv`, `cache`, `jobs`, `artifacts`, `logs`, and `project`. `/work` MUST be scratch or a mounted workspace.

#### Scenario: Image data directories

- **WHEN** the runtime image layout lists `/data` and `/work`
- **THEN** `/data` contains `srv`, `cache`, `jobs`, `artifacts`, `logs`, and `project`
- **AND** `/work` is scratch or a mounted workspace

#### Scenario: Volume mount

- **WHEN** the container runs under Docker or Kubernetes
- **THEN** `/data` is mounted as a persistent volume

### Requirement: Image environment defaults

The runtime image MUST default `VD_MODELS_DIR` to `/models`, `VD_SRV_CONFIG` to `/etc/voxdecoder/runtime.toml`, `VD_SRV_DATA` to `/data/srv`, and `VD_PROJECT_DIR` to `/data/project`.

#### Scenario: Models root

- **WHEN** `VD_MODELS_DIR` is unset in the image
- **THEN** it defaults to `/models`, the shared models root

#### Scenario: Server config

- **WHEN** `VD_SRV_CONFIG` is unset in the image
- **THEN** it defaults to `/etc/voxdecoder/runtime.toml`
- **AND** that file holds server and client endpoint defaults

#### Scenario: Server data

- **WHEN** `VD_SRV_DATA` is unset in the image
- **THEN** it defaults to `/data/srv`, the durable Runtime state

#### Scenario: Project dir in image

- **WHEN** `VD_PROJECT_DIR` is unset in the image
- **THEN** it defaults to `/data/project`, the project knowledge pack

### Requirement: Identical Runtime replicas

Every Kubernetes replica MUST run the same Runtime, and scaling MUST add Runtime replicas rather than capability-specific containers.

#### Scenario: Deployment replicas

- **WHEN** a Deployment scales
- **THEN** each replica is `vd-srv`
- **AND** there is no capability-specific container

### Requirement: Separate MCP deployment

`voxdecoder/mcp` MUST be deployed separately, and the path MUST be client, then `vd-mcp`, then `vd-srv`.

#### Scenario: MCP is an interface

- **WHEN** the MCP server is deployed
- **THEN** it is a separate `voxdecoder/mcp` deployment
- **AND** it does not execute Jobs
- **AND** it uses the standard Transport layer

### Requirement: Host platform CLI

`vdctl` MUST be a native install and Desktop companion that spawns or attaches to a host Runtime, and it MAY target a remote Runtime API endpoint such as Docker TCP or a Kubernetes Service.

#### Scenario: Does not replace entrypoint

- **WHEN** a container starts
- **THEN** `vdctl` does not replace the container ENTRYPOINT
- **AND** it is not a third production image

#### Scenario: Local or remote

- **WHEN** `vdctl` runs on the host
- **THEN** it can spawn or attach locally
- **AND** it can target a remote Runtime API endpoint

### Requirement: Transport independence

Transport MUST be independent of deployment, and the supported transports MUST be Unix domain socket, named pipe, and TCP, with the same Runtime API.

#### Scenario: Desktop transport

- **WHEN** the client is Desktop
- **THEN** the typical transport is a Unix domain socket or a named pipe

#### Scenario: Container transport

- **WHEN** the deployment is a container or Kubernetes
- **THEN** the typical transport is TCP

#### Scenario: Same API

- **WHEN** the transport changes
- **THEN** the Runtime API stays identical

### Requirement: One Dockerfile many targets

Images MUST come from one Dockerfile, with targets chosen by ENTRYPOINT, and MUST NOT use one container per binary.

#### Scenario: Target selection

- **WHEN** an image is built
- **THEN** the Dockerfile target selects the ENTRYPOINT
- **AND** binaries are not split into one image each

### Requirement: Two production images

Production images MUST be exactly two: `voxdecoder/runtime` with PID 1 `vd-srv serve`, and `voxdecoder/mcp` with PID 1 `vd-mcp`.

#### Scenario: Runtime PID 1

- **WHEN** `voxdecoder/runtime` starts
- **THEN** PID 1 is `vd-srv serve`
- **AND** the image is the sole heavy image, containing the Runtime and all capabilities, for a Kubernetes worker

#### Scenario: MCP PID 1

- **WHEN** `voxdecoder/mcp` starts
- **THEN** PID 1 is `vd-mcp`
- **AND** the image is only a lightweight gateway to the Runtime API

### Requirement: Dev target later

The `voxdecoder/dev` build target MUST remain optional and later, and that image MUST NOT be used for production.

#### Scenario: Optional dev build

- **WHEN** a dev image is needed
- **THEN** `docker build -t voxdecoder/dev --target dev` is the optional later command
- **AND** the result is not a production image

### Requirement: Container replaces vdctl up

`docker run` of `voxdecoder/runtime` MUST start `vd-srv serve` and MUST stand in for `vdctl up` inside containers.

#### Scenario: Start modes

- **WHEN** the operator starts the platform
- **THEN** native start is `vdctl up` leading to `vd-srv`
- **AND** container start is `docker run voxdecoder/runtime` leading to `vd-srv serve`
- **AND** Kubernetes start is a Deployment leading to `vd-srv`

### Requirement: Runtime image contents

The runtime image MUST include `vd-srv` as PID 1, capability tools and libraries, and ffmpeg unless the build omits ffmpeg.

#### Scenario: Default ffmpeg

- **WHEN** the runtime image is built without `WITH_FFMPEG`
- **THEN** ffmpeg is included with the capability tools

#### Scenario: Omit ffmpeg

- **WHEN** the build passes `--build-arg WITH_FFMPEG=0`
- **THEN** ffmpeg is omitted
- **AND** the target remains `runtime`

### Requirement: Documented runtime build

The runtime image MUST be buildable with `docker build -t voxdecoder/runtime --target runtime .`.

#### Scenario: Runtime target

- **WHEN** that docker build command runs
- **THEN** the image is tagged `voxdecoder/runtime` from the `runtime` target

### Requirement: Documented runtime run

The documented runtime run MUST publish port 7701, mount models read-only at `/models`, and mount a data volume at `/data`.

#### Scenario: Example run

- **WHEN** the operator uses the documented `docker run`
- **THEN** the publish is `7701:7701`
- **AND** models are mounted at `/models` read-only
- **AND** the data volume is mounted at `/data`

### Requirement: Listen override keeps entrypoint

A listen override MUST keep ENTRYPOINT `vd-srv serve` and MUST pass listen flags as arguments.

#### Scenario: UDS override

- **WHEN** the container is started with `--transport uds --socket /data/srv/vd-srv.sock`
- **THEN** ENTRYPOINT remains `vd-srv serve`
- **AND** those flags are arguments

### Requirement: Default container command

The default runtime CMD MUST be `--transport tcp --tcp 0.0.0.0:7701 --data-dir /data/srv`.

#### Scenario: Default listen

- **WHEN** the runtime image starts with no extra arguments
- **THEN** it listens on TCP `0.0.0.0:7701`
- **AND** the data dir is `/data/srv`

### Requirement: Workers not hardcoded

`--workers` MUST NOT be hardcoded in the image, and the server default or Resource Classes MUST apply unless the operator passes `--workers N`.

#### Scenario: Default workers

- **WHEN** the image starts without `--workers`
- **THEN** the server default or Resource Classes choose the worker count

#### Scenario: Override workers

- **WHEN** the operator passes `--workers N`
- **THEN** that value overrides the default

### Requirement: Image healthcheck

The runtime image HEALTHCHECK MUST run `vd-srv ping`, with config from `VD_SRV_CONFIG`.

#### Scenario: Ping check

- **WHEN** the image healthcheck runs
- **THEN** the command is `vd-srv ping`
- **AND** it uses `VD_SRV_CONFIG`

### Requirement: MCP does not need GPU

The mcp image MUST NOT execute Jobs, MUST NOT need a GPU, and MAY be omitted.

#### Scenario: Interface only

- **WHEN** IDE clients do not need MCP
- **THEN** the mcp image may be omitted
- **AND** it never executes Jobs and does not need a GPU

### Requirement: MCP speaks Transport

The mcp image MUST speak Transport and MUST NOT speak HTTP to the Runtime.

#### Scenario: TCP environment

- **WHEN** MCP uses TCP
- **THEN** `VD_TRANSPORT=tcp` and `VD_TCP=runtime:7701`

#### Scenario: Socket environment

- **WHEN** MCP uses a Unix domain socket
- **THEN** `VD_TRANSPORT=uds` and `VD_SOCKET=/tmp/vd.sock`

### Requirement: MCP image clients

The MCP image path MUST be an install host, then `vd-mcp`, then a separately deployed `vd-srv`.

#### Scenario: Separate Runtime

- **WHEN** an install host uses the mcp image
- **THEN** `vd-mcp` is only the gateway
- **AND** `vd-srv` is a separate deployment

### Requirement: Documented mcp build

The mcp image MUST be buildable with `docker build -t voxdecoder/mcp --target mcp .`.

#### Scenario: MCP target

- **WHEN** that docker build command runs
- **THEN** the image is tagged `voxdecoder/mcp` from the `mcp` target

### Requirement: Host desktop and vdctl

Desktop and `vdctl` MUST run on the host with no production container.

#### Scenario: Local spawn or attach

- **WHEN** `vdctl up` runs locally
- **THEN** it spawns `vd-srv` for a Workspace or Installed layout, or attaches if `vd-srv` is already up

#### Scenario: Remote observe

- **WHEN** the operator points at Docker or Kubernetes
- **THEN** endpoint overrides are optional
- **AND** the same local `vdctl` commands are used
- **AND** Docker and Kubernetes stay Runtime details

### Requirement: Kubernetes shape

Kubernetes MUST scale identical `voxdecoder/runtime` replicas, and an MCP Deployment MUST be optional and present only when IDE clients need it.

#### Scenario: Runtime pods

- **WHEN** the cluster scales
- **THEN** each pod is the same `voxdecoder/runtime` image
- **AND** the pod contains the worker pool

#### Scenario: Optional MCP

- **WHEN** no IDE client needs MCP
- **THEN** the MCP Deployment is omitted

#### Scenario: Ingress path

- **WHEN** the documented sketch is used
- **THEN** Ingress leads to Transport and the API, then to the Runtime pods

### Requirement: Compose and native build

`docker compose build runtime` followed by `docker compose up runtime` MUST be a documented container path, and `npm run build` MUST build native binaries, including `vdctl` when that package is wired.

#### Scenario: Compose

- **WHEN** the operator uses the documented compose commands
- **THEN** they build and start the runtime service

#### Scenario: Native vdctl

- **WHEN** `npm run build` runs
- **THEN** it builds native binaries
- **AND** `vdctl` is included only when that package is wired

### Requirement: Proposed release channel

The proposed distribution strategy MUST distribute native binaries through GitHub Releases.

#### Scenario: Native archives

- **WHEN** a native installation is distributed under that proposed strategy
- **THEN** the artifacts come from GitHub Releases
- **AND** this channel is proposed, not a shipped updater

### Requirement: Proposed registry channel

The proposed distribution strategy MUST distribute containers through GitHub Container Registry.

#### Scenario: GHCR images

- **WHEN** a container is distributed under that proposed strategy
- **THEN** the registry is GitHub Container Registry
- **AND** this channel is proposed, not a shipped updater

### Requirement: Proposed install manager

The proposed distribution strategy MUST make `vdctl` the manager of the whole local installation, covering install, update, uninstall, verify, and assets, and `vdctl` MUST NOT be a binary, process, or context manager.

#### Scenario: Installation scope

- **WHEN** `vdctl` manages a machine under that proposed strategy
- **THEN** it manages the installation as a whole
- **AND** it does not manage individual binaries, processes, or contexts as its job

### Requirement: Capabilities do not self-update

The proposed distribution strategy MUST NOT let a capability update itself.

#### Scenario: Capability process

- **WHEN** a capability binary is running
- **THEN** it does not download or replace itself

### Requirement: Workspace is not a release target

The proposed distribution strategy MUST NOT update a development Workspace from GitHub Releases.

#### Scenario: Cargo.toml present

- **WHEN** `vdctl` finds `Cargo.toml`
- **THEN** it treats the tree as a Workspace
- **AND** install, update, and uninstall from Releases are refused

#### Scenario: Refusal text

- **WHEN** that refusal is shown
- **THEN** it reports "Running from a development workspace."
- **AND** it reports "Updates are managed through Git."
- **AND** it tells the user to run `git pull` and `cargo build`

#### Scenario: Workspace still starts

- **WHEN** a Workspace uses `vdctl up`
- **THEN** the Runtime still starts from `target/debug`
- **AND** `auto_build` may run `cargo build`

### Requirement: Three proposed channels

The proposed distribution strategy MUST keep three independent channels: GitHub Releases, GitHub Container Registry, and assets.

#### Scenario: Release consumer

- **WHEN** the channel is GitHub Releases
- **THEN** the artifact is a platform archive of all native binaries
- **AND** the consumers are `vdctl`, Desktop, and brew, winget, or curl installers

#### Scenario: Registry consumer

- **WHEN** the channel is GitHub Container Registry
- **THEN** the artifacts are `voxdecoder/runtime`, `voxdecoder/mcp`, and optional `dev`
- **AND** the consumers are Docker and Kubernetes

#### Scenario: Asset consumer

- **WHEN** the channel is assets
- **THEN** the artifacts are models, packs, dictionaries, and similar downloads
- **AND** the consumer is `vdctl assets`
- **AND** this channel stays separate from binaries

### Requirement: Proposed platform archives

Under the proposed strategy, each Release MUST contain archives for every supported platform, plus `checksums.txt` and `manifest.json`.

#### Scenario: Documented archive names

- **WHEN** the documented `v1.2.0` example is used
- **THEN** the names include `voxdecoder-macos-aarch64.tar.gz`, `voxdecoder-linux-x86_64.tar.gz`, and `voxdecoder-windows-x64.zip`
- **AND** `checksums.txt` and `manifest.json` are included

### Requirement: Whole-platform archive

Under the proposed strategy, a release archive MUST contain the whole platform set, and no binary MUST download itself independently.

#### Scenario: Documented binaries

- **WHEN** the documented archive contents are installed
- **THEN** they include `vdctl`, `vd-srv`, `vd-mcp`, `vd-pipeline`, `vd-preprocess`, `vd-postprocess`, `vd-meeting`, `vd-diarize`, `vd-gigaam`, `vd-fix-casing`, `vd-fix-asr`, and `vd-fix-terms`

#### Scenario: No per-capability download

- **WHEN** a capability is missing
- **THEN** that binary does not download itself
- **AND** the unit of download remains the whole platform archive

### Requirement: Proposed install command

Under the proposed strategy, `vdctl install` MUST download a Release, install binaries, create directories, register `vdctl`, and offer MCP registration.

#### Scenario: Install sequence

- **WHEN** `vdctl install` runs in a non-Workspace layout
- **THEN** it downloads the Release
- **AND** it installs binaries, creates directories, registers `vdctl`, and offers MCP registration

### Requirement: Proposed update command

Under the proposed strategy, `vdctl update` MUST check Releases, download, replace the whole platform, restart the Runtime when needed, and apply compatible asset updates or migrations.

#### Scenario: Update sequence

- **WHEN** `vdctl update` runs
- **THEN** it reads the GitHub Releases manifest, compares versions, downloads, and verifies the checksum
- **AND** it replaces binaries atomically, with restore on failure
- **AND** it restarts the Runtime when needed and applies assets or migrations when required

### Requirement: Proposed uninstall command

Under the proposed strategy, `vdctl uninstall` MUST remove the platform and prompt to keep data, and `vdctl uninstall --purge` MUST remove that data instead of prompting.

#### Scenario: Prompt to keep data

- **WHEN** `vdctl uninstall` runs without `--purge`
- **THEN** the platform is removed
- **AND** the user is prompted to keep data

#### Scenario: Purge

- **WHEN** `vdctl uninstall --purge` runs
- **THEN** the platform is removed without the keep-data prompt

### Requirement: Proposed version checks

Under the proposed strategy, `vdctl update --check` or `vdctl doctor` compatibility MUST be able to check for an update, and `vdctl version` MUST report the version.

#### Scenario: Check only

- **WHEN** the operator runs `vdctl update --check` or the doctor compatibility check
- **THEN** the installation is compared without replacing binaries

#### Scenario: Version

- **WHEN** the operator runs `vdctl version`
- **THEN** the proposed strategy provides that version command

### Requirement: Rollback is future

Under the proposed strategy, `vdctl update --rollback` MUST remain future.

#### Scenario: Not in the initial command set

- **WHEN** the proposed primary commands are install, update, and uninstall
- **THEN** rollback is listed as future
- **AND** it is not part of the initial proposed command set

### Requirement: Manual update default

Under the proposed strategy, updates MUST default to manual, and the Runtime MUST NOT auto-update itself.

#### Scenario: Default config

- **WHEN** update settings are left at the documented defaults
- **THEN** `check_on_start` is true
- **AND** `auto_download` is false
- **AND** `channel` is `stable`

#### Scenario: No automatic apply

- **WHEN** the Runtime starts
- **THEN** it does not apply an update by itself

### Requirement: Update channels

Under the proposed strategy, update channels MUST be `stable`, `beta`, and `nightly`.

#### Scenario: Stable channel

- **WHEN** the operator runs `vdctl update --channel stable`
- **THEN** the channel is stable

#### Scenario: Beta channel

- **WHEN** the operator runs `vdctl update --channel beta`
- **THEN** the channel is beta

#### Scenario: Nightly channel

- **WHEN** the channel is nightly
- **THEN** nightly is a documented channel
- **AND** the proposed text does not show a separate nightly command beyond the channel name

### Requirement: Release manifest

Under the proposed strategy, every Release MUST publish a machine-readable manifest with `version`, `api_version`, `minimum_runtime`, and per-platform `artifacts`, and discovery MUST NOT scrape GitHub HTML.

#### Scenario: Example manifest

- **WHEN** the documented example manifest is read
- **THEN** `version` is `1.2.0`, `api_version` is `1`, and `minimum_runtime` is `1.1.0`
- **AND** artifact keys are `macos-aarch64`, `linux-x86_64`, and `windows-x64`

#### Scenario: Manifest uses

- **WHEN** a client consumes the manifest
- **THEN** it is used for update discovery, compatibility checks, and installer automation

### Requirement: Doctor compatibility

Under the proposed strategy, `vdctl doctor` MUST report CLI Version, Runtime Version, API Version, and whether they are compatible.

#### Scenario: Compatible report

- **WHEN** the versions are compatible
- **THEN** doctor reports CLI Version, Runtime Version, API Version, and Compatible

#### Scenario: Incompatible report

- **WHEN** the versions are incompatible
- **THEN** doctor reports "Update required."

#### Scenario: Suggest update

- **WHEN** Installed mode is active and the active channel has a compatible newer release
- **THEN** doctor may suggest `vdctl update`
- **AND** that suggestion is only for Installed mode

### Requirement: Assets stay separate

Under the proposed strategy, downloadable assets MUST stay separate from platform binaries, and updating assets MUST NOT replace those binaries.

#### Scenario: Asset kinds

- **WHEN** assets are listed
- **THEN** they include ASR models, diarization models, DeepFilterNet, language packs, recipe packs, dictionaries, and prompt packs

#### Scenario: Asset commands

- **WHEN** the operator manages assets
- **THEN** the commands are `vdctl assets list`, `vdctl assets install`, `vdctl assets update`, and `vdctl assets remove`

#### Scenario: Asset update

- **WHEN** `vdctl assets update` runs
- **THEN** platform binaries stay in place

### Requirement: Proposed image names

Under the proposed strategy, container images MUST be immutable and MUST be published as `ghcr.io/<org>/voxdecoder/runtime` and `ghcr.io/<org>/voxdecoder/mcp`.

#### Scenario: Tagged example

- **WHEN** the documented tag example is used
- **THEN** the references are `ghcr.io/<org>/voxdecoder/runtime:1.2.0` and `ghcr.io/<org>/voxdecoder/mcp:1.2.0`

#### Scenario: Pull semantics

- **WHEN** an image is updated
- **THEN** the update is a pull, such as `docker pull ghcr.io/<org>/voxdecoder/runtime:latest`
- **AND** the image is not mutated in place

### Requirement: Kubernetes uses the registry

Under the proposed strategy, Kubernetes MUST consume GitHub Container Registry images and MUST NOT consume GitHub Release archives.

#### Scenario: Pod image

- **WHEN** a Kubernetes workload sets its image
- **THEN** the documented example is `ghcr.io/<org>/voxdecoder/runtime:1.2.0`
- **AND** a Release archive is not the image source

### Requirement: Future Desktop installer

A future Desktop MUST NOT download binaries itself, and it MUST call `vdctl install`, `vdctl update`, `vdctl uninstall`, or the shared platform library.

#### Scenario: One implementation

- **WHEN** Desktop and the CLI manage an installation
- **THEN** they share one installation-management implementation
- **AND** Desktop distribution is marked future inside the proposed strategy

### Requirement: Proposed bootstrap

Under the proposed strategy, the canonical install MUST be `vdctl install`, and package managers MUST wrap the same Release artifacts with the same post-install behavior.

#### Scenario: Package manager examples

- **WHEN** a package manager installs VoxDecoder
- **THEN** macOS may use `brew install voxdecoder`
- **AND** Windows may use `winget install VoxDecoder`
- **AND** Linux may use a `curl | sh` bootstrap that often enters `vdctl install`

#### Scenario: After install

- **WHEN** bootstrap finishes
- **THEN** the documented follow-ups are `vdctl doctor`, `vdctl up`, `vdctl update`, and `vdctl uninstall`

### Requirement: Download verification

Under the proposed strategy, downloaded binaries MUST be verified with at least SHA256.

#### Scenario: Checksum

- **WHEN** binaries are downloaded
- **THEN** SHA256 verification runs
- **AND** `checksums.txt` is the documented checksum asset

### Requirement: Future signatures

Under the proposed strategy, `cosign` or `minisign` MUST remain a future verification method.

#### Scenario: Not the minimum

- **WHEN** verification is described
- **THEN** SHA256 is the minimum
- **AND** cosign or minisign is future

### Requirement: Failed update restores

Under the proposed strategy, a failed update MUST keep the previous binaries, restore them automatically, and report the failure, and a partial installation MUST NOT remain.

#### Scenario: Restore

- **WHEN** an update fails
- **THEN** previous binaries are kept and restored automatically
- **AND** the failure is reported
- **AND** no partially updated installation remains

### Requirement: No divergent updaters

The proposed strategy MUST NOT add platform-specific update logic outside `vdctl` or the shared libraries.

#### Scenario: Single updater

- **WHEN** a platform needs an update
- **THEN** the logic stays in `vdctl` or the shared platform library

### Requirement: Lifecycle vocabulary

The proposed strategy MUST use `up` and `down` for Runtime lifecycle and MUST NOT add a `service` command vocabulary.

#### Scenario: Up and down

- **WHEN** an operator starts or stops the Runtime
- **THEN** the commands are `up` and `down`
- **AND** a `service` CLI vocabulary is excluded

### Requirement: Installers are a detail

Under the proposed strategy, installer packaging such as Homebrew and winget MUST remain an implementation detail on top of Releases.

#### Scenario: Same artifacts

- **WHEN** Homebrew or winget packages VoxDecoder
- **THEN** the package still wraps GitHub Release artifacts

### Requirement: Proposed user surface

Under the proposed strategy, `vdctl install`, `vdctl update`, `vdctl uninstall`, `vdctl assets update`, `vdctl doctor`, and `vdctl up` MUST be sufficient for users who do not know Release, image, or Runtime internals.

#### Scenario: User commands

- **WHEN** a user installs, updates, removes, refreshes assets, checks, or starts the platform
- **THEN** those `vdctl` commands are the documented success surface
- **AND** the user does not need to understand GitHub Releases, Docker images, or Runtime internals

### Requirement: Workspace developer path

Under the proposed strategy, Workspace developers MUST use Git and `vdctl up` only, and MUST NOT use Release-based install or update.

#### Scenario: Git plus up

- **WHEN** a developer works inside a Workspace
- **THEN** updates come from Git
- **AND** the Runtime is started with `vdctl up`
- **AND** Release-based install and update are not used

### Requirement: Future distribution extensions

Future Homebrew Tap, Winget, Scoop, Chocolatey, APT, RPM, Sparkle, Windows Installer, auto-update notifications, signed releases, and delta updates MUST leave the public distribution contract unchanged.

#### Scenario: Public contract

- **WHEN** one of those future extensions is added
- **THEN** GitHub Releases still distribute native binaries
- **AND** GitHub Container Registry still distributes container images
- **AND** `vdctl` still covers install, update, uninstall, verify, and assets
