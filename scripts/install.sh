#!/usr/bin/env bash
# Unix bootstrap: Termux, Linux, and macOS. Packages, host archive, checksum, wizard.
set -euo pipefail

RELEASE_BASE="${VD_RELEASE_BASE:-https://github.com/neizerth/voxdecoder/releases/latest/download}"

is_termux() {
  [[ -n "${TERMUX_VERSION:-}" ]] || [[ "${PREFIX:-}" == *com.termux* ]] || [[ "${VD_INSTALL_OS:-}" == "termux" ]]
}

host_os() {
  if [[ -n "${VD_INSTALL_OS:-}" ]]; then
    printf '%s\n' "$VD_INSTALL_OS"
    return
  fi
  if is_termux; then
    printf '%s\n' "termux"
    return
  fi
  case "$(uname -s)" in
    Linux) printf '%s\n' "linux" ;;
    Darwin) printf '%s\n' "darwin" ;;
    *)
      echo "unsupported OS: $(uname -s)" >&2
      exit 1
      ;;
  esac
}

host_arch() {
  if [[ -n "${VD_INSTALL_ARCH:-}" ]]; then
    printf '%s\n' "$VD_INSTALL_ARCH"
    return
  fi
  case "$(uname -m)" in
    x86_64 | amd64) printf '%s\n' "x86_64" ;;
    aarch64 | arm64) printf '%s\n' "aarch64" ;;
    *)
      echo "unsupported arch: $(uname -m)" >&2
      exit 1
      ;;
  esac
}

nvidia_present() {
  if [[ "${VD_INSTALL_NVIDIA:-}" == "1" ]]; then
    return 0
  fi
  if [[ "${VD_INSTALL_NVIDIA:-}" == "0" ]]; then
    return 1
  fi
  command -v nvidia-smi >/dev/null 2>&1 && nvidia-smi >/dev/null 2>&1
}

archive_name() {
  if [[ -n "${VD_INSTALL_ARCHIVE:-}" ]]; then
    printf '%s\n' "$VD_INSTALL_ARCHIVE"
    return
  fi
  local os arch
  os="$(host_os)"
  arch="$(host_arch)"
  case "$os:$arch" in
    termux:aarch64) printf '%s\n' "voxdecoder-android-aarch64.tar.gz" ;;
    linux:x86_64)
      if nvidia_present; then
        printf '%s\n' "voxdecoder-linux-x86_64-cuda.tar.gz"
      else
        printf '%s\n' "voxdecoder-linux-x86_64.tar.gz"
      fi
      ;;
    darwin:aarch64) printf '%s\n' "voxdecoder-macos-aarch64.tar.gz" ;;
    darwin:x86_64) printf '%s\n' "voxdecoder-macos-x86_64.tar.gz" ;;
    *)
      echo "unsupported host: $os $arch" >&2
      exit 1
      ;;
  esac
}

bin_dir() {
  if [[ -n "${VD_INSTALL_BIN_DIR:-}" ]]; then
    printf '%s\n' "$VD_INSTALL_BIN_DIR"
    return
  fi
  if [[ "$(host_os)" == "termux" ]]; then
    printf '%s\n' "${PREFIX:-/data/data/com.termux/files/usr}/bin"
    return
  fi
  printf '%s\n' "${HOME}/.local/bin"
}

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

need_cmd() {
  command -v "$1" >/dev/null 2>&1
}

try_pkg_install() {
  local tool="$1"
  local os
  os="$(host_os)"
  if [[ "$os" == "termux" ]] && need_cmd pkg; then
    pkg install -y "$tool"
    return
  fi
  if [[ "$os" == "darwin" ]] && need_cmd brew; then
    brew install "$tool"
    return
  fi
  if [[ "$os" == "linux" ]]; then
    if need_cmd apt-get; then
      if [[ "$(id -u)" -eq 0 ]]; then
        apt-get update -y && apt-get install -y "$tool"
      elif need_cmd sudo; then
        sudo apt-get update -y && sudo apt-get install -y "$tool"
      fi
      return
    fi
    if need_cmd dnf; then
      if [[ "$(id -u)" -eq 0 ]]; then
        dnf install -y "$tool"
      elif need_cmd sudo; then
        sudo dnf install -y "$tool"
      fi
      return
    fi
    if need_cmd pacman; then
      if [[ "$(id -u)" -eq 0 ]]; then
        pacman -Sy --noconfirm "$tool"
      elif need_cmd sudo; then
        sudo pacman -Sy --noconfirm "$tool"
      fi
      return
    fi
  fi
}

install_packages() {
  if [[ "${VD_INSTALL_SKIP_PKG:-}" == "1" ]]; then
    return
  fi
  local tool
  for tool in curl ffmpeg; do
    if need_cmd "$tool"; then
      continue
    fi
    try_pkg_install "$tool" || true
    if ! need_cmd "$tool"; then
      echo "$tool is missing" >&2
      exit 1
    fi
  done
}

catalog_bin() {
  local dest="$1"
  if [[ -x "$dest/vd-catalog" ]]; then
    printf '%s\n' "$dest/vd-catalog"
    return
  fi
  local here
  here="$(cd "$(dirname "$0")" && pwd)"
  if [[ -x "$here/catalog.sh" ]]; then
    printf '%s\n' "$here/catalog.sh"
    return
  fi
  echo "vd-catalog is missing" >&2
  exit 1
}

default_models_dir() {
  if [[ -n "${VD_MODELS_DIR:-}" ]]; then
    printf '%s\n' "$VD_MODELS_DIR"
    return
  fi
  printf '%s\n' "${HOME}/.cache/voxdecoder/models"
}

run_wizard() {
  local dest="$1"
  local catalog choice default_model
  catalog="$(catalog_bin "$dest")"
  default_model="${VD_INSTALL_MODEL:-gigaam/v3_e2e_ctc}"
  export VD_MODELS_DIR="${VD_MODELS_DIR:-$(default_models_dir)}"
  mkdir -p "$VD_MODELS_DIR"
  if [[ "${VD_INSTALL_NONINTERACTIVE:-}" == "1" ]]; then
    choice="$default_model"
  else
    echo "Model catalog:"
    "$catalog" list --wizard | nl -w2 -s') '
    printf 'Choose model [%s]: ' "$default_model"
    read -r choice || true
    if [[ -z "$choice" ]]; then
      choice="$default_model"
    elif [[ "$choice" =~ ^[0-9]+$ ]]; then
      choice="$("$catalog" list --wizard | sed -n "${choice}p")"
    fi
  fi
  "$catalog" install "$choice"
}

if [[ "${1:-}" == "--print-archive" ]]; then
  archive_name
  exit 0
fi

main() {
  install_packages
  local work archive checksums expected got dest name stem
  name="$(archive_name)"
  dest="$(bin_dir)"
  work="$(mktemp -d)"
  trap "rm -rf '$work'" EXIT
  archive="$work/$name"
  checksums="$work/checksums.txt"
  curl -fsSL "$RELEASE_BASE/$name" -o "$archive"
  curl -fsSL "$RELEASE_BASE/checksums.txt" -o "$checksums"
  expected="$(awk -v n="$name" '$2 == n { print $1 }' "$checksums")"
  if [[ -z "$expected" ]]; then
    echo "checksum mismatch: checksums.txt has no entry for $name" >&2
    exit 1
  fi
  got="$(sha256_file "$archive")"
  if [[ "$got" != "$expected" ]]; then
    echo "checksum mismatch for $name: expected $expected, got $got" >&2
    exit 1
  fi
  mkdir -p "$work/unpack" "$dest"
  tar -xzf "$archive" -C "$work/unpack"
  stem="${name%.tar.gz}"
  local src="$work/unpack"
  if [[ -d "$work/unpack/$stem" ]]; then
    src="$work/unpack/$stem"
  fi
  local bin
  for bin in "$src"/*; do
    [[ -f "$bin" ]] || continue
    cp "$bin" "$dest/$(basename "$bin")"
    chmod +x "$dest/$(basename "$bin")"
  done
  export PATH="$dest:$PATH"
  command -v vd-gigaam >/dev/null
  command -v vd-srv >/dev/null
  command -v vd-audio >/dev/null
  run_wizard "$dest"
  echo "Install complete. Binaries are in $dest"
  case ":$PATH:" in
    *":$dest:"*) ;;
    *) echo "Add $dest to PATH" ;;
  esac
}

main "$@"
