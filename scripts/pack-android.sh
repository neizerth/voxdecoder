#!/usr/bin/env bash
# Cross-compile the Termux Runtime set and pack voxdecoder-android-aarch64.tar.gz.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"

ndk="${ANDROID_NDK_HOME:-${NDK_HOME:-}}"
if [[ -z "$ndk" ]]; then
  if [[ -d "${HOME}/Library/Android/sdk/ndk/27.1.12297006" ]]; then
    ndk="${HOME}/Library/Android/sdk/ndk/27.1.12297006"
  elif [[ -d /usr/local/lib/android/sdk/ndk/27.1.12297006 ]]; then
    ndk="/usr/local/lib/android/sdk/ndk/27.1.12297006"
  else
    echo "ANDROID_NDK_HOME is required" >&2
    exit 1
  fi
fi

host_tag="darwin-x86_64"
if [[ -d "$ndk/toolchains/llvm/prebuilt/darwin-aarch64" ]]; then
  host_tag="darwin-aarch64"
elif [[ -d "$ndk/toolchains/llvm/prebuilt/linux-x86_64" ]]; then
  host_tag="linux-x86_64"
elif [[ -d "$ndk/toolchains/llvm/prebuilt/darwin-x86_64" ]]; then
  host_tag="darwin-x86_64"
fi
prebuilt="$ndk/toolchains/llvm/prebuilt/$host_tag"
linker="$prebuilt/bin/aarch64-linux-android24-clang"
if [[ ! -x "$linker" ]]; then
  echo "missing Android linker: $linker" >&2
  exit 1
fi

export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$linker"
export CC_aarch64_linux_android="$linker"
export AR_aarch64_linux_android="$prebuilt/bin/llvm-ar"
export ANDROID_NDK_HOME="$ndk"

rustup target add aarch64-linux-android >/dev/null

packages=(
  -p vd-gigaam
  -p vd-srv
  -p vd-audio
  -p vd-pipeline
  -p vd-preprocess
  -p vd-assets
  -p vd-postprocess
  -p vd-fix-casing
  -p vd-fix-asr
  -p vd-fix-terms
  -p vd-fix-layout
  -p vd-fix-disfluency
  -p vd-fix-overlap
  -p vd-fix-ai
)

cargo build --release --target aarch64-linux-android "${packages[@]}"

stage="$(mktemp -d)"
out_dir="$root/dist"
mkdir -p "$out_dir" "$stage/voxdecoder-android-aarch64"
bins=(
  vd-gigaam vd-srv vd-audio vd-pipeline vd-preprocess vd-assets vd-postprocess
  vd-fix-casing vd-fix-asr vd-fix-terms vd-fix-layout vd-fix-disfluency
  vd-fix-overlap vd-fix-ai
)
for bin in "${bins[@]}"; do
  cp "$root/target/aarch64-linux-android/release/$bin" "$stage/voxdecoder-android-aarch64/$bin"
done
cp "$root/scripts/catalog.sh" "$stage/voxdecoder-android-aarch64/vd-catalog"
chmod +x "$stage/voxdecoder-android-aarch64/"*

archive="$out_dir/voxdecoder-android-aarch64.tar.gz"
COPYFILE_DISABLE=1 COPYFILE_DISABLE=1 tar -czf "$archive" -C "$stage" voxdecoder-android-aarch64
rm -rf "$stage"

if tar -tzf "$archive" | grep -q '\.safetensors$'; then
  echo "archive must not contain model weights" >&2
  exit 1
fi

echo "$archive"
