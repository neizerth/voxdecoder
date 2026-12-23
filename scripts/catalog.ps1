# Model catalog helper for Windows: list and install GigaAM / Whisper files.
param(
  [Parameter(Position=0)][string]$Command = "",
  [Parameter(Position=1)][string]$Arg1 = "",
  [Parameter(Position=2)][string]$Arg2 = ""
)
$ErrorActionPreference = "Stop"

$CatalogEntries = @(
  "gigaam/v3_e2e_ctc",
  "whisper/tiny",
  "whisper/base",
  "whisper/small",
  "whisper/large-v3-turbo"
)
$WizardEntries = $CatalogEntries
$WhisperFiles = @(
  "added_tokens.json",
  "config.json",
  "generation_config.json",
  "merges.txt",
  "model.safetensors",
  "normalizer.json",
  "preprocessor_config.json",
  "special_tokens_map.json",
  "tokenizer.json",
  "tokenizer_config.json",
  "vocab.json"
)
$WhisperSha256 = @{
    "tiny:model.safetensors" = "7ebd0e69e78190ffe1438491fa05cc1f5c1aa3a4c4db3bc1723adbb551ea2395"
    "tiny:added_tokens.json" = "9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1"
    "tiny:config.json" = "ffdccec4f3211f4c63310f2b7098f309fe70f3952cedc5e4d11e43f5b2379b98"
    "tiny:generation_config.json" = "a5d5325911f16e74001a72fa13d6e208eee51548f994646de1f4b4cc8b35b512"
    "tiny:merges.txt" = "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"
    "tiny:normalizer.json" = "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"
    "tiny:preprocessor_config.json" = "9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666"
    "tiny:special_tokens_map.json" = "e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691"
    "tiny:tokenizer.json" = "27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566"
    "tiny:tokenizer_config.json" = "2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce"
    "tiny:vocab.json" = "8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9"
    "base:model.safetensors" = "07cadb9f25677c8d50df603e66a98fbd842cce45047139baeb16e6219a1e807b"
    "base:added_tokens.json" = "9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1"
    "base:config.json" = "a153c53883a6799b6f056b4a8d1a515c9926d03994682ba88a7616618d7da0c1"
    "base:generation_config.json" = "444b3f636d2fff89dd9ecf549e2a085b61f7ff0fa0246d4628bac6a3b8cc9ba4"
    "base:merges.txt" = "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"
    "base:normalizer.json" = "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"
    "base:preprocessor_config.json" = "9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666"
    "base:special_tokens_map.json" = "e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691"
    "base:tokenizer.json" = "27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566"
    "base:tokenizer_config.json" = "2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce"
    "base:vocab.json" = "8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9"
    "small:model.safetensors" = "1d7734884874f1a1513ed9aa760a4f8e97aaa02fd6d93a3a85d27b2ae9ca596b"
    "small:added_tokens.json" = "9715fd2243b6f06a5858b5e32950d2853f73dd5bc201aafcf76f5082a2d8acd1"
    "small:config.json" = "e6a2b489da1b5aed65a8eb8d1e7466fa867ad5643a8bc138ba708bd56b2875c4"
    "small:generation_config.json" = "71565b8ef50d0bf7a1193ed4bbed195b94e70c18894d81bba2f1233dcec3ab53"
    "small:merges.txt" = "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"
    "small:normalizer.json" = "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"
    "small:preprocessor_config.json" = "9b5cd03a36fbb8a627c64d98a5b5b126ead95a77720723944487311f0110b666"
    "small:special_tokens_map.json" = "e67ae3a0aaa99abcd9f187138e12db1f65c16a14761c50ef10eef2c174a7a691"
    "small:tokenizer.json" = "27fc476bfe7f17299480be2273fc0608e4d5a99aba2ab5dec5374b4482d1a566"
    "small:tokenizer_config.json" = "2a4c4281cf9f51ac6ccc406fdc711a087afe6530f671fa7b80953edc498275ce"
    "small:vocab.json" = "8f680bba319e01a653d2e8a5dbc17a9157179e0576e6ce74ce0c06356c6e24f9"
    "large-v3-turbo:model.safetensors" = "542566a422ae4f3fd23f1ba11add198fca01bbf82e66e6a2857b3f608b1eb9d1"
    "large-v3-turbo:added_tokens.json" = "3c51f66c4c21f9e126970078f11ae77a78c74aee8df606ee9daba86e467108e0"
    "large-v3-turbo:config.json" = "c5b526b3e3cd64cd8940dabb45e8ba726629e22d8ed389c29b552f9140daf04a"
    "large-v3-turbo:generation_config.json" = "cce11bfe3aaa6ae9e072ea2637caaec8795e68d9b67e655a5af16ee509681a4c"
    "large-v3-turbo:merges.txt" = "2df2990a395e35e8dfbc7511e08c12d56018d8d04691e0133e5d63b21e154dc6"
    "large-v3-turbo:normalizer.json" = "bf1c507dc8724ca9cf9903640dacfb69dae2f00edee4f21ceba106a7392f26dd"
    "large-v3-turbo:preprocessor_config.json" = "7ccc62c6f2765af1f3b46c00c9b5894426835a05021c8b9c01eecb6dfb542711"
    "large-v3-turbo:special_tokens_map.json" = "baea4ea09372eb4fca86b4e4346139fd73cb807d5087e9de0948e971739c3e74"
    "large-v3-turbo:tokenizer.json" = "297b13372ac43916285644fb9687add3cc62ee2a1adb60da3dc25cc94c1871fd"
    "large-v3-turbo:tokenizer_config.json" = "844b642c73a91359722f47b35705f7174686df33d252695d8572cf9ac03a6389"
    "large-v3-turbo:vocab.json" = "e2aa043ef015641d363d8288e7c241c85e36a5c761fb303598e0710233344387"
}

function Get-CatalogRoot {
  if ($env:VD_MODELS_DIR) { return $env:VD_MODELS_DIR }
  if ($env:LOCALAPPDATA) { return (Join-Path $env:LOCALAPPDATA "voxdecoder\models") }
  return (Join-Path $HOME ".cache\voxdecoder\models")
}

function Get-Sha256([string]$Path) {
  return (Get-FileHash -Algorithm SHA256 -Path $Path).Hash.ToLowerInvariant()
}

function Get-WhisperBase([string]$Name) {
  if ($env:VD_WHISPER_BASE) { return $env:VD_WHISPER_BASE.TrimEnd("/") }
  return "https://huggingface.co/openai/whisper-$Name/resolve/main"
}

function Install-Gigaam([string]$Name) {
  $root = Get-CatalogRoot
  $dest = Join-Path $root "gigaam"
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  $bin = if ($env:VD_GIGAAM_BIN) { $env:VD_GIGAAM_BIN } else { "vd-gigaam" }
  $env:VD_MODELS_DIR = $root
  & $bin install $Name --download-root $dest
  if ($LASTEXITCODE -ne 0) { throw "vd-gigaam install failed" }
}

function Install-Whisper([string]$Name) {
  $root = Get-CatalogRoot
  $dest = Join-Path $root "whisper\$Name"
  $tmp = Join-Path $root "whisper\$Name.tmp"
  if (Test-Path $tmp) { Remove-Item -Recurse -Force $tmp }
  New-Item -ItemType Directory -Force -Path $tmp | Out-Null
  foreach ($file in $WhisperFiles) {
    $url = "$(Get-WhisperBase $Name)/$file"
    if ($env:VD_WHISPER_BASE) {
      $url = "$($env:VD_WHISPER_BASE.TrimEnd('/'))/$Name/$file"
    }
    $expected = $WhisperSha256["$Name`:$file"]
    if ($env:VD_WHISPER_SHA256) { $expected = $env:VD_WHISPER_SHA256 }
    $out = Join-Path $tmp $file
    Invoke-WebRequest -Uri $url -OutFile $out
    $got = Get-Sha256 $out
    if ($got -ne $expected) {
      Remove-Item -Recurse -Force $tmp
      throw "checksum mismatch for whisper/$Name/${file}: expected $expected, got $got"
    }
  }
  if (Test-Path $dest) { Remove-Item -Recurse -Force $dest }
  Move-Item $tmp $dest
  Write-Output "installed whisper/$Name files only; vd-whisper is reserved"
}

switch ($Command) {
  "list" {
    $entries = if ($Arg1 -eq "--wizard") { $WizardEntries } else { $CatalogEntries }
    $entries | ForEach-Object { $_ }
  }
  "root" { Get-CatalogRoot }
  "install" {
    if (-not $Arg1) { throw "usage: catalog.ps1 install <engine>/<name>" }
    $engine, $name = $Arg1.Split("/", 2)
    switch ($engine) {
      "gigaam" { Install-Gigaam $name }
      "whisper" { Install-Whisper $name }
      default { throw "unknown catalog entry: $Arg1" }
    }
  }
  default {
    Write-Output "usage: catalog.ps1 list [--wizard]"
    Write-Output "       catalog.ps1 root"
    Write-Output "       catalog.ps1 install <engine>/<name>"
    exit 2
  }
}
