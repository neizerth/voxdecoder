#!/usr/bin/env bash
# E2E installer checks against a local HTTP fixture.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
fail() { echo "FAIL: $*" >&2; exit 1; }

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

work="$(mktemp -d)"
cleanup() { kill "${server_pid:-}" >/dev/null 2>&1 || true; kill "${gpid:-}" >/dev/null 2>&1 || true; rm -rf "$work"; }
trap cleanup EXIT

echo "== archive selection =="
got="$(VD_INSTALL_OS=termux VD_INSTALL_ARCH=aarch64 bash "$root/scripts/install.sh" --print-archive)"
[[ "$got" == "voxdecoder-android-aarch64.tar.gz" ]] || fail "termux archive was $got"
got="$(VD_INSTALL_OS=linux VD_INSTALL_ARCH=x86_64 VD_INSTALL_NVIDIA=0 bash "$root/scripts/install.sh" --print-archive)"
[[ "$got" == "voxdecoder-linux-x86_64.tar.gz" ]] || fail "linux cpu archive was $got"
got="$(VD_INSTALL_OS=linux VD_INSTALL_ARCH=x86_64 VD_INSTALL_NVIDIA=1 bash "$root/scripts/install.sh" --print-archive)"
[[ "$got" == "voxdecoder-linux-x86_64-cuda.tar.gz" ]] || fail "linux cuda archive was $got"
got="$(VD_INSTALL_OS=darwin VD_INSTALL_ARCH=aarch64 bash "$root/scripts/install.sh" --print-archive)"
[[ "$got" == "voxdecoder-macos-aarch64.tar.gz" ]] || fail "macos arm archive was $got"
got="$(VD_INSTALL_OS=darwin VD_INSTALL_ARCH=x86_64 bash "$root/scripts/install.sh" --print-archive)"
[[ "$got" == "voxdecoder-macos-x86_64.tar.gz" ]] || fail "macos intel archive was $got"

host_archive="$(bash "$root/scripts/install.sh" --print-archive)"
host="$work/host"
stem="${host_archive%.tar.gz}"
stage="$work/stage/$stem"
mkdir -p "$host" "$stage" "$work/bin" "$work/pkgbin"

for bin in vd-gigaam vd-srv vd-audio vd-catalog; do
  cat > "$stage/$bin" <<EOF
#!/bin/sh
echo "$bin stub"
exit 0
EOF
  chmod +x "$stage/$bin"
done
cp "$root/scripts/catalog.sh" "$stage/vd-catalog"
chmod +x "$stage/vd-catalog"

tar -czf "$host/$host_archive" -C "$work/stage" "$stem"
hash="$(sha256_file "$host/$host_archive")"
printf '%s  %s\n' "$hash" "$host_archive" > "$host/checksums.txt"

cat > "$work/pkgbin/pkg" <<'EOF'
#!/bin/sh
echo "pkg $*" >> "${VD_TEST_PKG_LOG}"
exit 0
EOF
chmod +x "$work/pkgbin/pkg"

port="$(python3 - <<'PY'
import socket
s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()
PY
)"
python3 -m http.server "$port" --directory "$host" >/dev/null 2>&1 &
server_pid=$!
sleep 0.2

echo "== installer checksum mismatch =="
printf '%s  %s\n' "0000000000000000000000000000000000000000000000000000000000000000" "$host_archive" > "$host/checksums.txt"
if VD_INSTALL_BIN_DIR="$work/prefix/bin" \
  HOME="$work/home" \
  PATH="$work/pkgbin:$PATH" \
  VD_RELEASE_BASE="http://127.0.0.1:${port}" \
  VD_INSTALL_NONINTERACTIVE=1 \
  VD_INSTALL_SKIP_PKG=1 \
  bash "$root/scripts/install.sh"; then
  fail "bad archive checksum should fail"
fi
[[ ! -e "$work/prefix/bin/vd-gigaam" ]] || fail "bad checksum still installed binaries"

echo "== desktop missing ffmpeg without package manager =="
mkdir -p "$work/nocmd" "$work/empty-pkg"
for tool in curl tar mktemp awk bash cp chmod mkdir rm mv cat sed grep dirname basename gzip uname id; do
  ln -sf "$(command -v "$tool")" "$work/nocmd/$tool"
done
if command -v sha256sum >/dev/null 2>&1; then
  ln -sf "$(command -v sha256sum)" "$work/nocmd/sha256sum"
else
  ln -sf "$(command -v shasum)" "$work/nocmd/shasum"
fi
if VD_INSTALL_OS=linux \
  VD_INSTALL_ARCH=x86_64 \
  VD_INSTALL_NVIDIA=0 \
  VD_INSTALL_BIN_DIR="$work/prefix-ffmpeg/bin" \
  HOME="$work/home" \
  PATH="$work/nocmd" \
  VD_RELEASE_BASE="http://127.0.0.1:${port}" \
  VD_INSTALL_NONINTERACTIVE=1 \
  bash "$root/scripts/install.sh" 2>"$work/ffmpeg.err"; then
  fail "missing ffmpeg without a package manager should fail"
fi
grep -q 'ffmpeg is missing' "$work/ffmpeg.err" || fail "missing ffmpeg error did not name ffmpeg"

echo "== installer packages, bins, wizard =="
printf '%s  %s\n' "$hash" "$host_archive" > "$host/checksums.txt"

gigaam_host="$work/gigaam-host"
mkdir -p "$gigaam_host" "$work/gpack"
printf 'safetensors-bytes' > "$work/gpack/model.safetensors"
printf '{"model_name":"v3_e2e_ctc","decoder":"ctc"}' > "$work/gpack/model.json"
printf 'tokenizer' > "$work/gpack/tokenizer.model"
tar -cf - -C "$work/gpack" model.safetensors model.json tokenizer.model \
  | zstd -q -o "$gigaam_host/gigaam-v3_e2e_ctc-safetensors.tar.zst"
ghash="$(sha256_file "$gigaam_host/gigaam-v3_e2e_ctc-safetensors.tar.zst")"
gport="$(python3 - <<'PY'
import socket
s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()
PY
)"
python3 -m http.server "$gport" --directory "$gigaam_host" >/dev/null 2>&1 &
gpid=$!
sleep 0.2

cargo build -p vd-gigaam --quiet
cp "$root/target/debug/vd-gigaam" "$stage/vd-gigaam"
tar -czf "$host/$host_archive" -C "$work/stage" "$stem"
hash="$(sha256_file "$host/$host_archive")"
printf '%s  %s\n' "$hash" "$host_archive" > "$host/checksums.txt"

# Termux package path: hide ffmpeg and require pkg.
if [[ "$(uname -s)" == "Linux" || -n "${TERMUX_VERSION:-}" || "$(uname -s)" == "Darwin" ]]; then
  :
fi
PREFIX="$work/termux-prefix" \
HOME="$work/home" \
PATH="$work/pkgbin:$work/nocmd:$(dirname "$(command -v ffmpeg)"):$PATH" \
VD_TEST_PKG_LOG="$work/pkg.log" \
VD_INSTALL_OS=termux \
VD_INSTALL_ARCH=aarch64 \
VD_INSTALL_ARCHIVE="$host_archive" \
VD_INSTALL_BIN_DIR="$work/termux-prefix/bin" \
VD_RELEASE_BASE="http://127.0.0.1:${port}" \
VD_INSTALL_NONINTERACTIVE=1 \
VD_INSTALL_MODEL="gigaam/v3_e2e_ctc" \
VD_MODELS_DIR="$work/models" \
VD_GIGAAM_WEIGHTS_BASE="http://127.0.0.1:${gport}" \
VD_GIGAAM_WEIGHTS_SHA256="$ghash" \
VD_GIGAAM_PYTHON="/no/such/vd-gigaam-python" \
  bash "$root/scripts/install.sh"

# Host install with packages skipped; ffmpeg stays on the real PATH via nocmd omission.
VD_INSTALL_BIN_DIR="$work/prefix/bin" \
HOME="$work/home" \
PATH="$PATH" \
VD_RELEASE_BASE="http://127.0.0.1:${port}" \
VD_INSTALL_NONINTERACTIVE=1 \
VD_INSTALL_SKIP_PKG=1 \
VD_INSTALL_MODEL="gigaam/v3_e2e_ctc" \
VD_MODELS_DIR="$work/models-host" \
VD_GIGAAM_WEIGHTS_BASE="http://127.0.0.1:${gport}" \
VD_GIGAAM_WEIGHTS_SHA256="$ghash" \
VD_GIGAAM_PYTHON="/no/such/vd-gigaam-python" \
  bash "$root/scripts/install.sh"

[[ -x "$work/prefix/bin/vd-gigaam" ]] || fail "vd-gigaam not installed"
[[ -x "$work/prefix/bin/vd-srv" ]] || fail "vd-srv not installed"
[[ -x "$work/prefix/bin/vd-audio" ]] || fail "vd-audio not installed"
"$work/prefix/bin/vd-srv" | grep -q 'vd-srv stub' || fail "vd-srv is not runnable"
[[ -f "$work/models-host/gigaam/v3_e2e_ctc/model.safetensors" ]] || fail "wizard did not install default GigaAM model"

echo "== termux pkg install =="
# Host wizard already covered model download. Keep a stub vd-gigaam here.
cat > "$stage/vd-gigaam" <<'EOF'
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
chmod +x "$stage/vd-gigaam"
tar -czf "$host/$host_archive" -C "$work/stage" "$stem"
hash="$(sha256_file "$host/$host_archive")"
printf '%s  %s\n' "$hash" "$host_archive" > "$host/checksums.txt"
# Hide ffmpeg, keep pkg, force Termux.
mkdir -p "$work/nocmd-termux"
for tool in curl tar mktemp awk bash cp chmod mkdir rm mv cat sed grep dirname basename gzip uname id; do
  ln -sf "$(command -v "$tool")" "$work/nocmd-termux/$tool"
done
if command -v sha256sum >/dev/null 2>&1; then
  ln -sf "$(command -v sha256sum)" "$work/nocmd-termux/sha256sum"
else
  ln -sf "$(command -v shasum)" "$work/nocmd-termux/shasum"
fi
# Fake pkg that also "installs" ffmpeg onto PATH.
cat > "$work/pkgbin/pkg" <<EOF
#!/bin/sh
echo "pkg \$*" >> "\${VD_TEST_PKG_LOG}"
mkdir -p "$work/pkgbin"
printf '#!/bin/sh\nexit 0\n' > "$work/pkgbin/ffmpeg"
chmod +x "$work/pkgbin/ffmpeg"
exit 0
EOF
chmod +x "$work/pkgbin/pkg"
: > "$work/pkg.log"
PREFIX="$work/termux-prefix" \
HOME="$work/home" \
PATH="$work/pkgbin:$work/nocmd-termux" \
VD_TEST_PKG_LOG="$work/pkg.log" \
VD_INSTALL_OS=termux \
VD_INSTALL_ARCH=aarch64 \
VD_INSTALL_ARCHIVE="$host_archive" \
VD_INSTALL_BIN_DIR="$work/termux-prefix/bin" \
VD_RELEASE_BASE="http://127.0.0.1:${port}" \
VD_INSTALL_NONINTERACTIVE=1 \
VD_INSTALL_SKIP_PKG=0 \
VD_INSTALL_MODEL="gigaam/v3_e2e_ctc" \
VD_MODELS_DIR="$work/models-termux" \
VD_GIGAAM_WEIGHTS_BASE="http://127.0.0.1:${gport}" \
VD_GIGAAM_WEIGHTS_SHA256="$ghash" \
VD_GIGAAM_PYTHON="/no/such/vd-gigaam-python" \
  bash "$root/scripts/install.sh"
grep -q 'pkg install -y' "$work/pkg.log" || fail "installer did not call pkg install"
[[ -x "$work/termux-prefix/bin/vd-gigaam" ]] || fail "termux vd-gigaam not installed"

echo "installer tests ok"
