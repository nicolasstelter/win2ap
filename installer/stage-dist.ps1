# Stage release files for Inno Setup (see specs/005-windows-user-installer/contracts/install-layout.md).
$ErrorActionPreference = 'Stop'
$root = Resolve-Path (Join-Path $PSScriptRoot '..')
Set-Location $root

Write-Host "Building win2ap release..."
cargo build --release -p win2ap
if (-not $?) { exit 1 }
cargo fetch -p cidermill-airplay | Out-Null

$staging = Join-Path $root 'dist/staging'
$scriptsDir = Join-Path $staging 'scripts'
$thirdPartyDir = Join-Path $staging 'thirdparty'
if (Test-Path $staging) { Remove-Item -Recurse -Force $staging }
New-Item -ItemType Directory -Force -Path $scriptsDir | Out-Null
New-Item -ItemType Directory -Force -Path $thirdPartyDir | Out-Null

$exe = Join-Path $root 'target/release/win2ap.exe'
if (-not (Test-Path $exe)) {
    throw "Missing $exe after build"
}

Copy-Item $exe $staging
Copy-Item (Join-Path $root 'scripts/setup-firewall.ps1') $scriptsDir
Copy-Item (Join-Path $root 'LICENSE') $staging
Copy-Item (Join-Path $root 'NOTICE') $staging

$gplSrc = Get-ChildItem -Path (Join-Path $env:USERPROFILE '.cargo/registry/src') -Recurse -Filter 'LICENSE' -ErrorAction SilentlyContinue |
    Where-Object { $_.Directory.Name -like 'cidermill-airplay-*' } |
    Sort-Object { $_.Directory.Name } -Descending |
    Select-Object -First 1
if ($gplSrc) {
    Copy-Item $gplSrc.FullName (Join-Path $staging 'GPL-3.0.txt')
} else {
    throw 'cidermill-airplay LICENSE not found after cargo fetch; cannot stage GPL-3.0.txt'
}

$cargoToml = Join-Path $root 'Cargo.toml'
$version = (Select-String -Path $cargoToml -Pattern '^\s*version\s*=\s*"([^"]+)"' | Select-Object -First 1).Matches.Groups[1].Value
if (-not $version) { throw "Could not read workspace version from Cargo.toml" }

$repoUrl = 'https://github.com/nicolasstelter/win2ap'
$tag = "v$version"
$sourceOffer = @"
win2ap — corresponding source (GPL)
=====================================

Installed release version: $version

This installer includes binaries that incorporate cidermill-airplay
(GPL-3.0-or-later). You may obtain the complete corresponding source for this
release, including the exact Cargo.lock used to build it, from:

  $repoUrl/archive/refs/tags/$tag.zip

Or browse the tag in a browser:

  $repoUrl/releases/tag/$tag

Rebuild on Windows with Rust 1.89+:

  cargo build --release -p win2ap

Dependency sources (including cidermill-airplay) are fetched by Cargo from
crates.io when you build. Third-party attributions are listed in NOTICE in the
install folder.

Trademarks: AirPlay, Apple TV, HomePod, and other Apple product names are
trademarks of Apple Inc. win2ap is not affiliated with Apple Inc.

License texts: MIT (win2ap application sources), GPL-3.0.txt (cidermill-airplay),
and NOTICE in the install folder.
"@
$sourceOfferPath = Join-Path $staging 'SOURCE_OFFER.txt'
Set-Content -Path $sourceOfferPath -Value $sourceOffer -Encoding utf8

# Optional VB-Audio Virtual Cable setup (embedded in Inno when user selects the task).
$vbcableSetupDest = Join-Path $thirdPartyDir 'VBCABLE_Setup_x64.exe'
if ($env:WIN2AP_SKIP_VBCABLE_STAGE -eq '1') {
    if (-not (Test-Path $vbcableSetupDest)) {
        throw 'WIN2AP_SKIP_VBCABLE_STAGE=1 but missing dist/staging/thirdparty/VBCABLE_Setup_x64.exe'
    }
    Write-Host 'Skipping VB-Cable download (WIN2AP_SKIP_VBCABLE_STAGE=1).'
} else {
    $vbcableZipUrl = 'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack46.zip'
    $vbcableZipSha256 = 'BC44E8974191A5A2427D6C979E2DAB08DBB09925F3F435DFA2F0BA3E45B6EB90'
    $vbcableZip = Join-Path $env:TEMP 'win2ap-VBCABLE_Driver_Pack46.zip'
    Write-Host 'Downloading VB-Audio Virtual Cable installer pack...'
    Invoke-WebRequest -Uri $vbcableZipUrl -OutFile $vbcableZip -UseBasicParsing
    $zipHash = (Get-FileHash -Path $vbcableZip -Algorithm SHA256).Hash
    if ($zipHash -ne $vbcableZipSha256) {
        throw "VB-Cable zip SHA256 mismatch (expected $vbcableZipSha256, got $zipHash). Update installer/stage-dist.ps1 if vb-audio shipped a new pack."
    }
    $vbcableExtract = Join-Path $staging '_vbcable_zip'
    Expand-Archive -Path $vbcableZip -DestinationPath $vbcableExtract -Force
    $vbcableSetupSrc = Join-Path $vbcableExtract 'VBCABLE_Setup_x64.exe'
    if (-not (Test-Path $vbcableSetupSrc)) {
        throw "VB-Cable zip did not contain VBCABLE_Setup_x64.exe"
    }
    Copy-Item $vbcableSetupSrc $vbcableSetupDest
    Remove-Item -Recurse -Force $vbcableExtract
    Remove-Item -Force $vbcableZip -ErrorAction SilentlyContinue
    Write-Host 'Staged VB-Cable setup for optional installer task.'
}

Write-Host "Staged to $staging (version $version)"