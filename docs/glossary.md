# Glossary

Terms used in win2ap docs, settings, and logs. For how concepts are grouped see [taxonomy.md](taxonomy.md). For install steps see [INSTALL.md](INSTALL.md); for protocol spike notes see [SPIKE.md](SPIKE.md).

## User vs implementation vocabulary

| Users see (UI, INSTALL, tray) | Code / `settings.json` / logs |
|-------------------------------|-------------------------------|
| Speaker, output, **multi-speaker** | `SpeakerPrefs`, `speakers[]`, `speaker_id` |
| AirPlay receiver, TV, HomePod | `RaopReceiver`, pairing target |
| Stream, stop streaming | `StreamSession`, `start_multi` |
| Playback delay, presets | `playbackDelayMs`, `streamingQualityPreset` |
| VB-Cable / capture from playback device | `useVirtualOutput`, `renderDeviceId` |
| (not shown) | `output=` health prefix, `speaker_*` episodes |
| Apple **multi-room** (Home grouping) | Not the same as win2ap multi-speaker |

Legacy logs may still use `speaker=`, `room=`, and `room_*`; parsers accept them. Settings may still use `rooms` until upgraded.

## AirPlay / AirPlay 2

**AirPlay** is Apple’s protocol for streaming media to compatible devices. **AirPlay 2** extends it with multi-room grouping, improved buffering, and HomePod/Apple TV features win2ap targets. win2ap sends **system audio** (not screen mirroring) over AirPlay 2 to paired **receivers** on your LAN.

## ALAC

**Apple Lossless Audio Codec**. win2ap encodes captured PCM into ALAC for realtime AirPlay audio send (via **cidermill-airplay**).

## Balanced / Fidelity / Stable

**Streaming quality presets** in Settings (and CLI `--quality`). *Balanced* is the default and runs **calibration** over time. *Fidelity* favors lower latency (*responsive*). *Stable* favors a larger buffer (*smooth*) when glitches persist. Saved as `streamingQualityPreset` in `settings.json`.

## Calibration (`stabilityCalibration`)

Per-PC auto-tuning of extra prebuffer and jitter margin. Results persist in `%LOCALAPPDATA%\win2ap\settings.json` so later sessions start closer to what works on your machine and network. Logged as `[health] episode=calibration`.

## Capture

Reading PCM audio from Windows (**WASAPI**): either from **VB-Cable** (virtual device) or **direct loopback** from a chosen render device. Only **one** capture runs at a time; **multi-speaker** mode fans it out through **CaptureFanout** (`capture_hub`).

## Capture fanout (`capture_hub`)

Module **`capture_hub`**; type **`CaptureFanout`**. Fans the single active capture into per-speaker PCM queues. Logged as `capture_hub_start` / `capture_hub_stop` when shared capture opens or closes. Not a second capture path.

## cidermill-airplay

Rust library (GPL-3.0-or-later) linked into `win2ap.exe` for HAP **pairing**, RTSP session setup, and ALAC streaming. See [NOTICE](../NOTICE) and installer source offer text.

## Discovery

Finding AirPlay targets on the LAN via **mDNS** browse of **`_raop._tcp`**. Results are **`RaopReceiver`** records (display name, host, port, TXT). CLI: `win2ap discover`; tray: **Stream to…**.

## Direct loopback

Capture mode that records from a Windows playback device without routing all system sound through VB-Cable. Useful when VB-Cable is not installed or when logs suggest high capture jitter on the virtual cable.

## Frame (`FramePcm`)

Fixed-size chunk of 16-bit stereo PCM at the kit sample rate (`iopp_ap::wasapi::PCM_FRAME_SAMPLES`). Flow: capture → **CaptureFanout** → per-speaker sender **stash** → ALAC → AirPlay. Health logs use **frames**, not milliseconds.

## HAP (HomeKit Accessory Protocol)

Pairing and encryption layer used for AirPlay 2 receiver trust. First connect shows a PIN on the TV/speaker; win2ap stores **HapCredentials** under `%LOCALAPPDATA%\win2ap\pairings\`.

## Health episode

A line in `stream.log` like `[health] episode=pcm_underrun detail=…`. Describes buffering, capture, reconnect, TV remote, shared capture (`capture_hub_*`), or per-speaker lifecycle (`speaker_*`) events. Canonical list: [`specs/006-iphone-like-auto-stream/contracts/stream-health-log.md`](../specs/006-iphone-like-auto-stream/contracts/stream-health-log.md); multi-speaker extras: [`specs/008-multi-room-airplay/contracts/multi-speaker-health-log.md`](../specs/008-multi-room-airplay/contracts/multi-speaker-health-log.md).

## LAN

Local area network (same Wi‑Fi or Ethernet as the receiver). win2ap does not stream AirPlay over the public internet.

## Loopback

Recording “what Windows is playing” from an output device (playback endpoint) rather than a physical microphone. **VB-Cable** and **direct loopback** are the two routing strategies in Settings.

## mDNS

Multicast DNS (Bonjour-style). win2ap **browse**s **`_raop._tcp.local.`** to list LAN send targets. See **RAOP**.

## iopp-kit (`iopp_*` crates)

Shared protocol contracts. win2ap imports **`iopp_ap`** (path dependency in root `Cargo.toml`). Vendor **adapters** in `win2ap-core` implement kit traits; **wire I/O** uses **cidermill-airplay** from `adapters/cidermill_outbound` and `adapters/cidermill_inbound` (`receive/` is orchestration only). Governance: `.specify/memory/constitution.md`.

## Multi-speaker

Streaming the **same** PC audio to **multiple outputs** at once under one **`StreamSession`** (`start_multi`): one shared capture and **CaptureFanout**, **one sender worker per speaker**, independent reconnect/volume. Not Apple Home **multi-room** grouping. Stopping the tray stream ends all speakers and writes one **session summary**. Limits (no whole-home clock sync in v1): [`specs/008-multi-room-airplay/spec.md`](../specs/008-multi-room-airplay/spec.md).

## Pairing

One-time trust setup with a receiver (on-screen PIN). Stored per receiver in `%LOCALAPPDATA%\win2ap\pairings\`. Re-pair after migrating from legacy Node/C# builds or when credentials are cleared.

## Playback delay (`playbackDelayMs`)

Scheduling lead time in milliseconds (roughly 30–500, default 80). Higher delay usually means smoother playout on the receiver; lower delay feels more responsive. CLI `--delay-ms` overrides saved settings for that run.

## Prebuffer / stash

**Stash** is the sender’s internal PCM buffer before encoding. **Prebuffer** / **target stash** is how many frames win2ap tries to keep queued for smooth AirPlay playout. Underruns when stash is low may insert silence until the buffer refills.

## Receiver

**Outbound (default):** an AirPlay 2 **playback device** on the LAN (Apple TV, HomePod, AirPlay speaker)—the thing win2ap **sends** audio to. Identified by name, host, and port (often **7000**). Do not confuse with **receive mode**, where the **PC** acts as the AirPlay target ([`010-airplay-receive`](../specs/010-airplay-receive/spec.md)).

## Speaker (selected output)

One AirPlay target in **multi-speaker** mode: a **`StreamTarget`** keyed by **`speaker_id`** (derived from host/port). Configured in Settings → Multi-speaker (`speakers[]`, `maxConcurrentSpeakers`); each speaker gets its own sender worker and optional per-speaker preset overrides.

## RAOP

**Remote Audio Output Protocol** — the mDNS service type **`_raop._tcp`** used to discover AirPlay audio targets. User-facing copy still says “receiver” or device name; code uses **`RaopReceiver`**.

## RTSP

Control plane for starting/stopping an AirPlay audio session. Transient RTSP issues log as `rtsp_retry` or `reconnecting` while win2ap tries to rejoin.

## Stream session (`StreamSession`)

App-wide streaming controller (one per tray/CLI run). **`start`** / **`start_multi`** open shared capture (if needed), spawn **one worker per speaker**, and drive phase (`Idle` → `Pairing` → `Streaming` → …). **`stop`** tears down all workers and capture together.

## Session summary

Single footer line in `stream.log` when **`StreamSession::stop`** completes: duration, aggregated **health** counters, metrics, and profile line. Updates **`stabilityCalibration`** from the run. Not emitted per speaker.

## Stability tier

Adaptive buffering level (0 = leanest, higher = more cushion). Changes log as `[health] episode=stability_tier`. Works with **calibration** and preset choice.

## Stream / streaming

The active path from Windows audio capture through AirPlay to a receiver. “Start streaming” in the tray begins or resumes this path for the chosen speaker(s).

## Tray (notification area)

The Windows taskbar icon for `win2ap.exe`. Left-click: quick start; right-click: **Stream to…**, **Stop**, **Settings…**.

## Underrun / backpressure

**Underrun**: sender needed audio but stash was too low (may pad with silence). **Backpressure**: internal queues grew too full (PCM or RTP); win2ap may drop or trim older samples to limit latency. Both appear in health logs.

## Virtual output (`useVirtualOutput`)

Settings flag (default **on**): route system playback through **VB-Cable** and capture from the virtual device. When **off**, win2ap uses **direct loopback** on the chosen render device (`renderDeviceId`).

## VB-Audio Virtual Cable (VB-Cable)

Third-party virtual audio device. Default win2ap mode sets Windows playback to the cable and captures from it, which reliably grabs **system audio**. Optional; **direct loopback** is the alternative.

## WASAPI

**Windows Audio Session API**. win2ap uses WASAPI for capture timing and device selection on Windows 10/11.