# Design

## Context

See `proposal.md` for motivation. `termux-install-catalog` already has `scripts/install-termux.sh`, `scripts/catalog.sh`, the Android archive, and zstd GigaAM weights. That installer hard-codes `voxdecoder-android-aarch64.tar.gz`, requires Termux `pkg`, and writes `$PREFIX/bin`. CI builds Ubuntu, macOS, and Windows binaries but publishes only the Android archive. `cuda` is still an empty Cargo feature, and `scripts/build.sh --cuda` exits 2. Linux `vd-gigaam` currently advertises `cuda` even though Candle CUDA is not compiled in. ADR 0003 archive names are Proposed, not shipped. `model-catalog` is not in main specs until `termux-install-catalog` is archived.

## Goals / Non-Goals

**Goals:**
- One Unix bootstrap for Termux, Linux, and macOS, plus a Windows PowerShell bootstrap.
- Host-matched lite Release archives, including a Linux CUDA archive.
- Wired Candle CUDA for that archive only.
- Simple install docs on the root README; build docs moved aside.

**Non-Goals:**
- Shipping `vdctl` as the updater, Homebrew, Winget, or Desktop install.
- Linux aarch64, Windows ARM, ROCm, or Docker CUDA images.
- FlashAttention kernel wiring beyond the current `--flash` flag.
- Putting weights in CLI archives.
- Archiving earlier OpenSpec changes in this change.

## Decisions

### Decision 1: Replace `install-termux.sh` with `install.sh`

Documented Unix start:

```bash
curl -fsSL https://github.com/neizerth/voxdecoder/releases/latest/download/install.sh | bash
```

Termux still runs `pkg install -y curl` first when `curl` is missing. `install.sh` detects Termux, Linux, or macOS and the CPU arch, then follows the same checksum, unpack, PATH, and wizard flow. `install-termux.sh` is removed from the Release and from docs.

Windows start:

```powershell
irm https://github.com/neizerth/voxdecoder/releases/latest/download/install.ps1 | iex
```

Alternative: keep `install-termux.sh` as a wrapper. Rejected: the user asked to replace the current script with one Unix script.

### Decision 2: Archive names and contents

| Host | Archive | Build |
|------|---------|--------|
| Termux aarch64 | `voxdecoder-android-aarch64.tar.gz` | existing NDK pack; current Termux binary set plus `vd-catalog` |
| Linux x86_64 CPU | `voxdecoder-linux-x86_64.tar.gz` | `scripts/build.sh --cpu` |
| Linux x86_64 CUDA | `voxdecoder-linux-x86_64-cuda.tar.gz` | `scripts/build.sh --cuda` |
| macOS aarch64 | `voxdecoder-macos-aarch64.tar.gz` | Metal host build |
| macOS x86_64 | `voxdecoder-macos-x86_64.tar.gz` | CPU; Intel runner or cross from Apple Silicon |
| Windows x64 | `voxdecoder-windows-x64.zip` | CPU |

Desktop and Windows archives use the `scripts/build.sh` package set, including `vdctl` and `vd-mcp`, plus `vd-catalog`. Android keeps the current smaller Termux set. No archive contains `.safetensors`.

`checksums.txt` lists every archive. Weights stay on `gigaam-weights`.

Alternative: one fat archive with weights. Rejected: same reason as the Termux change.

### Decision 3: Install destinations and PATH

- Termux: `$PREFIX/bin`
- Linux and macOS: `$HOME/.local/bin`, and tell the user if that dir is not on `PATH`
- Windows: `%LOCALAPPDATA%\voxdecoder\bin`, and add that dir to the user `PATH` when missing

Override with `VD_INSTALL_BIN_DIR`. Tests keep using that override.

### Decision 4: Host packages

Termux: `pkg install` `curl` and `ffmpeg`.
macOS: `brew install ffmpeg` when `brew` exists.
Linux: `apt-get`, `dnf`, or `pacman` when that tool exists and the installer can run it.
Windows: `winget` or `choco` when present.
If the tool is still missing, fail and name it. Do not require `sudo` on a host that cannot elevate.

`VD_INSTALL_SKIP_PKG=1` skips package install for tests.

### Decision 5: CUDA archive selection and feature gate

Linux x86_64 uses the CUDA archive when `nvidia-smi` succeeds. Otherwise it uses the CPU archive. `VD_INSTALL_ARCHIVE` can force a name in tests.

Wire `vd-gigaam` `cuda = ["candle-core/cuda", "candle-nn/cuda"]`. `CUDA_SUPPORTED` becomes the cuda feature, still false on Termux. CPU binaries hide and reject `--device cuda`. CUDA binaries keep the current `auto` probe: CUDA if `Device::new_cuda(0)` opens, else CPU.

The CUDA archive still needs a host NVIDIA driver and CUDA runtime libraries. The installer does not install the NVIDIA driver.

CI compiles the CUDA archive with a CUDA toolkit and no GPU. Runtime CUDA tests run only when a GPU is present; otherwise they assert feature gating on the CPU binary.

Alternative: ship one Linux binary that always includes CUDA. Rejected: CPU hosts should not need CUDA libraries.

### Decision 6: Catalog on Windows

Unix wizard keeps `vd-catalog` from `scripts/catalog.sh`. Windows cannot assume bash, so `install.ps1` uses a PowerShell catalog helper with the same entries, SHA-256 checks, and GigaAM `vd-gigaam install` path. Default Windows catalog root is `%LOCALAPPDATA%\voxdecoder\models`. Unix default stays `$HOME/.cache/voxdecoder/models`.

### Decision 7: Docs

Root README gets simple install for Unix and Windows, then first-run commands. Clone, `npm test`, `npm run build`, Android pack, and CUDA pack move to `docs/build.md`. `vd-gigaam` docs name the CUDA archive versus CPU archive.

### Decision 8: Tests

Unit: host/arch to archive name, CUDA versus CPU selection, checksum fail, catalog root, CUDA feature hides `cuda` on CPU builds.
E2e: local HTTP fixtures for `install.sh` and `install.ps1`, bad hash does not install, wizard default model, archives contain no weights.
Device: S21 Termux path if connected; Linux CUDA runtime if a GPU host is available.

## Risks / Trade-offs

- [CUDA toolkit or driver mismatch] → Pin a CI CUDA version; document host driver need; CPU archive remains the fallback when `nvidia-smi` fails.
- [Intel macOS runner unavailable] → Cross-compile `x86_64-apple-darwin` from Apple Silicon and smoke-check the archive list.
- [Windows without winget/choco] → Fail with a named `ffmpeg` error rather than a silent partial install.
- [`curl | bash` trust] → HTTPS Release assets plus SHA-256 of the chosen archive.
- [Unarchived Termux specs] → Apply after `termux-install-catalog`; this change replaces that change's Termux-only bootstrap contract.
- [Current Linux CLI advertises CUDA without the feature] → CPU archive stops offering `cuda`; CUDA archive is the CUDA path.

## Migration Plan

1. Wire the cuda feature and CPU/CUDA gating, with tests.
2. Pack host archives and extend Release CI, including checksums, `install.sh`, and `install.ps1`.
3. Replace the Termux installer with the Unix and Windows bootstraps.
4. Move build docs off the root README and document the new one-liners.
5. Run unit, e2e, and optional device checks.

Rollback: restore `install-termux.sh` and the Android-only Release workflow. Unpacked models stay valid. CPU Linux binaries remain usable if the CUDA archive is withdrawn.

## Open Questions

- Exact CI CUDA toolkit version is chosen at apply, as long as the CUDA archive builds and the CPU archive stays free of CUDA libraries.
