#!/usr/bin/env bash
# Build Runtime capability binaries (same package set as Docker `runtime`).
#
# Platform features (ADR 0002):
#   macOS  → vd-gigaam/metal (unless --cpu)
#   Linux / Docker / --cpu → no Metal
#   CUDA features → future (--cuda when wired)
#
# Before build, drops stale `target/` junk (default: untouched ≥14 days) so debug+
# release deps do not grow without bound. Override: VD_SWEEP_DAYS=7, disable:
# VD_SWEEP=0 or --no-sweep. Prefer `cargo install cargo-sweep` for a proper sweep.
#
# Usage:
#   ./scripts/build.sh              # --release + host defaults
#   ./scripts/build.sh --debug
#   ./scripts/build.sh --cpu        # force CPU (Docker / CI Linux)
#   ./scripts/build.sh --no-sweep   # skip target hygiene
#   ./scripts/build.sh -- <extra cargo args>
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

profile=(--release)
force_cpu=0
do_sweep=1
features=()
packages=(
  -p vdctl
  -p vd-srv
  -p vd-mcp
  -p vd-pipeline
  -p vd-meeting
  -p vd-preprocess
  -p vd-postprocess
  -p vd-url
  -p vd-assets
  -p vd-diarize
  -p vd-gigaam
  -p vd-fix-casing
  -p vd-fix-asr
  -p vd-fix-disfluency
  -p vd-fix-terms
  -p vd-fix-layout
  -p vd-fix-overlap
)

extra=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --debug | --dev)
      profile=()
      shift
      ;;
    --release)
      profile=(--release)
      shift
      ;;
    --cpu)
      force_cpu=1
      shift
      ;;
    --no-sweep)
      do_sweep=0
      shift
      ;;
    --cuda)
      echo "build.sh: --cuda not wired yet (ADR 0002 future)" >&2
      exit 2
      ;;
    --)
      shift
      extra+=("$@")
      break
      ;;
    *)
      extra+=("$1")
      shift
      ;;
  esac
done

# Docker / CI can also set VD_BUILD_FORCE_CPU=1
if [[ "${VD_BUILD_FORCE_CPU:-}" == "1" ]]; then
  force_cpu=1
fi
if [[ "${VD_SWEEP:-1}" == "0" ]]; then
  do_sweep=0
fi

sweep_old_target() {
  local days="${VD_SWEEP_DAYS:-14}"
  [[ -d target ]] || return 0

  if cargo sweep -h >/dev/null 2>&1; then
    echo "build.sh: sweeping target/ older than ${days}d (cargo sweep)" >&2
    # Non-fatal: sweep must not block a build.
    cargo sweep --time "$days" || echo "build.sh: cargo sweep failed (continuing)" >&2
    return 0
  fi

  # Fallback without cargo-sweep: drop stale entries *inside* incremental/
  # (the incremental/ dir itself is often touched by newer crates).
  echo "build.sh: cargo-sweep not installed — pruning incremental/* older than ${days}d" >&2
  echo "build.sh: tip: cargo install cargo-sweep  # fuller target hygiene" >&2
  local inc entry
  while IFS= read -r -d '' inc; do
    while IFS= read -r -d '' entry; do
      rm -rf "$entry"
    done < <(find "$inc" -mindepth 1 -maxdepth 1 -mtime +"$days" -print0 2>/dev/null || true)
  done < <(find target -type d -name incremental -print0 2>/dev/null || true)
}

if [[ "$do_sweep" -eq 1 ]]; then
  sweep_old_target
fi

os="$(uname -s 2>/dev/null || echo unknown)"
if [[ "$force_cpu" -eq 0 && "$os" == "Darwin" ]]; then
  features=(--features vd-gigaam/metal)
  echo "build.sh: macOS → enabling vd-gigaam/metal" >&2
else
  echo "build.sh: CPU build (no Metal features)" >&2
fi

cmd=(cargo build "${profile[@]}" "${packages[@]}")
if [[ ${#features[@]} -gt 0 ]]; then
  cmd+=("${features[@]}")
fi
if [[ ${#extra[@]} -gt 0 ]]; then
  cmd+=("${extra[@]}")
fi
exec "${cmd[@]}"
