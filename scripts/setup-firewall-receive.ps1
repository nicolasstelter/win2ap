<#
.SYNOPSIS
    Allow inbound connections to win2ap while acting as an AirPlay receiver (iPhone → PC).

.DESCRIPTION
    Creates an application rule on Private profile so TCP (control) and UDP (audio/timing)
    from devices on the LAN can reach win2ap. Requires elevation once.
#>
param(
    [string]$ExePath,
    [string]$RuleName = 'win2ap-AirPlay-Receive'
)

if (-not $ExePath) {
    $ExePath = (Get-Process win2ap -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Path)
}
if (-not $ExePath) {
    $ExePath = Join-Path $env:LOCALAPPDATA 'Programs\win2ap\win2ap.exe'
}
if (-not (Test-Path -LiteralPath $ExePath)) {
  Write-Error "win2ap.exe not found at '$ExePath'. Pass -ExePath or start win2ap first."
  exit 1
}
$ExePath = (Resolve-Path -LiteralPath $ExePath).Path

$admin = ([Security.Principal.WindowsPrincipal] `
    [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    $argList = @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"",
        '-ExePath', "`"$ExePath`"", '-RuleName', $RuleName
    )
    Start-Process powershell -Verb RunAs -ArgumentList $argList
    return
}

Remove-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
New-NetFirewallRule `
    -DisplayName $RuleName `
    -Description "Lets iPhone and other AirPlay senders reach win2ap on your home network (receive mode)." `
    -Direction Inbound -Action Allow `
    -Program $ExePath `
    -Profile Private | Out-Null

Write-Host "Firewall rule '$RuleName' installed for $ExePath (Private networks)." -ForegroundColor Green