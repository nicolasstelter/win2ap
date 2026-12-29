# win2ap

Stream **Windows system audio** to AirPlay 2 receivers (Apple TV, HomePod, etc.) — free, open source.

## Install (Windows users)

Download **`win2ap-{version}-x64-setup.exe`** from [GitHub Releases](https://github.com/nicolasstelter/win2ap/releases) and follow **[docs/INSTALL.md](docs/INSTALL.md)**. No Rust or Git required.

Maintainers publish installers by pushing a version tag (e.g. `v0.2.0`) matching `Cargo.toml`; see [installer/README.md](installer/README.md).

## Requirements (build from source)

- Windows 10 1809+ (64-bit)
- [Rust toolchain](https://rustup.rs/) 1.89+ (to build)
- **IOPP** flow stack from [iopp-kit/project](https://github.com/iopp-kit/project) (git **`rev`** `2fccb198…`, release **v0.1.1** — see root `Cargo.toml`). Optional local checkout: copy [`.cargo/config.toml.example`](.cargo/config.toml.example) to `.cargo/config.toml` to `[patch]` path deps under `../../coding/iopp`.
- PC and receiver on the same LAN
- **[VB-Audio Virtual Cable](https://vb-audio.com/Cable/)** recommended (default routing mode switches Windows output to the cable and captures it)

## Build

```powershell
git clone https://github.com/nicolasstelter/win2ap.git
cd win2ap
cargo build --release -p win2ap
```

The binary is at `target\release\win2ap.exe`. On first stream to each TV, win2ap can prompt for a Windows Firewall rule; you can also use the tray menu or **Settings… → Troubleshooting**. The helper script lives under `scripts\setup-firewall.ps1` (beside the exe when installed).

No Node.js or .NET required to **run** the release binary.

After upgrading from older C#/Node builds, **re-pair receivers once** (pairings live under `%LOCALAPPDATA%\win2ap\pairings\`).

## Usage

Double-click `target\release\win2ap.exe` for the tray app. Discovery, pairing, and streaming use **AirPlay 2** on your LAN.

**Left-click** the notification-area icon to start streaming (uses your last receiver, or the only device found). **Right-click** for **Stream to…**, **Stop streaming**, and **Settings…**.

**Settings…** covers streaming quality, VB-Cable vs direct loopback, mute, **Start with Windows**, firewall troubleshooting, and the log file.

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

While streaming, the log records `[health] episode=…` lines (backpressure, underruns with silence padding, capture starvation, tier changes, reconnects). Each session ends with a `session summary:` line of counters. Field reference: [`specs/006-iphone-like-auto-stream/contracts/stream-health-log.md`](specs/006-iphone-like-auto-stream/contracts/stream-health-log.md).

### Streaming quality

- **Playback delay** (30–500 ms, default 80)
- **Presets**: `balanced`, `fidelity` (responsive), `stable` (smooth)

**Precedence**: CLI `--delay-ms` / `--quality` → saved `settings.json` → defaults.

### iPhone-like streaming and calibration

Default **balanced** preset auto-tunes buffering per PC (`stabilityCalibration` in `%LOCALAPPDATA%\win2ap\settings.json`). You rarely need to open settings.

### Stability benchmark (manual)

Before treating a build as production-ready on your LAN, run [`specs/006-iphone-like-auto-stream/contracts/stability-benchmark.md`](specs/006-iphone-like-auto-stream/contracts/stability-benchmark.md) (iPhone A/B + calibration Procedure E). Quick validation: [`specs/006-iphone-like-auto-stream/quickstart.md`](specs/006-iphone-like-auto-stream/quickstart.md).

### AirPlay 2 spike

See [`docs/SPIKE.md`](docs/SPIKE.md) and `cargo run -p ap2_spike -- <host>` for AirPlay 2 pairing-only checks.

## Development

```powershell
cargo test -p win2ap-core
cargo build --release -p win2ap
```

Integration-style tests live under `crates/win2ap-core/tests/` (profile resolver, credentials, settings I/O).

Contributor docs: [architecture](docs/architecture.md), [taxonomy](docs/taxonomy.md), [glossary](docs/glossary.md).

## License

[MIT](LICENSE) for win2ap application code. Release binaries also incorporate **cidermill-airplay** (GPL-3.0-or-later); see [NOTICE](NOTICE) and installer `SOURCE_OFFER.txt` for attribution and corresponding source.

AirPlay, Apple TV, and HomePod are trademarks of Apple Inc. win2ap is not affiliated with Apple.