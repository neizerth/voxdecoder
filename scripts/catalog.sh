#!/usr/bin/env bash
# Model catalog helper: list and install GigaAM / Whisper files under VD_MODELS_DIR.
set -euo pipefail

CATALOG_ENTRIES=(
  "gigaam/v3_e2e_ctc"
  "whisper/tiny"
  "whisper/base"
  "whisper/small"
  "whisper/large-v3-turbo"
)

WIZARD_ENTRIES=(
  "gigaam/v3_e2e_ctc"
  "whisper/tiny"
  "whisper/base"
  "whisper/small"
  "whisper/large-v3-turbo"
)

WHISPER_FILES=(
  added_tokens.json
  config.json
  generation_config.json
  merges.txt
  model.safetensors
  normalizer.json
  preprocessor_config.json
  special_tokens_map.json
  tokenizer.json
  tokenizer_config.json
  vocab.json
)

is_termux() {
  [[ -n "${TERMUX_VERSION:-}" ]] || [[ "${PREFIX:-}" == *com.termux* ]]
}

catalog_root() {
  if [[ -n "${VD_MODELS_DIR:-}" ]]; then
    printf '%s\n' "$VD_MODELS_DIR"
    return
  fi
  if is_termux; then
    printf '%s\n' "${HOME}/.cache/voxdecoder/models"
    return
  fi
  printf '%s\n' "${HOME}/.cache/voxdecoder/models"
}

sha256_file() {
  local path="$1"
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$path" | awk '{print $1}'
  else
    shasum -a 256 "$path" | awk '{print $1}'
  fi
}

whisper_sha256() {
  local name="$1"
  local file="$2"
  case "${name}:${file}" in
    tiny:model.safetensors) echo 7ebd0e69e78190ffe1438491fa05cc1f5c1aa3a4c4db3bc1723adbb551ea2395 ;;
    tiny:added_tokens.json) echo 9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1 ;;
    tiny:config.json) echo ffdccec4f3211f4c63310f2b7098f309fe70f3952cedc5e4d11e43f5b2379b98 ;;
    tiny:generation_config.json) echo a5d5325911f16e74001a72fa13d6e208eee51548f994646de1f4b4cc8b35b512 ;;
    tiny:merges.txt) echo 2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6 ;;
    tiny:normalizer.json) echo bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd ;;
    tiny:preprocessor_config.json) echo 9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666 ;;
    tiny:special_tokens_map.json) echo e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691 ;;
    tiny:tokenizer.json) echo 27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566 ;;
    tiny:tokenizer_config.json) echo 2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce ;;
    tiny:vocab.json) echo 8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9 ;;
    base:model.safetensors) echo 07cadb9f25677c8d50df603e66a98fbd842cce45047139baeb16e6219a1e807b ;;
    base:added_tokens.json) echo 9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1 ;;
    base:config.json) echo a153c53883a6799b6f056b4a8d1a515c9926d03994682ba88a7616618d7da0c1 ;;
    base:generation_config.json) echo 444b3f636d2fff89dd9ecf549e2a085b61f7ff0fa0246d4628bac6a3b8cc9ba4 ;;
    base:merges.txt) echo 2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6 ;;
    base:normalizer.json) echo bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd ;;
    base:preprocessor_config.json) echo 9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666 ;;
    base:special_tokens_map.json) echo e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691 ;;
    base:tokenizer.json) echo 27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566 ;;
    base:tokenizer_config.json) echo 2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce ;;
    base:vocab.json) echo 8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9 ;;
    small:model.safetensors) echo 1d7734884874f1a1513ed9aa760a4f8e97aaa02fd6d93a3a85d27b2ae9ca596b ;;
    small:added_tokens.json) echo 9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1 ;;
    small:config.json) echo e6a2b489da1b5aed65a8eb8d1e7466fa867ad5643a8bc138ba708bd56b2875c4 ;;
    small:generation_config.json) echo 71565b8ef50d0bf7a1193ed4bbed195b94e70c18894d81bba2f1233dcec3ab53 ;;
    small:merges.txt) echo 2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6 ;;
    small:normalizer.json) echo bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd ;;
    small:preprocessor_config.json) echo 9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666 ;;
    small:special_tokens_map.json) echo e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691 ;;
    small:tokenizer.json) echo 27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566 ;;
    small:tokenizer_config.json) echo 2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce ;;
    small:vocab.json) echo 8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9 ;;
    large-v3-turbo:model.safetensors) echo 542566a422ae4f3fd23f1ba11add198fca01bbf82e66e6a2857b3f608b1eb9d1 ;;
    large-v3-turbo:added_tokens.json) echo 3c51f66c4c21f9e126970078f11ae77a78c74aee8df606ee9daba86e467108e0 ;;
    large-v3-turbo:config.json) echo c5b526b3e3cd64cd8940dabb45e8ba726629e22d8ed389c29b552f9140daf04a ;;
    large-v3-turbo:generation_config.json) echo cce11bfe3aaa6ae9e072ea2637caaec8795e68d9b67e655a5af16ee509681a4c ;;
    large-v3-turbo:merges.txt) echo 2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6 ;;
    large-v3-turbo:normalizer.json) echo bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd ;;
    large-v3-turbo:preprocessor_config.json) echo 7ccc62c6f2765af1f3b46c00c9b5894426835a05021c8b9c01eecb6dfb542711 ;;
    large-v3-turbo:special_tokens_map.json) echo baea4ea09372eb4fca86b4e4346139fd73cb807d5087e9de0948e971739c3e74 ;;
    large-v3-turbo:tokenizer.json) echo 297b13372ac43916285644fb9687add3cc62ee2a1adb60da3dc25cc94c1871fd ;;
    large-v3-turbo:tokenizer_config.json) echo 844b642c73a91359722f47b35705f7174686df33d252695d8572cf9ac03a6389 ;;
    large-v3-turbo:vocab.json) echo e2aa043ef015641d363d8288e7c241c85e36a5c761fb303598e0710233344387 ;;
    *) return 1 ;;
  esac
}

whisper_base() {
  local name="$1"
  if [[ -n "${VD_WHISPER_BASE:-}" ]]; then
    printf '%s\n' "${VD_WHISPER_BASE%/}"
    return
  fi
  printf '%s\n' "https://huggingface.co/openai/whisper-${name}/resolve/main"
}

cmd_list() {
  local mode="${1:-all}"
  local entries=("${CATALOG_ENTRIES[@]}")
  if [[ "$mode" == "wizard" ]]; then
    entries=("${WIZARD_ENTRIES[@]}")
  fi
  local entry
  for entry in "${entries[@]}"; do
    printf '%s\n' "$entry"
  done
}

install_gigaam() {
  local name="$1"
  local root
  root="$(catalog_root)"
  mkdir -p "$root/gigaam"
  local bin="${VD_GIGAAM_BIN:-vd-gigaam}"
  VD_MODELS_DIR="$root" "$bin" install "$name" --download-root "$root/gigaam"
}

install_whisper() {
  local name="$1"
  local root dest tmp file url expected got
  root="$(catalog_root)"
  dest="$root/whisper/$name"
  tmp="$root/whisper/${name}.tmp"
  rm -rf "$tmp"
  mkdir -p "$tmp"
  for file in "${WHISPER_FILES[@]}"; do
    url="$(whisper_base "$name")/${file}"
    if [[ -n "${VD_WHISPER_BASE:-}" ]]; then
      url="${VD_WHISPER_BASE%/}/${name}/${file}"
    fi
    expected="$(whisper_sha256 "$name" "$file")"
    if [[ -n "${VD_WHISPER_SHA256:-}" ]]; then
      expected="$VD_WHISPER_SHA256"
    fi
    curl -fsSL "$url" -o "$tmp/$file"
    got="$(sha256_file "$tmp/$file")"
    if [[ "$got" != "$expected" ]]; then
      rm -rf "$tmp"
      echo "checksum mismatch for whisper/${name}/${file}: expected ${expected}, got ${got}" >&2
      return 1
    fi
  done
  rm -rf "$dest"
  mv "$tmp" "$dest"
  echo "installed whisper/${name} files only; vd-whisper is reserved"
}

cmd_install() {
  local spec="${1:-}"
  if [[ -z "$spec" ]]; then
    echo "usage: catalog.sh install <engine>/<name>" >&2
    return 2
  fi
  local engine="${spec%%/*}"
  local name="${spec#*/}"
  case "$engine" in
    gigaam) install_gigaam "$name" ;;
    whisper) install_whisper "$name" ;;
    *)
      echo "unknown catalog entry: $spec" >&2
      return 2
      ;;
  esac
}

usage() {
  cat <<'EOF'
usage: catalog.sh list [--wizard]
       catalog.sh root
       catalog.sh install <engine>/<name>
EOF
}

main() {
  local cmd="${1:-}"
  shift || true
  case "$cmd" in
    list)
      if [[ "${1:-}" == "--wizard" ]]; then
        cmd_list wizard
      else
        cmd_list all
      fi
      ;;
    root) catalog_root ;;
    install) cmd_install "${1:-}" ;;
    *) usage; return 2 ;;
  esac
}

main "$@"
