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

```powershell
cd release
.\win-airplay.exe              # system tray app
.\win-airplay.exe discover       # scan for receivers
.\win-airplay.exe stream --pick  # CLI stream with picker
.\win-airplay.exe firewall <ip>  # fix Windows UDP firewall (admin)
```

1. Right-click the tray icon → **Stream to…** → pick your Apple TV  
2. Enter the 4-digit PIN shown on the TV (only needed once — pairing is saved under `%LOCALAPPDATA%\WinAirPlay\pairings\`)  
3. Keep **Mute PC speakers** unchecked if the TV stays silent  

Logs: `%LOCALAPPDATA%\WinAirPlay\stream.log`

### Low latency (optional)

```powershell
$env:WIN_AIRPLAY_LATENCY_MS = "80"
$env:WIN_AIRPLAY_LATENCY_FRAMES = "4410"
$env:WIN_AIRPLAY_PREBUFFER_FRAMES = "1"
.\win-airplay.exe
```

## License

MIT. Uses [TuneBladePi.Core](https://github.com/guinic/TuneBladePi) (vendored) and [@lox-audioserver/node-airplay-sender](https://github.com/lox-audioserver/node-airplay-sender).
