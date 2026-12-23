# Rust quality gates

Pinned toolchain: [`rust-toolchain.toml`](../../../../rust-toolchain.toml) (`stable` + `rustfmt` + `clippy` + `rust-analyzer`).

| Tool | Config | Command |
|------|--------|---------|
| rustfmt | [`rustfmt.toml`](../../../../rustfmt.toml) | `cargo fmt --all -- --check` |
| clippy | [`clippy.toml`](../../../../clippy.toml) + workspace lints in root `Cargo.toml` | `cargo clippy --workspace --all-targets -- -D warnings` |
| metrics | [`scripts/lint-metrics.sh`](../../../../scripts/lint-metrics.sh) + [`clippy.toml`](../../../../clippy.toml) | `./scripts/lint-metrics.sh` |
| tests | `src/cli/transcribe/vd-gigaam/tests/{unit,e2e}/` | `./scripts/test.sh vd-gigaam` / `npm test` |

From repo root:

```bash
rustup show                    # should pick repo toolchain
cargo fmt --all
cargo clippy --workspace --all-targets -- -D warnings
npm test                       # all CLI packages (see package.json)
npm test
# or:
./scripts/test.sh vd-gigaam
```

Git hooks ([lefthook.yml](../../../../lefthook.yml)): `npm install` installs lefthook; `pre-commit` runs `npm run lint:rust`, then `npm test`; `commit-msg` runs commitlint (conventional commits).

`unsafe` is forbidden workspace-wide. Clippy `pedantic` / `nursery` are denied. CI and `npm run lint:rust` run rustfmt, Clippy, and the 200-line ratchet.
