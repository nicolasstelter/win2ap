# win2ap

Stream **Windows system audio** to AirPlay 2 receivers (Apple TV, HomePod, etc.) — free, open source.

## Requirements

- Windows 10 1809+ (64-bit)
- [.NET 8 SDK](https://dotnet.microsoft.com/download) (to build)
- [Node.js](https://nodejs.org/) (for the AirPlay sender)
- PC and receiver on the same LAN

## Setup

```powershell
git clone https://github.com/nicolasstelter/win2ap.git
cd win2ap
npm install
dotnet publish src/WinAirPlay/WinAirPlay.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release
dotnet publish src/WinAirPlay.Capture/WinAirPlay.Capture.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release
Copy-Item scripts\* release\scripts\ -Force
```

## Usage

Double-click `release\win2ap.exe` for the tray app — no terminal window.

Open **Settings…** from the tray menu for streaming quality, PC audio routing, mute, **Start with Windows**, **Show in taskbar**, firewall help, and the log file.

CLI (from PowerShell or cmd):

```powershell
cd release
.\win2ap.exe              # same as double-click (tray only)
.\win2ap.exe discover       # scan for receivers
.\win2ap.exe stream --pick  # CLI stream with picker
.\win2ap.exe firewall <ip>  # fix Windows UDP firewall (admin)
```

1. Right-click the tray icon → **Stream to…** → pick your Apple TV  
2. Enter the 4-digit PIN shown on the TV (only needed once — pairing is saved under `%LOCALAPPDATA%\win2ap\pairings\`)  
3. In **Settings…**, keep **Mute PC speakers** unchecked if the TV stays silent  

Logs: `%LOCALAPPDATA%\win2ap\stream.log`  
Settings: `%LOCALAPPDATA%\win2ap\settings.json`

### Streaming quality and delay

In **Settings…** → *Streaming quality*:

- **Playback delay** (30–500 ms, default 80): tune lip-sync with TV video or add buffer on weak Wi‑Fi.
- **Quality preset**: *Balanced* (default), *Responsive* (less buffering), or *Smooth* (more buffering).

Changes apply when you **start or restart** streaming.

The default **Balanced** preset is tuned for iPhone-like stability on typical home Wi‑Fi. To compare against an iPhone on the same receiver, see `specs/002-iphone-stream-stability/contracts/stability-benchmark.md`. Stream health episodes are written to `stream.log` as `[health] episode=…` lines.

CLI overrides (one session only):

```powershell
.\win2ap.exe stream 192.168.1.10 --delay-ms 120 --quality stable
```

**Precedence**: CLI flags → saved settings (`settings.json`) → defaults (80 ms / balanced, RTP lead 4410 frames). Tray changes are not overridden by leftover `WIN2AP_*` variables in your shell profile.

### Advanced tuning (optional)

```powershell
$env:WIN2AP_LATENCY_MS = "80"
$env:WIN2AP_LATENCY_FRAMES = "3528"
$env:WIN2AP_PREBUFFER_FRAMES = "1"
$env:WIN2AP_QUALITY_PRESET = "balanced"
.\win2ap.exe
```

## License

[MIT](LICENSE) for win2ap’s own code. Third-party components (including
**AGPL-3.0** for [@lox-audioserver/node-airplay-sender](https://github.com/lox-audioserver/node-airplay-sender))
are listed in [NOTICE](NOTICE). Uses vendored
[TuneBladePi.Core](https://github.com/guinic/TuneBladePi) for discovery and capture.
