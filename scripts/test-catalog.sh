#!/usr/bin/env bash
# Unit and e2e checks for the model catalog helper.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
catalog="$root/scripts/catalog.sh"
fail() { echo "FAIL: $*" >&2; exit 1; }

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  else
    shasum -a 256 "$1" | awk '{print $1}'
  fi
}

echo "== catalog list =="
listed="$("$catalog" list)"
echo "$listed" | grep -qx 'gigaam/v3_e2e_ctc' || fail "missing gigaam/v3_e2e_ctc"
echo "$listed" | grep -qx 'whisper/tiny' || fail "missing whisper/tiny"
echo "$listed" | grep -qx 'whisper/base' || fail "missing whisper/base"
echo "$listed" | grep -qx 'whisper/small' || fail "missing whisper/small"
echo "$listed" | grep -qx 'whisper/large-v3-turbo' || fail "missing whisper/large-v3-turbo"

echo "== wizard omissions =="
wizard="$("$catalog" list --wizard)"
echo "$wizard" | grep -q 'whisper/medium' && fail "wizard listed whisper/medium"
echo "$wizard" | grep -q 'whisper/large$' && fail "wizard listed whisper/large"
echo "$wizard" | grep -qx 'gigaam/v3_e2e_ctc' || fail "wizard missing default gigaam"

echo "== Termux default root =="
termux_home="$(mktemp -d)"
got="$(HOME="$termux_home" TERMUX_VERSION=0.118 VD_MODELS_DIR= "$catalog" root)"
[[ "$got" == "$termux_home/.cache/voxdecoder/models" ]] || fail "termux root was $got"
rm -rf "$termux_home"

echo "== explicit VD_MODELS_DIR =="
explicit="$(mktemp -d)"
got="$(VD_MODELS_DIR="$explicit" "$catalog" root)"
[[ "$got" == "$explicit" ]] || fail "explicit root was $got"

echo "== whisper fixture install =="
work="$(mktemp -d)"
host="$work/host/tiny"
mkdir -p "$host"
files=(
  added_tokens.json config.json generation_config.json merges.txt
  model.safetensors normalizer.json preprocessor_config.json
  special_tokens_map.json tokenizer.json tokenizer_config.json vocab.json
)
for f in "${files[@]}"; do
  printf 'whisper-fixture' > "$host/$f"
done
hash="$(sha256_file "$host/model.safetensors")"
port="$(python3 - <<'PY'
import socket
s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()
PY
)"
python3 -m http.server "$port" --directory "$work/host" >/dev/null 2>&1 &
server_pid=$!
cleanup() { kill "$server_pid" >/dev/null 2>&1 || true; rm -rf "$work" "$explicit"; }
trap cleanup EXIT
sleep 0.2

models="$work/models"
VD_MODELS_DIR="$models" \
VD_WHISPER_BASE="http://127.0.0.1:${port}" \
VD_WHISPER_SHA256="$hash" \
  "$catalog" install whisper/tiny
[[ -f "$models/whisper/tiny/model.safetensors" ]] || fail "whisper files missing"
command -v vd-whisper >/dev/null 2>&1 && fail "vd-whisper binary should not exist"
[[ ! -e "$root/target/debug/vd-whisper" ]] || fail "vd-whisper was built"

echo "== whisper checksum mismatch =="
bad_models="$work/bad-models"
if VD_MODELS_DIR="$bad_models" \
  VD_WHISPER_BASE="http://127.0.0.1:${port}" \
  VD_WHISPER_SHA256="0000000000000000000000000000000000000000000000000000000000000000" \
  "$catalog" install whisper/tiny; then
  fail "bad whisper hash should fail"
fi
[[ ! -f "$bad_models/whisper/tiny/model.safetensors" ]] || fail "bad hash still marked installed"

echo "== gigaam catalog install =="
cargo build -p vd-gigaam --quiet
gigaam_bin="$root/target/debug/vd-gigaam"
gigaam_host="$work/gigaam-host"
mkdir -p "$gigaam_host"
tmpdir="$work/gigaam-pack"
mkdir -p "$tmpdir"
printf 'safetensors-bytes' > "$tmpdir/model.safetensors"
printf '{"model_name":"v3_e2e_ctc","decoder":"ctc"}' > "$tmpdir/model.json"
printf 'tokenizer' > "$tmpdir/tokenizer.model"
tar -cf - -C "$tmpdir" model.safetensors model.json tokenizer.model | zstd -q -o "$gigaam_host/gigaam-v3_e2e_ctc-safetensors.tar.zst"
ghash="$(sha256_file "$gigaam_host/gigaam-v3_e2e_ctc-safetensors.tar.zst")"
gport="$(python3 - <<'PY'
import socket
s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1]); s.close()
PY
)"
python3 -m http.server "$gport" --directory "$gigaam_host" >/dev/null 2>&1 &
gpid=$!
sleep 0.2
gmodels="$work/gmodels"
VD_MODELS_DIR="$gmodels" \
VD_GIGAAM_BIN="$gigaam_bin" \
VD_GIGAAM_WEIGHTS_BASE="http://127.0.0.1:${gport}" \
VD_GIGAAM_WEIGHTS_SHA256="$ghash" \
VD_GIGAAM_PYTHON="/no/such/vd-gigaam-python" \
  "$catalog" install gigaam/v3_e2e_ctc
kill "$gpid" >/dev/null 2>&1 || true
[[ -f "$gmodels/gigaam/v3_e2e_ctc/model.safetensors" ]] || fail "gigaam catalog install missing safetensors"
[[ -f "$gmodels/gigaam/v3_e2e_ctc/model.json" ]] || fail "gigaam catalog install missing model.json"
[[ -f "$gmodels/gigaam/v3_e2e_ctc/tokenizer.model" ]] || fail "gigaam catalog install missing tokenizer"

echo "catalog tests ok"
