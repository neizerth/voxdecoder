# Rust quality gates

Pinned toolchain: [`rust-toolchain.toml`](../../../../rust-toolchain.toml) (`stable` + `rustfmt` + `clippy` + `rust-analyzer`).

| Tool | Config | Command |
|------|--------|---------|
| rustfmt | [`rustfmt.toml`](../../../../rustfmt.toml) | `cargo fmt --all -- --check` |
| clippy | [`clippy.toml`](../../../../clippy.toml) + workspace lints in root `Cargo.toml` | `cargo clippy --workspace --all-targets -- -D warnings` |
| metrics | [`scripts/lint-metrics.sh`](../../../../scripts/lint-metrics.sh) + [`clippy.toml`](../../../../clippy.toml) | `./scripts/lint-metrics.sh` |
| tests (I/O) | `src/crates/{vd-artifact,vd-output}/tests/unit/` | `./scripts/test.sh crates` |
| tests (CLI) | `src/cli/fix/vd-fix-asr/tests/{unit,e2e}/` | `./scripts/test.sh vd-fix-asr` |

**Status: implemented.** Workspace members: shared crates + `vd-fix-asr`. Optional downloadable `assets/` remain future work.

Shared crates: [`src/crates/`](../../../crates/). Change artifact / `.fixed.` / progress there — not in this crate. ASR-only `context/` / `visit_text_spans` stay here.

From repo root:

```bash
rustup show
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p vd-artifact -p vd-output -p vd-progress
cargo test -p vd-fix-asr
```

Git hooks ([lefthook.yml](../../../../lefthook.yml)): `npm install` installs lefthook; `pre-commit` runs `npm run lint:rust`, then `npm test`; `commit-msg` runs commitlint (conventional commits).

`unsafe` is forbidden workspace-wide. Clippy `pedantic` / `nursery` are denied. CI and `npm run lint:rust` run rustfmt, Clippy, and the 200-line ratchet.

Layout: [STRUCTURE.md](STRUCTURE.md) (see **Shared crates?**).
