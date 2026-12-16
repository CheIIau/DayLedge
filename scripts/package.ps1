param(
    [string]$MakensisPath = "",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$cargoToml = Get-Content "Cargo.toml" -Raw
if ($cargoToml -notmatch '(?m)^version\s*=\s*"([^"]+)"') {
    throw "Could not read package version from Cargo.toml"
}
$version = $Matches[1]

if (-not $SkipBuild) {
    & cargo build --release --locked
    if ($LASTEXITCODE -ne 0) {
        throw "cargo build --release failed with exit code $LASTEXITCODE"
    }
}

$sourceExe = Join-Path $root "target\release\DayLedge.exe"
if (-not (Test-Path $sourceExe)) {
    throw "Release executable not found: $sourceExe"
}

$makensis = $MakensisPath
if (-not $makensis) {
    $cmd = Get-Command makensis -ErrorAction SilentlyContinue
    if ($cmd) {
        $makensis = $cmd.Source
    }
}
if (-not $makensis) {
    foreach ($candidate in @(
        "${env:ProgramFiles(x86)}\NSIS\makensis.exe",
        "$env:ProgramFiles\NSIS\makensis.exe"
    )) {
        if ($candidate -and (Test-Path $candidate)) {
            $makensis = $candidate
            break
        }
    }
}
if (-not $makensis) {
    throw "makensis.exe not found. Install NSIS or pass -MakensisPath."
}

$outDir = Join-Path $root "target"
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
$outFile = Join-Path $outDir "DayLedge_${version}_x64-setup.exe"

$iconFile = Join-Path $root "icons\icon.ico"
& $makensis "/DVERSION=$version" "/DSOURCE_EXE=$sourceExe" "/DOUT_FILE=$outFile" "/DICON_FILE=$iconFile" "installer\DayLedge.nsi"
if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE"
}

Write-Host "Installer: $outFile"
