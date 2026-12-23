# Windows bootstrap: packages, CLI zip, checksum, PATH, wizard.
$ErrorActionPreference = "Stop"

$ReleaseBase = if ($env:VD_RELEASE_BASE) { $env:VD_RELEASE_BASE } else { "https://github.com/neizerth/voxdecoder/releases/latest/download" }
$ArchiveName = if ($env:VD_INSTALL_ARCHIVE) { $env:VD_INSTALL_ARCHIVE } else { "voxdecoder-windows-x64.zip" }

function Get-BinDir {
  if ($env:VD_INSTALL_BIN_DIR) { return $env:VD_INSTALL_BIN_DIR }
  return (Join-Path $env:LOCALAPPDATA "voxdecoder\bin")
}

function Get-ModelsDir {
  if ($env:VD_MODELS_DIR) { return $env:VD_MODELS_DIR }
  return (Join-Path $env:LOCALAPPDATA "voxdecoder\models")
}

function Test-Cmd([string]$Name) {
  return [bool](Get-Command $Name -ErrorAction SilentlyContinue)
}

function Install-HostPackages {
  if ($env:VD_INSTALL_SKIP_PKG -eq "1") { return }
  foreach ($tool in @("ffmpeg")) {
    if (Test-Cmd $tool) { continue }
    if (Test-Cmd "winget") {
      winget install -e --id Gyan.FFmpeg --accept-package-agreements --accept-source-agreements | Out-Null
    } elseif (Test-Cmd "choco") {
      choco install ffmpeg -y | Out-Null
    }
    if (-not (Test-Cmd $tool)) {
      throw "$tool is missing"
    }
  }
}

function Get-CatalogBin([string]$Dest) {
  $local = Join-Path $Dest "vd-catalog.ps1"
  if (Test-Path $local) { return $local }
  $here = Join-Path $PSScriptRoot "catalog.ps1"
  if (Test-Path $here) { return $here }
  throw "vd-catalog is missing"
}

function Invoke-Wizard([string]$Dest) {
  $catalog = Get-CatalogBin $Dest
  $default = if ($env:VD_INSTALL_MODEL) { $env:VD_INSTALL_MODEL } else { "gigaam/v3_e2e_ctc" }
  $env:VD_MODELS_DIR = Get-ModelsDir
  New-Item -ItemType Directory -Force -Path $env:VD_MODELS_DIR | Out-Null
  $choice = $default
  if ($env:VD_INSTALL_NONINTERACTIVE -ne "1") {
    Write-Output "Model catalog:"
    $i = 1
    & $catalog list --wizard | ForEach-Object {
      Write-Output ("{0}) {1}" -f $i, $_)
      $i++
    }
    $entered = Read-Host "Choose model [$default]"
    if ($entered) {
      if ($entered -match '^[0-9]+$') {
        $listed = @(& $catalog list --wizard)
        $choice = $listed[[int]$entered - 1]
      } else {
        $choice = $entered
      }
    }
  }
  & $catalog install $choice
}

function Add-UserPath([string]$Dest) {
  if ($env:VD_INSTALL_SKIP_PATH -eq "1") { return }
  $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
  if (-not $userPath) { $userPath = "" }
  $parts = $userPath.Split(";", [System.StringSplitOptions]::RemoveEmptyEntries)
  if ($parts -notcontains $Dest) {
    $newPath = if ($userPath) { "$userPath;$Dest" } else { $Dest }
    [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
  }
}

Install-HostPackages
$dest = Get-BinDir
$work = Join-Path ([System.IO.Path]::GetTempPath()) ("voxdecoder-install-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $work | Out-Null
try {
  $archive = Join-Path $work $ArchiveName
  $checksums = Join-Path $work "checksums.txt"
  Invoke-WebRequest -Uri "$ReleaseBase/$ArchiveName" -OutFile $archive
  Invoke-WebRequest -Uri "$ReleaseBase/checksums.txt" -OutFile $checksums
  $expected = $null
  Get-Content $checksums | ForEach-Object {
    $bits = $_ -split "\s+"
    if ($bits.Count -ge 2 -and $bits[1] -eq $ArchiveName) { $expected = $bits[0].ToLowerInvariant() }
  }
  if (-not $expected) { throw "checksum mismatch: checksums.txt has no entry for $ArchiveName" }
  $got = (Get-FileHash -Algorithm SHA256 -Path $archive).Hash.ToLowerInvariant()
  if ($got -ne $expected) {
    throw "checksum mismatch for ${ArchiveName}: expected $expected, got $got"
  }
  $unpack = Join-Path $work "unpack"
  Expand-Archive -Path $archive -DestinationPath $unpack -Force
  $stem = [System.IO.Path]::GetFileNameWithoutExtension($ArchiveName)
  $src = $unpack
  $nested = Join-Path $unpack $stem
  if (Test-Path $nested) { $src = $nested }
  New-Item -ItemType Directory -Force -Path $dest | Out-Null
  Get-ChildItem -File $src | ForEach-Object {
    Copy-Item $_.FullName (Join-Path $dest $_.Name) -Force
  }
  if ($PSVersionTable.Platform -eq "Unix") {
    Get-ChildItem -File $dest | ForEach-Object { chmod +x $_.FullName }
  }
  $env:Path = "$dest;" + $env:Path
  $gigaamExe = Join-Path $dest "vd-gigaam.exe"
  if (Test-Path $gigaamExe) { $env:VD_GIGAAM_BIN = $gigaamExe }
  Add-UserPath $dest
  if (-not (Test-Cmd "vd-gigaam") -and -not (Test-Path (Join-Path $dest "vd-gigaam.exe"))) {
    throw "vd-gigaam is not runnable from $dest"
  }
  if (-not (Test-Path (Join-Path $dest "vd-srv.exe")) -and -not (Test-Cmd "vd-srv")) {
    throw "vd-srv is not runnable from $dest"
  }
  if (-not (Test-Path (Join-Path $dest "vd-audio.exe")) -and -not (Test-Cmd "vd-audio")) {
    throw "vd-audio is not runnable from $dest"
  }
  Invoke-Wizard $dest
  Write-Output "Install complete. Binaries are in $dest"
} finally {
  if (Test-Path $work) { Remove-Item -Recurse -Force $work }
}
