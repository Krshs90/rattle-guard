$ErrorActionPreference = "Stop"

$Repo = "ProofGap/rattle-guard"
$Target = "x86_64-pc-windows-msvc"
$InstallDir = if ($env:INSTALL_DIR) { $env:INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "rattle-guard\bin" }

if ($env:RATTLE_GUARD_VERSION) {
  $Tag = $env:RATTLE_GUARD_VERSION
} else {
  $Release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ "User-Agent" = "rattle-guard-installer" }
  $Tag = $Release.tag_name
}

if (-not $Tag) {
  throw "Failed to resolve latest release tag for $Repo."
}

$Archive = "rattle-guard-$Tag-$Target.zip"
$Url = "https://github.com/$Repo/releases/download/$Tag/$Archive"

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("rattle-guard-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Path $TmpDir -Force | Out-Null

try {
  $ZipPath = Join-Path $TmpDir $Archive
  Write-Host "Downloading $Url..."
  Invoke-WebRequest -Uri $Url -OutFile $ZipPath -UseBasicParsing

  # Releases before v0.4.0 have no checksum file.
  $SumPath = "$ZipPath.sha256"
  try {
    Invoke-WebRequest -Uri "$Url.sha256" -OutFile $SumPath -UseBasicParsing
  } catch {
    if ($Tag -notmatch '^v0\.[123]\.') {
      throw "Couldn't get the checksum file for $Tag. Nothing was installed."
    }
    Write-Warning "$Tag is too old to have a checksum file, so the download wasn't checked."
  }
  if (Test-Path $SumPath) {
    $Expected = ((Get-Content $SumPath -Raw).Trim() -split "\s+")[0]
    $Actual = (Get-FileHash $ZipPath -Algorithm SHA256).Hash
    if ($Expected -ne $Actual) {
      throw "Checksum mismatch for $Archive. Nothing was installed."
    }
    Write-Host "Checksum OK."
  }

  Expand-Archive -Path $ZipPath -DestinationPath $TmpDir -Force

  New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null
  $DestBin = Join-Path $InstallDir "rattle-guard.exe"
  Copy-Item -Path (Join-Path $TmpDir "rattle-guard.exe") -Destination $DestBin -Force

  $UserPath = [Environment]::GetEnvironmentVariable("Path", "User")
  $PathParts = if ($UserPath) { $UserPath -split ";" } else { @() }
  if ($PathParts -notcontains $InstallDir) {
    $NewPath = if ($UserPath) { "$UserPath;$InstallDir" } else { $InstallDir }
    [Environment]::SetEnvironmentVariable("Path", $NewPath, "User")
    Write-Host "Added $InstallDir to your user PATH (restart your terminal to use 'rattle-guard')."
  }

  $Ver = & $DestBin --version
  Write-Host "Installed: $Ver -> $DestBin"
} finally {
  Remove-Item -Path $TmpDir -Recurse -Force -ErrorAction SilentlyContinue
}
