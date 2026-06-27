# TuneBladePi

[![CI](https://github.com/guinic/TuneBladePi/actions/workflows/ci.yml/badge.svg)](https://github.com/guinic/TuneBladePi/actions/workflows/ci.yml)

**Stream your Windows system audio to a Raspberry Pi over AirPlay.**

TuneBladePi is a Windows AirPlay 1 / RAOP *sender*. It captures whatever your PC
is playing (WASAPI loopback), encodes it to ALAC, and streams it over RTP/UDP to a
Raspberry Pi running [shairport-sync](https://github.com/mikebrady/shairport-sync) —
turning the Pi into a wireless speaker for the whole machine. It also forwards
*now-playing* metadata (title, artist, album, cover art, progress) over shairport's
standard DMAP channel, so a receiver display can show what's playing.

No receiver-side changes are required: it talks to **stock shairport-sync** over
unencrypted RAOP and the standard metadata channel.

---

## How it works

```
Windows audio (WASAPI loopback)  ─┐
                                  ├─► ALAC encode ─► RTP/UDP ─► shairport-sync (Pi) ─► speakers
now-playing metadata (GSMTC) ─────┘                  ▲
                                                      │ timing / control (UDP, both directions)
```

The receiver anchors its clock by sending NTP-style **timing requests back to this
PC**. That return traffic is inbound UDP, which Windows Firewall blocks by default —
see [Firewall](#firewall-important) below. Without it the handshake succeeds but you
hear nothing.

## Requirements

- **Windows 10 version 1809 (build 17763) or later, 64-bit.** Released builds are
  self-contained, so **no .NET install is needed** to run the app.
- A **Raspberry Pi (or any host) running shairport-sync**, reachable on your LAN.
  A fixed IP (or a stable hostname) is recommended.
- The two devices on the **same network** (mDNS discovery uses the local subnet).

## Install

1. Download the latest `TuneBladePi-vX.Y.Z-win-x64.zip` from the
   [Releases](https://github.com/guinic/TuneBladePi/releases) page.
2. Unzip the **whole folder** somewhere (the `.exe` ships with a few native WPF
   DLLs that must sit beside it).
3. Run `TuneBladePi.App.exe`.

> **SmartScreen note.** The binary is not code-signed, so Windows SmartScreen may
> warn on first launch ("Windows protected your PC"). Choose **More info → Run
> anyway**. Signing is tracked but not yet in place.

## Firewall (important)

AirPlay needs the receiver to reach this PC's timing port, and Windows blocks that
inbound UDP by default. Add the one narrow rule in either way:

- **In the app:** when audio won't play, the *"Pas de son ?"* banner offers
  **Add firewall rule**. It elevates (UAC) and adds an inbound-UDP allow rule
  scoped to this executable.
- **By script (manual):** run the bundled PowerShell helper, scoped to the Pi's IP:

  ```powershell
  pwsh -ExecutionPolicy Bypass -File tools/Setup-Firewall.ps1 -PiAddress 192.168.129.12
  ```

  It self-elevates and creates an inbound-UDP rule allowing only that address.

## First connection

1. Open **Appareils** (Devices). Pick your receiver from the discovered list, or
   type the Pi's **IP address** manually. The default **RTSP port is 5000**.
2. Click **Connecter** (Connect). Within a second or two the status reads
   *streaming* and the Pi starts playing your PC audio.
3. Play anything on Windows; with metadata enabled it appears on the receiver.

A few useful options live under **Réglages** (Settings):

- **Latency** — audio buffer in ms (2000 ms is a robust default).
- **Auto-pause after silence** — stop the stream after N seconds of silence.
- **Mute this PC's speakers while streaming** — avoid hearing the audio twice.
- **Send now-playing info**, **auto-reconnect**, **theme**, and start-up / tray
  behaviour (start with Windows, minimise to the notification area, …).

The app runs in **French** on a French Windows and **English** otherwise.

## Testing the pipeline (headless)

`tools/LiveTest` is a console smoke test for the streaming stack — handy for
verifying connectivity without the GUI:

```bash
# Stream a 6-second sine test tone to the Pi
dotnet run --project tools/LiveTest/LiveTest.csproj -- 192.168.129.12 6

# Scan the LAN for AirPlay (_raop._tcp) receivers via mDNS
dotnet run --project tools/LiveTest/LiveTest.csproj -- discover

# Probe the connection/handshake only (no streaming)
dotnet run --project tools/LiveTest/LiveTest.csproj -- test 192.168.129.12 5000

# Stream real system-audio capture for 25 seconds (exercises WASAPI + resampler)
dotnet run --project tools/LiveTest/LiveTest.csproj -- capture 192.168.129.12 25
```

> For audio to actually *play* (rather than just buffer), the firewall rule above
> must be in place — this applies to the test tool too.

## Build from source

The solution uses the `.slnx` format, which needs the .NET 9 SDK (or newer) to
parse; the app itself targets `net8.0-windows`, so the **.NET 8 SDK** must also be
installed for its desktop targeting pack. (CI installs both.)

```bash
dotnet restore TuneBladePi.slnx
dotnet build   TuneBladePi.slnx --configuration Release      # must stay 0 warning / 0 error
dotnet test    tests/TuneBladePi.Core.Tests/TuneBladePi.Core.Tests.csproj
```

Produce a self-contained, single-file release build:

```bash
dotnet publish src/TuneBladePi.App/TuneBladePi.App.csproj -p:PublishProfile=win-x64
# output: src/TuneBladePi.App/bin/publish/win-x64/
```

Tagging a commit `vX.Y.Z` (after bumping `<Version>` in
`src/TuneBladePi.App/TuneBladePi.App.csproj`) triggers the **Release** workflow,
which publishes, zips the folder, and attaches it to a GitHub release.

## Architecture

The code is split so that everything network/audio/metadata lives in a UI-free,
unit-tested **Core**, with the WPF **App** on top.

| Layer | Key files |
|---|---|
| Session façade | `Core/AirPlay/AirPlaySession.cs`, `AirPlayState.cs` |
| RTSP handshake (TCP) | `Core/Rtsp/RtspClient.cs`, `RtspResponse.cs`, `DmapWriter.cs` |
| RTP audio + clock | `Core/Rtp/RtpAudioSender.cs`, `ControlSyncService.cs`, `TimingService.cs`, `AlacEncoder.cs` |
| Audio capture | `Core/Audio/WasapiLoopbackSource.cs`, `TestToneSource.cs` |
| Windows metadata | `Core/Metadata/SystemMediaMonitor.cs` (GSMTC) |
| Configuration | `Core/Configuration/StreamSettings.cs`, `SettingsStore.cs` |
| UI (WPF + WPF-UI) | `App/MainWindow.xaml`, `App/Pages/*`, `App/ViewModels/MainViewModel.cs` |

```
src/
  TuneBladePi.Core/   class library, no WPF dependency — fully unit-tested
  TuneBladePi.App/    WPF desktop app (WPF-UI / Fluent, MVVM)
tests/
  TuneBladePi.Core.Tests/   xUnit suite over Core
tools/
  LiveTest/           headless streaming smoke test
  Setup-Firewall.ps1  inbound-UDP firewall rule helper
```

**Stack:** WPF + WPF-UI 4.3.0 (Fluent / Mica), CommunityToolkit.Mvvm 8.4.2,
NAudio, and GSMTC (WinRT) for now-playing metadata.
