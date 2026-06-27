<#
.SYNOPSIS
    Allow an AirPlay receiver to send timing/control UDP back to WinAirPlay.

.PARAMETER ReceiverAddress
    IPv4 of the AirPlay receiver (Apple TV, HomePod, Pi, …).
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$ReceiverAddress,
    [string]$RuleName = "WinAirPlay-AirPlay-inbound-UDP"
)

$admin = ([Security.Principal.WindowsPrincipal] `
    [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    Start-Process powershell -Verb RunAs -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"",
        '-ReceiverAddress', $ReceiverAddress, '-RuleName', $RuleName)
    return
}

Remove-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
New-NetFirewallRule `
    -DisplayName $RuleName `
    -Description "Lets the AirPlay receiver reach WinAirPlay RAOP timing/control UDP ports (required for playback)." `
    -Direction Inbound -Action Allow -Protocol UDP `
    -RemoteAddress $ReceiverAddress -Profile Any | Out-Null

Write-Host "Firewall rule '$RuleName' installed for receiver $ReceiverAddress." -ForegroundColor Green
