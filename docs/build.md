# Build and pack

User install is on the [root README](../README.md). This page is for clone, compile, test, and release packing.

Toolchain and linters: [src/cli/transcribe/vd-gigaam/RUST.md](../src/cli/transcribe/vd-gigaam/RUST.md).

After clone: `npm install` (runs `prepare` → lefthook install).

| Script | What it does |
|--------|----------------|
| `npm test` | All crate/CLI tests via [`scripts/test.sh`](../scripts/test.sh) |
| `npm run build` | Release Runtime set ([`scripts/build.sh`](../scripts/build.sh); Metal on macOS — [ADR 0002](adr/0002-build-and-container-strategy.md)) |
| `npm run build:cpu` | Same set, CPU features only (matches Docker) |
| `./scripts/build.sh --cuda` | Linux CUDA build (`vd-gigaam/cuda`) |
| `./scripts/test.sh vd-pipeline` | `cargo test -p vd-pipeline` (also `vd-gigaam`, `crates`, `vd-assets`, `vd-fix-*`, …) |
| `npm run build:vd-*` | Single release binary → `target/release/vd-*` |
| `npm run install:vd-*` | `cargo install` into `~/.cargo/bin` |
| `npm run lint:rust` | `cargo fmt --check` + Clippy `-D warnings` + 200-line ratchet |

```bash
npm test
npm run build
npm run build:cpu
./scripts/build.sh --cuda
```

Hooks ([lefthook.yml](../lefthook.yml)): `commit-msg` → commitlint; `pre-commit` → `npm run lint:rust`, then `npm test`.

## Release archives

Lite CLI archives contain binaries and the catalog helper. They do not contain model weights. GigaAM bundles stay on the `gigaam-weights` tag.

| Host | Archive | Pack |
|------|---------|------|
| Termux aarch64 | `voxdecoder-android-aarch64.tar.gz` | `./scripts/pack-android.sh` |
| Linux x86_64 CPU | `voxdecoder-linux-x86_64.tar.gz` | `./scripts/pack-cli.sh linux-x86_64` |
| Linux x86_64 CUDA | `voxdecoder-linux-x86_64-cuda.tar.gz` | `./scripts/pack-cli.sh linux-x86_64-cuda` |
| macOS aarch64 | `voxdecoder-macos-aarch64.tar.gz` | `./scripts/pack-cli.sh macos-aarch64` |
| macOS x86_64 | `voxdecoder-macos-x86_64.tar.gz` | `./scripts/pack-cli.sh macos-x86_64` |
| Windows x64 | `voxdecoder-windows-x64.zip` | `./scripts/pack-cli.sh windows-x64` |

CUDA pack needs a Linux host with a CUDA toolkit. If `nvidia-smi` is absent, `scripts/build.sh --cuda` sets `CUDA_COMPUTE_CAP=80`. The CUDA archive still needs a host NVIDIA driver at runtime.

```bash
./scripts/pack-android.sh
./scripts/pack-cli.sh linux-x86_64
./scripts/pack-cli.sh linux-x86_64-cuda
./scripts/pack-cli.sh macos-aarch64
./scripts/pack-cli.sh macos-x86_64
./scripts/pack-cli.sh windows-x64
```

Release CI writes `checksums.txt` and publishes `install.sh` plus `install.ps1` with those archives.

CLI Release deploy is manual. Push the workflow to `main`, then GitHub Actions → **release-cli** → **Run workflow**, and enter a tag such as `v0.1.0`. A tag push does not publish a Release. Weights stay on `gigaam-weights`.

```bash
gh workflow run release-cli.yml -f version=v0.1.0
```
