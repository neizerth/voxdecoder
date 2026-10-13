# vdctl — Platform Control CLI

**Status:** implemented (v0).

Layout: [STRUCTURE.md](STRUCTURE.md).  
CLI surface: [cli.md](cli.md).  
Rust gates: [RUST.md](RUST.md).  
Related: [`vd-srv`](../vd-srv/) · [`vd-mcp`](../vd-mcp/) · [`docs/runtime.md`](../../../../docs/runtime.md) · [ADR 0002](../../../../docs/adr/0002-build-and-container-strategy.md) · [ADR 0003](../../../../docs/adr/0003-distribution-and-update-strategy.md).

---

## Philosophy

```text
vdctl is the manager of the local VoxDecoder installation.
```

Not a binary manager.  
Not a process manager.  
Not a shell-profile manager. Named Context bundles are `vdctl context`.

It manages the **installation** as a whole: place it on disk, keep it current, start and stop the Runtime that belongs to it, register MCP hosts, manage AI skills, manage assets, and diagnose health.

It never executes transcription, pipelines, or Jobs.

---

## Core rule

```text
vdctl manages the local VoxDecoder installation.

It installs and updates the platform,
starts and stops the Runtime,
manages assets and MCP registration,
and checks health.

It never performs media processing.
```

### Golden Rule

```text
Everything that modifies the platform
goes through vdctl.

Everything that processes user data
goes through the Runtime.

Everything that communicates with AI
goes through Runtime capabilities.
```

### Thin CLI · JSON

Complex logic lives in shared libraries (Desktop uses the same). Any command that **describes state** supports `--json` — Desktop must not scrape human text. See [cli.md](cli.md#output-contract).

---

## Command map

Compact surface — nothing else for the normal user:

```text
Platform        install · update · uninstall
Runtime         up · ensure · down · restart · status
MCP             mcp …
Skills          skills …
Assets          assets …
Diagnostics     health · doctor · info
Config          config …
```

Also useful: `wait`, `paths`, `env`, `discover`, `inspect`, `version` — same family as Diagnostics / Platform; details in [cli.md](cli.md).

**No `service` verb.** `vd-srv` is the platform Runtime, not “a systemd unit.” How `up` runs it (foreground process, launchd, Windows Service, Docker attach, already-running) is an implementation detail behind a stable CLI.

---

## Platform

### Install

```bash
vdctl install
```

* download release from GitHub ([ADR 0003](../../../../docs/adr/0003-distribution-and-update-strategy.md));
* install binaries;
* create directories;
* register `vdctl` on PATH where applicable;
* offer MCP host registration.

### Update

```bash
vdctl update
```

* check GitHub Releases;
* download new version;
* update the **whole platform**;
* restart Runtime if needed;
* refresh compatible assets when required;
* run migrations.

### Uninstall

```bash
vdctl uninstall
vdctl uninstall --purge
```

Remove the platform. Default may prompt `Keep data? (Y/n)`; `--purge` removes data too.

---

## Runtime

```bash
vdctl up
vdctl ensure
vdctl down
vdctl restart
vdctl status
vdctl wait
```

Start / stop / observe the Runtime belonging to this installation. Same commands in Workspace and Installed modes — only binary resolution differs.

`vdctl ensure` starts the Runtime only if it is not already reachable (preferred suggestion for Skills).

---

## MCP

```bash
vdctl mcp start | stop | restart | status
vdctl mcp build | install | update | uninstall | verify | list
```

Default `mcp install` ([ADR 0005](../../../../docs/adr/0005-mcp-bundle-and-skill-distribution.md)): **synchronize Skills** → `$VD_HOME/skills` (prune stale on full sync) → build `voxdecoder.mcpb` → install Bundle into AI apps → verify. Filters: `--apps`, `--skills`, `--exclude`, `--no-skills`, `--dry-run`.

`vdctl mcp update` re-runs the same pipeline so edited Skills land immediately.

---

## Skills & AI integration

```text
Runtime  ≠  MCP Bundle  ≠  Skills
```

| Component | Responsibility |
|-----------|----------------|
| **skills/** | Skill definitions (`skills/<id>/skill.md`) |
| **packaging/mcp/** | MCP Bundle source (`manifest.json`) |
| **vdctl** | Bundle Builder; Skill sync via `mcp install\|update`; AI installers |
| **vd-mcp** | Gateway only (never discovers/installs Skills) |
| **vd-srv** | Runtime |

```bash
vdctl discover
vdctl skills list | inspect <id> | validate | status   # read-only
vdctl mcp build
vdctl mcp install | update                              # Skill lifecycle + Bundle
vdctl mcp install --apps claude-code
vdctl mcp verify
```

After editing `skills/*/skill.md`: `vdctl mcp update`. Skills must include `## Runtime Contract` with Recovery (see `skills/TEMPLATE.md`).

AI adapters: [`adapters.toml`](src/agents/adapters.toml). See [ADR 0005](../../../../docs/adr/0005-mcp-bundle-and-skill-distribution.md).

---

## Assets

```bash
vdctl assets list | install | update | remove
```

Models, packs, filter / diarization assets. Never replaces platform binaries. [ADR 0003](../../../../docs/adr/0003-distribution-and-update-strategy.md).

---

## Diagnostics

```bash
vdctl health
vdctl doctor
vdctl info
```

Plus `paths`, `env`, `discover`, `inspect` when a fuller snapshot is needed (Desktop cold start → prefer `inspect --json`). `discover --json` includes `agents` and `skills`.

Runtime-sourced facts via Runtime API when it is up.

---

## Two sources only

```text
Workspace            developer (Cargo.toml walking up cwd)
Installed Platform   end user / Desktop
```

Docker / Kubernetes do not invent a third mode for `vdctl` — they are how Runtime is deployed elsewhere. Local `vdctl` still manages a local installation or a Workspace.

### Workspace (development)

No `install` / `update` from Releases.

```bash
git pull
vdctl up          # target/debug · cargo build if needed
```

If the user runs `vdctl update` / `vdctl install` / `vdctl uninstall` in a Workspace:

```text
Running from a development workspace.

Updates are managed through Git.
Use:

    git pull
    cargo build
```

Optional: `vdctl dev init` registers **one** workspace path and symlinks the built `vdctl` onto `~/.cargo/bin` (usually already on PATH). Use `vdctl link` to refresh the symlink after rebuild; `vdctl dev init --no-link` skips PATH.

```toml
workspace = "/Users/me/projects/voxdecoder"
build = "debug"           # debug|dev | release|prod  (also VD_BUILD)
auto_build = "missing"    # always | missing | never
auto_start_mcp = false
```

Select the workspace binary tree with `vdctl config set build release` (or `prod`), then `vdctl build` / `vdctl up`. Override once with `VD_BUILD=release`.

### Installed

```bash
vdctl install
vdctl up
vdctl update
vdctl uninstall
```

No Cargo required. Only **`vdctl`** expected on the global PATH; other binaries stay internal to the install root.

---

## Relationship

```text
            vdctl
               │
   installation / Runtime lifecycle
               │
        ┌──────┴──────┐
        ▼             ▼
     vd-srv        vd-mcp
        │
        ▼
    Runtime API → Executor → Capabilities
```

| Component | Job |
|-----------|-----|
| **`vdctl`** | Local installation manager |
| **`vd-srv`** | Runtime |
| **`vd-mcp`** | MCP Gateway |
| **`vd-pipeline`** | Executor |

---

## Non-goals

* Managing arbitrary binaries or “contexts”
* Job execution / planners / capabilities
* A production `vdctl` container image
* Teaching users `service start` vocabulary

---

## Success criteria

* One command installs the platform.
* One command updates the platform.
* One command uninstalls the platform.
* One command starts / stops the Runtime (`up` / `down`).
* One command validates the installation (`doctor`).
* Only `vdctl` needs to be globally available.
* Workspace and Installed use the same Runtime commands; Platform install/update are Installed-only.

---

## Related

| Doc | Role |
|-----|------|
| [cli.md](cli.md) | Full command surface |
| [STRUCTURE.md](STRUCTURE.md) | Crate layout |
| [ADR 0003](../../../../docs/adr/0003-distribution-and-update-strategy.md) | Distribution & update |
| [ADR 0005](../../../../docs/adr/0005-mcp-bundle-and-skill-distribution.md) | MCP Bundle & Skills |
| [`docs/runtime.md`](../../../../docs/runtime.md) | Runtime Environment |
