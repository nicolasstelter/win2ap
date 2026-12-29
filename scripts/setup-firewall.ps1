<#
.SYNOPSIS
    Allow an AirPlay receiver to send timing/control UDP back to win2ap.

.PARAMETER ReceiverAddress
    IPv4 of the AirPlay receiver (Apple TV, HomePod, Pi, …).
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$ReceiverAddress,
    [string]$RuleName
)

if (-not $RuleName) {
    $RuleName = "win2ap-AirPlay-$ReceiverAddress"
}

$admin = ([Security.Principal.WindowsPrincipal] `
    [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    Start-Process powershell -Verb RunAs -ArgumentList @(
        '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "`"$PSCommandPath`"",
        '-ReceiverAddress', $ReceiverAddress, '-RuleName', $RuleName)
    return
}

# Legacy single-rule layout (one TV overwrote another).
Remove-NetFirewallRule -DisplayName 'win2ap-AirPlay-inbound-UDP' -ErrorAction SilentlyContinue
Remove-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
New-NetFirewallRule `
    -DisplayName $RuleName `
    -Description "Lets the AirPlay receiver reach win2ap RAOP timing/control UDP ports (required for playback)." `
    -Direction Inbound -Action Allow -Protocol UDP `
    -RemoteAddress $ReceiverAddress -Profile Any | Out-Null

Write-Host "Firewall rule '$RuleName' installed for receiver $ReceiverAddress." -ForegroundColor Green