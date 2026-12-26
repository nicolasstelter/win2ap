# Data Model: Streaming Quality and Delay Settings

## Overview

Streaming preferences extend the existing per-user JSON settings file at `%LOCALAPPDATA%\win2ap\settings.json` (`AppSettings`). A separate **resolved profile** is computed when a stream starts and is not persisted (except in logs).

## Entities

### StreamingPreferences (persisted)

Stored as new properties on `AppSettings` (same JSON file as receiver/mute preferences).

| Field | Type | Default | Validation |
|-------|------|---------|------------|
| `StreamingQualityPreset` | string enum | `"balanced"` | One of: `balanced`, `fidelity`, `stable` |
| `PlaybackDelayMs` | int | `80` | 30–500 inclusive |

**Serialization**: camelCase JSON property names to match existing `AppSettings` style (e.g. `streamingQualityPreset`, `playbackDelayMs`).

**Migration**: Missing keys deserialize as defaults (FR-009).

### QualityPreset (catalog, static)

Not persisted; compile-time / resource table in the app.

| Id | DisplayName | ShortHelp |
|----|-------------|-----------|
| `balanced` | Balanced | Good default for most home networks. |
| `fidelity` | Responsive | Less buffering; best on a strong Wi‑Fi signal. |
| `stable` | Smooth | Extra buffering; fewer dropouts on busy Wi‑Fi. |

### EffectiveStreamProfile (transient, per session)

Built by `StreamingProfileResolver` when `AirPlayStreamSession.StartAsync` runs.

| Field | Type | Source |
|-------|------|--------|
| `QualityPreset` | string | Resolved preset id |
| `PlaybackDelayMs` | int | Resolved delay |
| `LatencyFrames` | int | `round(PlaybackDelayMs × 44100 / 1000)` |
| `PrebufferFrames` | int | From preset table |
| `RtpBufferPackets` | int | From preset table + delay |
| `OverrideSource` | string | `cli` \| `environment` \| `settings` \| `default` (for logging) |

### NodeChildEnvironment (derived)

Key-value pairs copied onto the Node process environment (and optionally logged).

| Variable | Example |
|----------|---------|
| `WIN2AP_LATENCY_MS` | `80` |
| `WIN2AP_LATENCY_FRAMES` | `3528` |
| `WIN2AP_PREBUFFER_FRAMES` | `1` |
| `WIN2AP_RTP_BUFFER_PACKETS` | `12` (new; read by `airplay-send.js`) |

## Relationships

```text
AppSettings (1) ──contains──> StreamingPreferences fields
StreamingProfileResolver ──reads──> AppSettings + CLI args + Environment
EffectiveStreamProfile ──applies-to──> AirPlayStreamSession (Node + Capture processes)
```

## State transitions

### User edits settings (tray dialog)

```text
[Idle or Streaming] --open dialog--> [Editing]
[Editing] --Save valid--> [Persisted] --(if streaming)--> notify restart required
[Editing] --Cancel--> no change
```

### Stream session

```text
[Idle] --StartAsync--> resolve EffectiveStreamProfile --> spawn Node with env --> [Streaming]
[Streaming] --Stop--> [Idle] (next start picks up new saved prefs)
```

## Invariants

- `LatencyFrames` must be > 0 and consistent with `PlaybackDelayMs` at 44100 Hz unless environment override supplies both ms and frames explicitly (advanced users).
- Preset id unknown in JSON falls back to `balanced` and logs a warning once.
- Invalid `PlaybackDelayMs` on load clamps to default 80 and does not corrupt file on next save unless user opens settings.