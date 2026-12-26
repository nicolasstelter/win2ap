param(
    [string]$Host = "",
    [int]$Port = 7000,
    [string]$Pin = ""
)

$root = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if (Test-Path (Join-Path $PSScriptRoot "..\win2ap.exe")) {
    $root = Split-Path $PSScriptRoot -Parent
}

$exe = Join-Path $root "publish\win2ap.exe"
if (-not (Test-Path $exe)) { $exe = Join-Path $root "win2ap.exe" }

if (-not $Host) {
    & $exe discover
    Write-Host ""
    $Host = Read-Host "Apple TV IP (from discover list)"
}

$args = @("stream", $Host, "--port", $Port)
if ($Pin) { $args += @("--pin", $Pin) }
else {
    Write-Host "If Apple TV shows a 4-digit code, stop and rerun with: stream-to-tv.bat -Pin 1234"
}

& $exe @args
