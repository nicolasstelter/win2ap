<#
.SYNOPSIS
    Allows the Raspberry Pi shairport-sync receiver to reach TuneBladePi's
    inbound RAOP UDP ports (timing + control).

.DESCRIPTION
    RAOP / AirPlay 1 requires the *receiver* (the Pi) to send NTP timing
    requests back to the sender's timing UDP port. Windows Defender Firewall
    blocks unsolicited inbound UDP by default, so those requests are dropped,
    the sender's clock never anchors, and audio is buffered but never played
    (handshake succeeds, but you hear nothing).

    This rule permits inbound UDP *only* from the Pi's fixed IP, so it is tight.
    Run once, elevated (it self-elevates via UAC).

.PARAMETER PiAddress
    The fixed IPv4 of the Raspberry Pi running shairport-sync.
#>
param(
    [string]$PiAddress = "192.168.129.12",
    [string]$RuleName  = "TuneBladePi-AirPlay-inbound-UDP"
)

# Self-elevate if not already admin.
$admin = ([Security.Principal.WindowsPrincipal] `
    [Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole(
    [Security.Principal.WindowsBuiltInRole]::Administrator)
if (-not $admin) {
    Start-Process powershell -Verb RunAs -ArgumentList @(
        '-NoProfile','-ExecutionPolicy','Bypass','-File',"`"$PSCommandPath`"",
        '-PiAddress',$PiAddress,'-RuleName',$RuleName)
    return
}

Remove-NetFirewallRule -DisplayName $RuleName -ErrorAction SilentlyContinue
New-NetFirewallRule `
    -DisplayName $RuleName `
    -Description "Lets the fixed-IP Pi shairport-sync reach TuneBladePi's RAOP timing/control UDP ports (required for clock sync / playback)." `
    -Direction Inbound -Action Allow -Protocol UDP `
    -RemoteAddress $PiAddress -Profile Any | Out-Null

Write-Host "Firewall rule '$RuleName' installed for Pi $PiAddress." -ForegroundColor Green
