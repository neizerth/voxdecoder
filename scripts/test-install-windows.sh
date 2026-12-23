#!/usr/bin/env bash
# Windows installer fixture. Uses host pwsh, or Docker PowerShell.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
fail() { echo "FAIL: $*" >&2; exit 1; }

if ! command -v pwsh >/dev/null 2>&1; then
  for candidate in /tmp/pwsh/pwsh "$HOME/.local/bin/pwsh"; do
    if [[ -x "$candidate" ]]; then
      PATH="$(dirname "$candidate"):$PATH"
      break
    fi
  done
fi

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

work="$(mktemp -d)"
cleanup() { kill "${server_pid:-}" >/dev/null 2>&1 || true; rm -rf "$work"; }
trap cleanup EXIT

host="$work/host"
stage="$work/stage/voxdecoder-windows-x64"
mkdir -p "$host" "$stage" "$work/bin" "$work/localapp" "$work/models"

for bin in vd-srv vd-audio; do
  cat > "$stage/${bin}.exe" <<EOF
#!/bin/sh
echo "$bin stub"
exit 0
EOF
  chmod +x "$stage/${bin}.exe"
done
cat > "$stage/vd-gigaam.exe" <<'EOF'
#!/bin/sh
if [ "${1:-}" = "install" ]; then
  name="$2"
  dest=""
  shift 2
  while [ $# -gt 0 ]; do
    case "$1" in
      --download-root) dest="$2"; shift 2 ;;
      *) shift ;;
    esac
  done
  mkdir -p "$dest/$name"
  printf 'safetensors-bytes' > "$dest/$name/model.safetensors"
  printf '{"model_name":"%s"}' "$name" > "$dest/$name/model.json"
  printf 'tokenizer' > "$dest/$name/tokenizer.model"
  exit 0
fi
echo "vd-gigaam stub"
exit 0
EOF
chmod +x "$stage/vd-gigaam.exe"
cp "$root/scripts/catalog.ps1" "$stage/vd-catalog.ps1"

pack_zip() {
  rm -f "$host/voxdecoder-windows-x64.zip"
  if command -v zip >/dev/null 2>&1; then
    (cd "$work/stage" && zip -qr "$host/voxdecoder-windows-x64.zip" voxdecoder-windows-x64)
  else
    tar -a -cf "$host/voxdecoder-windows-x64.zip" -C "$work/stage" voxdecoder-windows-x64
  fi
}
pack_zip
hash="$(sha256_file "$host/voxdecoder-windows-x64.zip")"
printf '%s  %s\n' "$hash" "voxdecoder-windows-x64.zip" > "$host/checksums.txt"

port="$(python3 - <<'PY'
import socket
s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()
PY
)"
python3 -m http.server "$port" --directory "$host" >/dev/null 2>&1 &
server_pid=$!
sleep 0.2

pwsh_run() {
  if command -v pwsh >/dev/null 2>&1; then
    pwsh -NoProfile -File "$@"
    return
  fi
  docker run --rm --platform linux/amd64 \
    -v "$root:/src" -v "$work:/work" \
    -e LOCALAPPDATA="${LOCALAPPDATA:-/work/localapp}" \
    -e VD_MODELS_DIR="${VD_MODELS_DIR:-}" \
    -e VD_INSTALL_BIN_DIR="${VD_INSTALL_BIN_DIR:-/work/bin}" \
    -e VD_RELEASE_BASE="${VD_RELEASE_BASE:-http://host.docker.internal:${port}}" \
    -e VD_INSTALL_NONINTERACTIVE="${VD_INSTALL_NONINTERACTIVE:-1}" \
    -e VD_INSTALL_SKIP_PKG="${VD_INSTALL_SKIP_PKG:-1}" \
    -e VD_INSTALL_SKIP_PATH="${VD_INSTALL_SKIP_PATH:-1}" \
    -e VD_INSTALL_MODEL="${VD_INSTALL_MODEL:-gigaam/v3_e2e_ctc}" \
    mcr.microsoft.com/powershell:latest \
    pwsh -NoProfile -File "$@"
}

echo "== windows catalog root =="
if command -v pwsh >/dev/null 2>&1; then
  got="$(LOCALAPPDATA="$work/localapp" VD_MODELS_DIR= pwsh -NoProfile -File "$root/scripts/catalog.ps1" root)"
else
  got="$(docker run --rm --platform linux/amd64 -v "$root:/src" -e LOCALAPPDATA=/tmp/localapp \
    mcr.microsoft.com/powershell:latest pwsh -NoProfile -File /src/scripts/catalog.ps1 root)"
fi
echo "$got" | grep -q 'voxdecoder[/\\]models' || fail "windows catalog root was $got"

echo "== windows checksum mismatch =="
printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" "voxdecoder-windows-x64.zip" > "$host/checksums.txt"
if command -v pwsh >/dev/null 2>&1; then
  if LOCALAPPDATA="$work/localapp" \
    VD_INSTALL_BIN_DIR="$work/bin" \
    VD_RELEASE_BASE="http://127.0.0.1:${port}" \
    VD_INSTALL_NONINTERACTIVE=1 \
    VD_INSTALL_SKIP_PKG=1 \
    VD_INSTALL_SKIP_PATH=1 \
    pwsh -NoProfile -File "$root/scripts/install.ps1"; then
    fail "bad windows checksum should fail"
  fi
  script="/src/scripts/install.ps1"
else
  if docker run --rm --platform linux/amd64 \
    -v "$root:/src" -v "$work:/work" \
    -e LOCALAPPDATA=/work/localapp \
    -e VD_INSTALL_BIN_DIR=/work/bin \
    -e VD_RELEASE_BASE="http://host.docker.internal:${port}" \
    -e VD_INSTALL_NONINTERACTIVE=1 \
    -e VD_INSTALL_SKIP_PKG=1 \
    -e VD_INSTALL_SKIP_PATH=1 \
    mcr.microsoft.com/powershell:latest \
    pwsh -NoProfile -File /src/scripts/install.ps1; then
    fail "bad windows checksum should fail"
  fi
fi
[[ ! -e "$work/bin/vd-gigaam.exe" ]] || fail "bad checksum still installed windows binaries"

echo "== windows bins and wizard =="
printf '%s  %s\n' "$hash" "voxdecoder-windows-x64.zip" > "$host/checksums.txt"
if command -v pwsh >/dev/null 2>&1; then
  LOCALAPPDATA="$work/localapp" \
  VD_INSTALL_BIN_DIR="$work/bin" \
  VD_MODELS_DIR="$work/models" \
  VD_RELEASE_BASE="http://127.0.0.1:${port}" \
  VD_INSTALL_NONINTERACTIVE=1 \
  VD_INSTALL_SKIP_PKG=1 \
  VD_INSTALL_SKIP_PATH=1 \
  VD_INSTALL_MODEL="gigaam/v3_e2e_ctc" \
    pwsh -NoProfile -File "$root/scripts/install.ps1"
else
  docker run --rm --platform linux/amd64 \
    -v "$root:/src" -v "$work:/work" \
    -e LOCALAPPDATA=/work/localapp \
    -e VD_INSTALL_BIN_DIR=/work/bin \
    -e VD_MODELS_DIR=/work/models \
    -e VD_RELEASE_BASE="http://host.docker.internal:${port}" \
    -e VD_INSTALL_NONINTERACTIVE=1 \
    -e VD_INSTALL_SKIP_PKG=1 \
    -e VD_INSTALL_SKIP_PATH=1 \
    -e VD_INSTALL_MODEL="gigaam/v3_e2e_ctc" \
    mcr.microsoft.com/powershell:latest \
    pwsh -NoProfile -File /src/scripts/install.ps1
fi

[[ -f "$work/bin/vd-gigaam.exe" ]] || fail "windows vd-gigaam not installed"
[[ -f "$work/bin/vd-srv.exe" ]] || fail "windows vd-srv not installed"
[[ -f "$work/bin/vd-audio.exe" ]] || fail "windows vd-audio not installed"
[[ -f "$work/models/gigaam/v3_e2e_ctc/model.safetensors" ]] || fail "windows wizard did not install default GigaAM model"

echo "windows installer tests ok"
