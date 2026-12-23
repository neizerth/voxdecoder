#!/usr/bin/env bash
# Pack a lite CLI archive for one release host. No model weights.
#
# Usage:
#   ./scripts/pack-cli.sh linux-x86_64
#   ./scripts/pack-cli.sh linux-x86_64-cuda
#   ./scripts/pack-cli.sh macos-aarch64
#   ./scripts/pack-cli.sh macos-x86_64
#   ./scripts/pack-cli.sh windows-x64
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

kind="${1:-}"
if [[ -z "$kind" ]]; then
  echo "usage: $0 linux-x86_64|linux-x86_64-cuda|macos-aarch64|macos-x86_64|windows-x64" >&2
  exit 2
fi

desktop_bins=(
  vdctl vd-srv vd-mcp vd-pipeline vd-meeting vd-audio vd-preprocess vd-postprocess
  vd-url vd-assets vd-diarize vd-gigaam vd-fix-casing vd-fix-asr vd-fix-ai
  vd-fix-disfluency vd-fix-terms vd-fix-layout vd-fix-overlap
)

target=""
build_args=(--no-sweep)
exe=""
archive_ext="tar.gz"
catalog_src="$root/scripts/catalog.sh"
catalog_name="vd-catalog"

case "$kind" in
  linux-x86_64)
    build_args+=(--cpu)
    ;;
  linux-x86_64-cuda)
    build_args+=(--cuda)
    ;;
  macos-aarch64)
    ;;
  macos-x86_64)
    target="x86_64-apple-darwin"
    build_args+=(--cpu)
    ;;
  windows-x64)
    exe=".exe"
    archive_ext="zip"
    catalog_src="$root/scripts/catalog.ps1"
    catalog_name="vd-catalog.ps1"
    build_args+=(--cpu)
    case "$(uname -s)" in
      MINGW* | MSYS* | CYGWIN* | Windows_NT) ;;
      *)
        target="x86_64-pc-windows-gnu"
        if [[ -z "${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-}" ]] &&
          command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1; then
          export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc
        fi
        ;;
    esac
    ;;
  *)
    echo "unknown pack kind: $kind" >&2
    exit 2
    ;;
esac

chmod +x "$root/scripts/build.sh"
if [[ -n "$target" ]]; then
  rustup target add "$target" >/dev/null
  ./scripts/build.sh "${build_args[@]}" -- --target "$target"
  bin_dir="${CARGO_TARGET_DIR:-$root/target}/$target/release"
else
  ./scripts/build.sh "${build_args[@]}"
  bin_dir="${CARGO_TARGET_DIR:-$root/target}/release"
fi

stage="$(mktemp -d)"
stem="voxdecoder-$kind"
mkdir -p "$root/dist" "$stage/$stem"
for bin in "${desktop_bins[@]}"; do
  src="$bin_dir/${bin}${exe}"
  if [[ ! -f "$src" ]]; then
    echo "missing binary: $src" >&2
    exit 1
  fi
  cp "$src" "$stage/$stem/${bin}${exe}"
done
cp "$catalog_src" "$stage/$stem/$catalog_name"
if [[ -z "$exe" ]]; then
  chmod +x "$stage/$stem/"*
fi

archive="$root/dist/${stem}.${archive_ext}"
rm -f "$archive"
if [[ "$archive_ext" == "zip" ]]; then
  if command -v zip >/dev/null 2>&1; then
    (cd "$stage" && zip -qr "$archive" "$stem")
  else
    tar -a -cf "$archive" -C "$stage" "$stem"
  fi
else
  COPYFILE_DISABLE=1 tar -czf "$archive" -C "$stage" "$stem"
fi
rm -rf "$stage"

list_archive() {
  if [[ "$archive_ext" == "zip" ]]; then
    if command -v unzip >/dev/null 2>&1; then
      unzip -Z1 "$archive"
    else
      tar -tf "$archive"
    fi
  else
    tar -tzf "$archive"
  fi
}

if list_archive | grep -q '\.safetensors$'; then
  echo "archive must not contain model weights" >&2
  exit 1
fi

echo "$archive"
