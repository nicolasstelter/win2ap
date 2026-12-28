# win2ap

Stream **Windows system audio** to AirPlay 2 receivers (Apple TV, HomePod, etc.) — free, open source.

## Requirements

- Windows 10 1809+ (64-bit)
- [Rust toolchain](https://rustup.rs/) 1.89+ (to build)
- PC and receiver on the same LAN
- **[VB-Audio Virtual Cable](https://vb-audio.com/Cable/)** recommended (default routing mode switches Windows output to the cable and captures it)

## Build

```powershell
git clone https://github.com/nicolasstelter/win2ap.git
cd win2ap
cargo build --release -p win2ap
```

The binary is at `target\release\win2ap.exe`. Firewall help in Settings finds `scripts\setup-firewall.ps1` next to the exe or, when running from `target\release`, in the repo `scripts\` folder.

No Node.js or .NET required to **run** the release binary.

After upgrading from older C#/Node builds, **re-pair receivers once** (pairings live under `%LOCALAPPDATA%\win2ap\pairings\`).

## Usage

Double-click `target\release\win2ap.exe` for the tray app.

**Left-click** the notification-area icon to start streaming (uses your last receiver, or the only device found). **Right-click** for **Stream to…**, **Stop streaming**, and **Settings…**.

**Settings…** covers streaming quality, VB-Cable vs direct loopback, mute, **Start with Windows**, firewall help, and the log file.

CLI:

```powershell
.\target\release\win2ap.exe discover
.\target\release\win2ap.exe stream --pick
.\target\release\win2ap.exe stream 192.168.1.10 --delay-ms 120 --quality stable
.\target\release\win2ap.exe firewall 192.168.1.10
.\target\release\win2ap.exe help
```

Logs: `%LOCALAPPDATA%\win2ap\stream.log`  
Settings: `%LOCALAPPDATA%\win2ap\settings.json`

### Streaming quality

- **Playback delay** (30–500 ms, default 80)
- **Presets**: `balanced`, `fidelity` (responsive), `stable` (smooth)

**Precedence**: CLI `--delay-ms` / `--quality` → saved `settings.json` → defaults.

### Stability benchmark (manual)

Before treating a build as production-ready on your LAN, run [`specs/002-iphone-stream-stability/contracts/stability-benchmark.md`](specs/002-iphone-stream-stability/contracts/stability-benchmark.md) against your Apple TV.

### AirPlay spike

See [`docs/SPIKE.md`](docs/SPIKE.md) and `cargo run -p ap2_spike -- <host>` for pairing-only checks.

## License

[MIT](LICENSE) for win2ap application code. The AirPlay sender crate **cidermill-airplay** is GPL-family; see [NOTICE](NOTICE) for the full third-party list.