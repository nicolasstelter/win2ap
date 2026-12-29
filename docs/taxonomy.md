# Taxonomy

How win2ap concepts are grouped: product areas, runtime layers, on-disk artifacts, and feature specs. Term definitions live in [glossary.md](glossary.md).

## Product scope

| Domain | What it covers | Primary UX / entry |
|--------|----------------|-------------------|
| **Outbound streaming** | Windows system audio → one or more AirPlay 2 **receivers** | Tray left-click, **Stream to…**, CLI `stream` |
| **Inbound receive** *(planned)* | iPhone / other senders → PC speakers ([`010-airplay-receive`](../specs/010-airplay-receive/spec.md)) | Settings receive mode; mutually exclusive with outbound by default |
| **Discovery & pairing** | mDNS find receivers, HAP PIN, saved credentials | **Stream to…**, first connect PIN, `%LOCALAPPDATA%\win2ap\pairings\` |
| **Audio routing** | How PCM is obtained from Windows | VB-Cable vs **direct loopback**, device pickers in Settings |
| **Quality & stability** | Presets, delay, calibration, adaptive tiers | Settings streaming; `streamingQualityPreset`, `playbackDelayMs`, `stabilityCalibration` |
| **Health & diagnostics** | Buffering episodes, session summary, optional network hints | `stream.log`, tray subset; [stream health contract](../specs/006-iphone-like-auto-stream/contracts/stream-health-log.md) |
| **Multi-speaker** | One capture, N sender workers (one `StreamSession`) | Settings → Multi-speaker ([`008-multi-room-airplay`](../specs/008-multi-room-airplay/spec.md)) |
| **Windows integration** | Firewall, autostart, per-user install, updates | Tray troubleshooting; [`005-windows-user-installer`](../specs/005-windows-user-installer/spec.md), [`007-installable-app-updater`](../specs/007-installable-app-updater/spec.md) |

**Non-goals in core outbound path:** screen mirroring, internet-wide streaming, licensing Apple media.

win2ap imports **`iopp_ap`**, the AirPlay binding over `iopp_core` and the flow kits (WASAPI, ALAC, HAP, mDNS, RTSP, RTP, NTP). Vendor implementations live in **`win2ap-core/src/adapters/`** (`wasapi`, `alac`, `cidermill`, `mdns`, `rtp`, `ntp`). Organization: iopp `.specify/memory/organization.md`.

## Runtime layers (outbound)

Data and control flow from PC speakers to the TV/HomePod. Implementation is mostly `crates/win2ap-core`; shell is `crates/win2ap`.

```text
┌─────────────────────────────────────────────────────────────────┐
│ Shell: tray (win2ap::tray), CLI (win2ap::cli), settings UI    │
└────────────────────────────┬────────────────────────────────────┘
                             │ speakers, targets, user actions
┌────────────────────────────▼────────────────────────────────────┐
│ Orchestration: session, speaker, capture_hub, health_supervisor   │
└─────┬──────────────────┬──────────────────┬─────────────────────┘
      │                    │                  │
      ▼                    ▼                  ▼
┌───────────┐      ┌───────────────┐    ┌─────────────────────────┐
│ audio     │      │ discovery     │    │ firewall, updater,      │
│ (WASAPI,  │      │ (mDNS / RAOP) │    │ network_stats, receive  │
│ VB-Cable) │      │               │    │ (parallel product areas)  │
└─────┬─────┘      └───────────────┘    └─────────────────────────┘
      │ PCM frames
      ▼
┌─────────────────────────────────────────────────────────────────┐
│ Per-speaker sender: profile, calibration, stability, stash, ALAC │
│ → win2ap adapters + cidermill-airplay (HAP, RTSP, RTP)          │
└────────────────────────────┬────────────────────────────────────┘
                             │ AirPlay 2 on LAN
                             ▼
                      Receiver (Apple TV, HomePod, …)
```

| Layer | Modules (indicative) | Responsibility |
|-------|------------------------|----------------|
| **Capture** | `audio`, `capture_hub` | Single active WASAPI path; fan-out to speakers |
| **Session** | `session`, `speaker` | Start/stop, targets, multi-speaker membership, reconnect policy |
| **Send pipeline** | `sender`, `profile`, `calibration`, `stability`, `stream_metrics` | Buffering, encode, AirPlay write, adaptive tier |
| **Observability** | `health`, `health_supervisor`, `network_stats` | Log episodes, tray-worthy events, optional network stress |
| **Platform** | `paths`, `settings`, `firewall`, `updater`, `discovery` | Persistence, OS rules, updates, LAN browse |

## Modes of operation

| Mode | Capture direction | AirPlay role | Typical conflict rule |
|------|-------------------|--------------|------------------------|
| **Outbound (send)** | Windows → PCM | PC is **sender** | One shared capture for all active speakers |
| **Inbound (receive)** | AirPlay → PCM → Windows output | PC is **receiver** | Spec 010: default **not** concurrent with outbound |
| **Idle** | None | — | Discovery may still run for UI lists |

## Persistence taxonomy

All per-user under `%LOCALAPPDATA%\win2ap\` unless noted.

| Class | Examples | Mutable by |
|-------|----------|------------|
| **Preferences** | `settings.json` (presets, delay, routing, update checks, `speakers[]`) | User via Settings / CLI flags (session overrides) |
| **Trust material** | `pairings/*` (HAP storage per receiver) | First pairing; cleared on re-pair or manual delete |
| **Operational logs** | `stream.log` (`[health]`, `session summary:`) | Append-only during runs |
| **Install payload** | `%LOCALAPPDATA%\Programs\win2ap\` | Installer / in-app updater |

Install layout contract: [`specs/005-windows-user-installer/contracts/install-layout.md`](../specs/005-windows-user-installer/contracts/install-layout.md).

## Feature specs (`specs/NNN-*`)

Numbered folders describe behavior and contracts. Prefer **`contracts/*.md`** and **`quickstart.md`** over legacy plan/tasks paths ([specs README](../specs/README.md)).

| ID | Theme | Status (folder) |
|----|--------|-----------------|
| **001** | Stream quality settings (presets, delay) | Implemented (Rust) |
| **002** | Stream stability / health log | Implemented; episodes in `health.rs` |
| **003** | Windows autostart | Implemented |
| **004** | Tray click to start stream | Implemented |
| **005** | Per-user Windows installer | Implemented |
| **006** | iPhone-like auto-stream (calibration, benchmarks) | Implemented; validation anchor |
| **007** | In-app updater | Implemented |
| **008** | Multi-speaker (shared capture, per-speaker workers) | Engine + settings (`speakers[]`); tray UX evolving |
| **009** | User-visible network quality | Draft |
| **010** | AirPlay receive on Windows | Draft (`receive` module scaffold) |
| **011** | Stream to AirPods / personal targets | Draft (discovery heuristics + profile defaults) |

Cross-cutting **contracts** (schemas, log formats, limits) sit beside each spec under `contracts/`.

## Documentation map

| Doc | Audience | Role in taxonomy |
|-----|----------|------------------|
| [README.md](../README.md) | Everyone | Product summary, build, usage entry |
| [INSTALL.md](INSTALL.md) | Windows installers | Distribution & upgrade class |
| [SPIKE.md](SPIKE.md) | Maintainers | Protocol/library proof (cidermill-airplay) |
| [glossary.md](glossary.md) | Everyone | Term → definition |
| [architecture.md](architecture.md) | Contributors | Crates, modules, runtime diagrams |
| **taxonomy.md** (this file) | Contributors & power users | Term → **group** and **layer** |
| `specs/**` | Design & QA | Normative behavior by feature ID |
| [NOTICE](../NOTICE) | Legal / compliance | Third-party stack (GPL airplay lib) |

## External stacks (classification)

| Stack | Layer | Notes |
|-------|--------|------|
| **cidermill-airplay** | AirPlay 2 protocol | Pairing, session, ALAC send; GPL in release binary |
| **WASAPI / Windows audio** | Capture & playback | Devices, loopback, virtual cable routing |
| **mDNS** | Discovery | LAN receiver advertisements |
| **Inno Setup** (`installer/`) | Ship vehicle | Per-user setup exe, VB-Cable optional hook |

For protocol experiments without the full app, see **`ap2_spike`** ([SPIKE.md](SPIKE.md)) — same pairing class as production, narrower scope than `win2ap-core::sender`.