# Architecture

Rust workspace that streams Windows system audio to AirPlay 2 receivers. This page is the structural view; [taxonomy.md](taxonomy.md) classifies domains and [glossary.md](glossary.md) defines terms.

## Workspace

| Crate / binary | Role |
|----------------|------|
| **`win2ap`** (`crates/win2ap`) | `win2ap.exe`: tray shell, settings UI (`ui`), CLI (`cli`), single-instance guard |
| **`win2ap-core`** (`crates/win2ap-core`) | Streaming engine: capture, sessions, send pipeline, settings I/O, discovery, firewall helpers, updater |
| **`ap2_spike`** (`examples/ap2_spike`) | Maintainer spike: pairing + short send without full tray ([SPIKE.md](SPIKE.md)) |

Release builds produce one GUI/CLI binary that links **win2ap-core**, **`iopp_ap`** (path: integration kit contracts), and **cidermill-airplay** (AirPlay 2 wire protocol, GPL — see [NOTICE](../NOTICE)).

## Integration boundary (kits, adapters, wire)

win2ap separates **protocol contracts** from **vendor code** and **product orchestration**:

```mermaid
flowchart LR
    subgraph Product["win2ap-core"]
        SS["session / sender"]
        Adp["adapters/*"]
    end
    subgraph Kits["iopp_ap (path dep)"]
        W["wasapi frame size"]
        A["alac::Encode"]
        H["hap trust contracts"]
        R["rtsp / rtp / ntp traits"]
        M["mDNS kit surface"]
    end
    subgraph Wire["cidermill-airplay 0.11"]
        CM["HAP, RTSP, RealtimeSender, ALAC config"]
    end
    SS --> Adp
    Adp --> Kits
    Adp --> CM
    CM --> LAN["AirPlay receiver"]
```

| Layer | Location | Responsibility |
|-------|----------|----------------|
| **Kits** | `iopp_ap` | Stable traits, frame sizes, shared error/recovery/deadline/backoff contracts, kit-owned concrete types, tests against contracts |
| **Adapters** | `win2ap-core::adapters` | Map kit traits onto WASAPI, `alac` crate, `mdns-sd`, UDP RTP, host clock, and cidermill session/encode APIs |
| **Product** | `session`, `sender`, `capture_hub`, … | Capture once, fan out, per-speaker workers, health, settings |

Governance for role ownership: [`.specify/memory/constitution.md`](../.specify/memory/constitution.md) v1.0.2 and feature [`012-integration-stack`](../specs/012-integration-stack/quickstart.md).

### Adapter facades (orchestration entry points)

Orchestration calls **narrow adapter APIs**; it does not import the wire stack or deep adapter modules.

| Facade | Module | Used by |
|--------|--------|---------|
| Send error classification | `adapters::cidermill::classify_send_error` | `session` (speaker workers) |
| Outbound stream | `adapters::cidermill_outbound::run` + `OutboundConfig` with contract credentials | `sender::AirPlaySender` |
| Inbound receive | `adapters::cidermill_inbound::InboundReceiveRuntime` | `receive::ReceiveService` |
| Playout delay | `audio::playout::QueueDelay` → mapped to wire sink in `cidermill_inbound::host` | receive playout thread |

**CI**: `scripts/check-integration-boundaries.sh` (or `cargo test -p win2ap-core --test integration_stack_boundary`) asserts orchestration sources do not `use` the wire-stack crate.

Single-receiver streaming is implemented as **`start_multi` with one target**; there is no separate legacy send path.

## System overview

```mermaid
flowchart TB
    subgraph User["User / Windows"]
        U[User]
        WASAPI["WASAPI audio stack"]
        FW["Windows Firewall"]
    end

    subgraph Shell["crates/win2ap"]
        Tray["Tray + menus"]
        UI["Settings UI"]
        CLI["CLI subcommands"]
    end

    subgraph Core["crates/win2ap-core"]
        SS["StreamSession"]
        CH["CaptureFanout"]
        Cap["LoopbackCapture / VirtualOutput"]
        Prof["Profile + Calibration + Stability"]
        Send["AirPlaySender"]
        Adp["adapters/"]
        Disc["Discovery mDNS"]
        Set["settings.json"]
        Pair["pairings/ credentials"]
        Log["stream.log + health"]
        Upd["Updater"]
        Recv["ReceiveService (010, WIP)"]
    end

    subgraph External["LAN & libraries"]
        MDNS["mDNS receivers"]
        IOP["iopp_ap kits"]
        AP["cidermill-airplay"]
        R1["Apple TV / HomePod"]
        R2["Other AirPlay 2 receiver"]
    end

    U --> Tray
    U --> CLI
    Tray --> SS
    CLI --> SS
    UI --> Set
    SS --> Set
    SS --> Prof
    SS --> Cap
    Cap --> WASAPI
    Cap --> CH
    CH --> Send
    Prof --> Send
    Send --> Pair
    Send --> Adp
    Adp --> IOP
    Send --> AP
    AP --> R1
    AP --> R2
    Disc --> MDNS
    Tray --> Disc
    CLI --> Disc
    SS --> Log
    Tray --> Log
    SS --> FW
    Recv -.->|"inbound audio (planned)"| WASAPI
    Recv -.-> AP
    Upd --> U
```

**Outbound path (today):** the shell asks `StreamSession` to stream to one or more **speakers** (`StreamTarget`). Session starts a single **capture** (VB-Cable virtual output or direct loopback), pumps frames through **CaptureFanout**, and runs one **sender worker** per active speaker. Each worker applies the resolved **profile**, maintains a PCM **stash** ( **`iopp_ap::wasapi`** frame size), encodes **ALAC** via **`adapters::cidermill`**, and writes via **cidermill-airplay** `RealtimeSender`. Push-path **network_stats** samples `iopp_ap::rtp` carriage via **`adapters::cidermill_rtp`**. Health lines and session summaries go to **stream.log** (and selected lines to the tray).

**Inbound receive:** `receive` module and [`010-airplay-receive`](../specs/010-airplay-receive/spec.md) describe PC-as-receiver mode (`outbound_blocked_reason` when receive is active). Default policy: not concurrent with outbound send.

## Session and multi-speaker

`StreamSession` owns lifecycle: phase (`Idle` → `Pairing` → `Streaming` → …), stop flags, PIN channels for HAP pairing, worker threads, and optional fanout handle. Adding a speaker registers a per-speaker queue on the fanout; `begin_stream` attaches that speaker only after AirPlay audio is live so outputs do not hear partial startup.

```mermaid
sequenceDiagram
    participant T as Tray / CLI
    participant S as StreamSession
    participant C as WASAPI capture
    participant F as CaptureFanout
    participant W as Sender worker
    participant A as cidermill-airplay
    participant TV as Receiver

    T->>S: start speaker A (and optionally B, …)
    S->>C: start single capture (if needed)
    S->>F: register speaker queues
    par Per speaker
        S->>W: spawn worker (profile, stash)
        W->>A: connect / pair if needed
        A->>TV: RTSP SETUP
        W->>S: READY
        S->>F: begin_stream(speaker)
    end
    loop While streaming
        C->>F: FramePcm
        F->>W: FramePcm (per active speaker)
        W->>W: stash, tier, metrics
        W->>A: ALAC RTP
        A->>TV: audio
    end
    T->>S: stop all speakers
    S->>W: signal stop
    W->>A: teardown
    S->>C: stop capture when last speaker ends
    S->>S: session summary → stream.log (once, all speakers)
```

Speaker identity is stable (`speaker_id` from `host:port`, see `speaker::speaker_id`). Reconnect uses up to **`SPEAKER_MAX_RECONNECT_ATTEMPTS`** per worker with backoff; one speaker failing should not tear down unrelated outputs ([`008-multi-room-airplay`](../specs/008-multi-room-airplay/spec.md)). **Note:** `stop` ends every active speaker; there is one summary line per `StreamSession` stop, not per speaker.

### Concurrency (typical outbound run)

| Thread / task | Owner | Role |
|----------------|--------|------|
| Capture pump | `LoopbackCapture` / `VirtualOutput` | WASAPI → bounded channel of `audio::FramePcm` |
| Fanout pump | `CaptureFanout` | One thread; `try_send` duplicate frames to each **active** speaker queue (128 frames each) |
| Sender worker × N | `session::spawn_speaker_worker` → `AirPlaySender::run` | Pair/connect, stash, ALAC encode, RTP; reconnect loop |
| Tray / UI | `win2ap` | Menus, discovery refresh, PIN prompts; calls into `StreamSession` on user action |

`CaptureFanout` shares frame references across speakers (copy per queue send). Inactive speakers keep a registered queue but receive no frames until `begin_stream`.

## Module map (`win2ap-core`)

| Area | Modules | Notes |
|------|---------|--------|
| Audio I/O | `audio::*` | `capture`, `virtual_output`, `devices`, `render_playback`, `mute`, `resample` |
| Fan-out | `capture_hub` | `CaptureFanout`: register / `begin_stream` / `end_stream` / unregister |
| Kit adapters | `adapters::*` | See table below |
| AirPlay send | `sender`, `adapters/cidermill_outbound` | Thin `AirPlaySender::run`; wire loop and pairing on outbound adapter |
| Orchestration | `session`, `speaker` | `start` / `start_multi` / `stop`, `StreamTarget`, `SpeakerPrefs`, health tagging |
| Quality | `profile`, `calibration`, `stability`, `stream_metrics` | Presets, delay, persisted calibration, adaptive tier |
| Observability | `health`, `health_supervisor`, `network_stats` | Episode kinds, tray filtering, optional network stress sampling |
| Inbound (WIP) | `receive::service`, `adapters/cidermill_inbound` | `ReceiveService` orchestration; wire receive in inbound adapter — spec 010 |
| Platform | `discovery`, `firewall`, `paths`, `settings`, `updater` | mDNS browse, UDP rules, `%LOCALAPPDATA%` layout, GitHub updates |

### `adapters/` modules

| Module | Implements / wraps | Backing |
|--------|---------------------|---------|
| `wasapi` | Kit capture source hooks | Windows WASAPI / `wasapi` crate |
| `alac` | `iopp_ap::alac::Encode` | `alac` crate encoder used where kit tests expect it |
| `cidermill` | HAP `Pair`/`Verify`, `Encode`, RTSP session phase, cred I/O | **cidermill-airplay** |
| `cidermill_rtp` | `PushReplaySource` / `InboundCarriageSource` over cidermill stats → `iopp_ap::rtp` | **cidermill-airplay** |
| `cidermill_outbound` | Realtime send (control channel, RTP, events) | **cidermill-airplay** |
| `cidermill_inbound` | Receiver host, identity, paired senders, advertise | **cidermill-airplay** + `adapters/mdns` |
| `mdns` | Kit mDNS browse surface | `mdns-sd` |
| `rtp` | RTP carriage trait | UDP sockets |
| `ntp` | Host clock / timing helper | OS time |

## Shell map (`crates/win2ap`)

| Area | Modules | Notes |
|------|---------|--------|
| Entry | `main.rs` | Tray when no args; CLI when subcommands present |
| Tray | `tray.rs` | Stream/stop, discovery menu, defers to `win2ap-core` |
| CLI | `cli.rs` | `discover`, `stream`, `firewall`, update helpers |
| Settings UI | `ui::*` | Native settings window, PIN prompt, icons |
| Win32 glue | `win32::*` | Single instance, console attach, autostart, dialogs, tray icon |

The shell does not implement streaming logic; it loads **`AppSettings`**, runs **discovery**, and drives **`StreamSession`** / **firewall** / **updater** APIs from **win2ap-core**.

## Persistence and trust boundaries

```mermaid
flowchart LR
    subgraph Install["Install dir"]
        EXE["win2ap.exe"]
    end
    subgraph Data["%LOCALAPPDATA%\\win2ap"]
        SJ["settings.json"]
        PR["pairings/*"]
        SL["stream.log"]
    end
    EXE -->|"reads/writes"| SJ
    EXE -->|"reads/writes"| PR
    EXE -->|"append"| SL
```

Pairings hold **HAP credentials** only (see [SPIKE.md](SPIKE.md)); they are not shipped with the installer.

**`settings.json`** holds global streaming prefs (`streamingQualityPreset`, `playbackDelayMs`, `useVirtualOutput`, `stabilityCalibration`, update prefs), plus **multi-speaker** state: `speakers[]` (`SpeakerPrefs`), `maxConcurrentSpeakers` (default 8). Deserialization still accepts legacy keys `rooms` and `maxConcurrentRooms`; they merge into the speaker fields on load.

## Related docs

- [INSTALL.md](INSTALL.md) — how the binary is delivered and upgraded  
- [SPIKE.md](SPIKE.md) — AirPlay library go/no-go and pairing storage shape  
- [glossary.md](glossary.md) — user-facing vs code terms  
- [taxonomy.md](taxonomy.md) — product domains and spec index  
- `specs/**/contracts/*` — normative log formats, settings fragments, benchmarks  