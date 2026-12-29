# Data Model: Multi-speaker AirPlay streaming

**Feature**: `008-multi-room-airplay` (multi-speaker)  
**Date**: 2025-12-29

## Persisted: `AppSettings` extension (`settings.json`)

**Location**: `%LOCALAPPDATA%\win2ap\settings.json`  
**Serde**: camelCase JSON keys on disk. Legacy keys `rooms`, `maxConcurrentRooms` deserialize into the speaker fields.

### New top-level fields

| Field | Type | Default | Notes |
|-------|------|---------|-------|
| `speakers` | array of `SpeakerPrefs` | `[]` | Known outputs and per-speaker UI state |
| `defaultSpeakerIds` | string[] | `[]` | Tray quick-start targets; empty → last single receiver behavior |
| `maxConcurrentSpeakers` | integer | `8` | Soft cap; product may clamp lower at runtime |

### `SpeakerPrefs`

| Field | Type | Default | Validation |
|-------|------|---------|------------|
| `id` | string | required | Stable id: `{host}:{port}` or mDNS instance id |
| `displayName` | string | from discovery | Updated on browse |
| `selected` | bool | `false` | User wants speaker in next multi-start |
| `volumePercent` | integer | `50` | 0–100 |
| `qualityPreset` | string? | null | null → use global `streamingQualityPreset` |
| `playbackDelayMs` | integer? | null | null → use global delay |
| `hidden` | bool | `false` | Hide from tray list |
| `lastConnectedAt` | string? | null | Unix seconds, optional |

**Relationships**: Many `SpeakerPrefs` → one shared `AppSettings`; pairing credentials remain in `pairings/` keyed by host (unchanged).

## Runtime: Multi-speaker session

### `StreamSession` (coordinator)

| State | Meaning |
|-------|---------|
| `Idle` | No capture |
| `Streaming` | Hub active, zero or more speakers playing/connecting |
| `Stopping` | Draining all speakers |

Transitions: first speaker start → open capture; last speaker stop or all failed → `Idle` (FR-011).

### Per-speaker worker

| Field | Role |
|-------|------|
| `speaker_id` | Links to `SpeakerPrefs.id` |
| `phase` | Pairing / Streaming / Reconnecting / Failed / Stopped |
| `sender_generation` | Matches 006 worker generation pattern |
| `reconnect_attempts` | 0–3 after successful play |
| `played_sec` | Time in Streaming before disconnect |

### `CaptureFanout` (`capture_hub`)

| Field | Role |
|-------|------|
| `source` | `LoopbackCapture` or virtual output path |
| `speaker_tx` | Map speaker_id → bounded frame sender |
| `fanout_policy` | Drop stale frames per speaker to bound latency (reuse sender stale-drop logic) |

### Health episodes

Per-speaker prefix in log, e.g. `[health] speaker=Kitchen episode=...` — see [multi-speaker-health-log.md](./contracts/multi-speaker-health-log.md).

## CLI / tray view model

| Field | Source |
|-------|--------|
| `speakers[]` with online/offline | mDNS + cached `SpeakerPrefs` |
| `activeSpeakerIds` | Coordinator state |
| `syncDisclaimer` | Static copy from limits contract |

## Validation rules

- Cannot enable more than `maxConcurrentSpeakers` `selected` speakers without error.
- Duplicate `displayName` with different `id` → warning event, not merge.
- Removing a speaker from JSON does not delete `pairings/` file.

## Migration

- Existing installs: on load, if `speakers` empty and `lastReceiverHost` (or equivalent) set, seed one `SpeakerPrefs` with `selected: true`. Legacy `rooms[]` JSON is accepted on deserialize.