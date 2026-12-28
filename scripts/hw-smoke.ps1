# Automated hardware smoke (discovery, TCP, optional spike/stream).
# Set $env:WIN2AP_PIN when the TV shows a 4-digit code to complete pairing.
param(
    [string]$Host = "192.168.178.117",
    [int]$Port = 7000
)

$ErrorActionPreference = "Stop"
Set-Location (Split-Path $PSScriptRoot -Parent)

Write-Host "== discover =="
cargo run -p win2ap -- discover
Write-Host "== test tcp =="
cargo run -p win2ap -- test $Host --port $Port

$spikeArgs = @($Host, "--port", $Port)
if ($env:WIN2AP_PIN) { $spikeArgs += @("--pin", $env:WIN2AP_PIN) }

Write-Host "== ap2_spike =="
& cargo run -p ap2_spike -- @spikeArgs
if ($LASTEXITCODE -ne 0) {
    Write-Warning "Spike failed (re-pair with: `$env:WIN2AP_PIN='1234'; ./scripts/hw-smoke.ps1)"
    exit $LASTEXITCODE
}

$log = Join-Path $env:LOCALAPPDATA "win2ap\stream.log"
$before = if (Test-Path $log) { (Get-Item $log).Length } else { 0 }

Write-Host "== stream 45s (direct loopback) =="
$proc = Start-Process -FilePath "cargo" -ArgumentList @(
    "run", "-p", "win2ap", "--", "stream", $Host, "--port", $Port, "--name", "hw-smoke"
) -PassThru -NoNewWindow -RedirectStandardOutput "$PSScriptRoot\..\target\hw-smoke-out.txt" -RedirectStandardError "$PSScriptRoot\..\target\hw-smoke-err.txt"

$readyAt = $null
$sw = [System.Diagnostics.Stopwatch]::StartNew()
while (-not $proc.HasExited -and $sw.Elapsed.TotalSeconds -lt 60) {
    Start-Sleep -Milliseconds 500
    if (Test-Path $log) {
        $tail = Get-Content $log -Tail 50 -ErrorAction SilentlyContinue
        if ($tail -match "READY|Connected") { $readyAt = $sw.Elapsed.TotalSeconds; break }
    }
}
Start-Sleep -Seconds 45
if (-not $proc.HasExited) { Stop-Process -Id $proc.Id -Force -ErrorAction SilentlyContinue }

Write-Host "time_to_ready_s=$readyAt"
if (Test-Path $log) {
    Get-Content $log -Tail 30 | Where-Object { $_ -match "\[health\]|READY|session" }
}

exit 0