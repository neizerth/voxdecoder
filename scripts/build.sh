#!/usr/bin/env bash
# Build Runtime capability binaries (same package set as Docker `runtime`).
#
# Platform features (ADR 0002):
#   macOS  → vd-gigaam/metal (unless --cpu)
#   Linux / Docker / --cpu → no Metal
#   CUDA → --cuda on Linux (vd-gigaam/cuda)
#
# Disk hygiene (target/ grows fast with debug+release deps):
#   Before: drop stale junk (default: untouched ≥7 days). Prefer
#           `cargo install cargo-sweep` for a proper sweep.
#   After:  always drop `incremental/` (rebuild speed only). On --release,
#           also drop `target/debug` so a release build does not leave a
#           second multi-GB tree behind.
#   Override: VD_SWEEP_DAYS=3, disable all: VD_SWEEP=0 or --no-sweep,
#             keep debug after release: VD_KEEP_DEBUG=1 or --keep-debug.
#
# Usage:
#   ./scripts/build.sh              # --release + host defaults + hygiene
#   ./scripts/build.sh --debug
#   ./scripts/build.sh --cpu        # force CPU (Docker / CI Linux)
#   ./scripts/build.sh --cuda       # Linux CUDA (vd-gigaam/cuda)
#   ./scripts/build.sh --no-sweep   # skip target hygiene
#   ./scripts/build.sh --keep-debug # release build, keep target/debug
#   ./scripts/build.sh -- <extra cargo args>
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

profile=(--release)
is_release=1
force_cpu=0
force_cuda=0
do_sweep=1
keep_debug=0
features=()
packages=(
  -p vdctl
  -p vd-srv
  -p vd-mcp
  -p vd-pipeline
  -p vd-meeting
  -p vd-audio
  -p vd-preprocess
  -p vd-postprocess
  -p vd-url
  -p vd-assets
  -p vd-diarize
  -p vd-gigaam
  -p vd-fix-casing
  -p vd-fix-asr
  -p vd-fix-ai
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
      is_release=0
      shift
      ;;
    --release)
      profile=(--release)
      is_release=1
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
    --keep-debug)
      keep_debug=1
      shift
      ;;
    --cuda)
      force_cuda=1
      shift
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
if [[ "${VD_KEEP_DEBUG:-0}" == "1" ]]; then
  keep_debug=1
fi

drop_incremental() {
  [[ -d target ]] || return 0
  local n=0
  while IFS= read -r -d '' entry; do
    rm -rf "$entry"
    n=$((n + 1))
  done < <(find target -type d -name incremental -print0 2>/dev/null || true)
  if [[ "$n" -gt 0 ]]; then
    echo "build.sh: dropped ${n} incremental/ tree(s)" >&2
  fi
}

sweep_old_target() {
  local days="${VD_SWEEP_DAYS:-7}"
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

post_build_hygiene() {
  [[ "$do_sweep" -eq 1 ]] || return 0
  drop_incremental
  # Release build already produced the bins we ship — debug tree is a second
  # multi-GB copy that quietly fills laptops. Keep with --keep-debug / VD_KEEP_DEBUG=1.
  if [[ "$is_release" -eq 1 && "$keep_debug" -eq 0 && -d target/debug ]]; then
    local before
    before="$(du -sh target/debug 2>/dev/null | awk '{print $1}')"
    echo "build.sh: removing target/debug (${before:-?}) after release build" >&2
    rm -rf target/debug
  fi
}

if [[ "$do_sweep" -eq 1 ]]; then
  # Free space before compile so a full workspace build does not OOM the disk.
  drop_incremental
  sweep_old_target
fi

os="$(uname -s 2>/dev/null || echo unknown)"
if [[ "$force_cuda" -eq 1 ]]; then
  if [[ "$os" != "Linux" ]]; then
    echo "build.sh: --cuda is Linux-only" >&2
    exit 2
  fi
  if [[ "$force_cpu" -eq 1 ]]; then
    echo "build.sh: --cuda and --cpu cannot be combined" >&2
    exit 2
  fi
  features=(--features vd-gigaam/cuda)
  if [[ -z "${CUDA_COMPUTE_CAP:-}" ]] && ! (command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi >/dev/null 2>&1); then
    export CUDA_COMPUTE_CAP=80
    echo "build.sh: no NVIDIA GPU detected → CUDA_COMPUTE_CAP=${CUDA_COMPUTE_CAP}" >&2
  fi
  echo "build.sh: Linux → enabling vd-gigaam/cuda" >&2
elif [[ "$force_cpu" -eq 0 && "$os" == "Darwin" ]]; then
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

echo "build.sh: ${cmd[*]}" >&2
"${cmd[@]}"
post_build_hygiene
echo "build.sh: done — $(du -sh target 2>/dev/null | awk '{print $1}') in target/" >&2
