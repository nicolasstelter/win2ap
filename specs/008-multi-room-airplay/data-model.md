# Data Model: Multi-Room AirPlay Streaming

**Feature**: `008-multi-room-airplay`  
**Date**: 2025-12-29

## Persisted: `AppSettings` extension (`settings.json`)

**Location**: `%LOCALAPPDATA%\win2ap\settings.json`  
**Serde**: camelCase JSON keys on disk.

### New top-level fields

| Field | Type | Default | Notes |
|-------|------|---------|-------|
| `rooms` | array of `RoomPrefs` | `[]` | Known receivers and per-room UI state |
| `defaultRoomIds` | string[] | `[]` | Tray quick-start targets; empty → last single receiver behavior |
| `maxConcurrentRooms` | integer | `8` | Soft cap; product may clamp lower at runtime |

### `RoomPrefs`

| Field | Type | Default | Validation |
|-------|------|---------|------------|
| `id` | string | required | Stable id: `{host}:{port}` or mDNS instance id |
| `displayName` | string | from discovery | Updated on browse |
| `selected` | bool | `false` | User wants room in next multi-start |
| `volumePercent` | integer | `50` | 0–100 |
| `qualityPreset` | string? | null | null → use global `streamingQualityPreset` |
| `playbackDelayMs` | integer? | null | null → use global delay |
| `hidden` | bool | `false` | Hide from tray list |
| `lastConnectedAt` | string? | null | Unix seconds, optional |

**Relationships**: Many `RoomPrefs` → one shared `AppSettings`; pairing credentials remain in `pairings/` keyed by host (unchanged).

## Runtime: Multi-room session

### `MultiRoomSession` (coordinator)

| State | Meaning |
|-------|---------|
| `Idle` | No capture |
| `Capturing` | Hub active, zero or more rooms playing/connecting |
| `Stopping` | Draining all rooms |

Transitions: first room start → open capture; last room stop or all failed → `Idle` (FR-011).

### `RoomSession` (per receiver)

| Field | Role |
|-------|------|
| `room_id` | Links to `RoomPrefs.id` |
| `phase` | Pairing / Streaming / Reconnecting / Failed / Stopped |
| `sender_generation` | Matches 006 worker generation pattern |
| `reconnect_attempts` | 0–3 after successful play |
| `played_sec` | Time in Streaming before disconnect |

### `CaptureHub`

| Field | Role |
|-------|------|
| `source` | `LoopbackCapture` or virtual output path |
| `room_tx` | Map room_id → bounded frame sender |
| `fanout_policy` | Drop stale frames per room to bound latency (reuse sender stale-drop logic) |

### Health episodes

Per-room prefix in log, e.g. `[health] room=Kitchen episode=...` — see [multi-room-health-log.md](./contracts/multi-room-health-log.md).

## CLI / tray view model

| Field | Source |
|-------|--------|
| `rooms[]` with online/offline | mDNS + cached `RoomPrefs` |
| `activeRoomIds` | Coordinator state |
| `syncDisclaimer` | Static copy from limits contract |

## Validation rules

- Cannot enable more than `maxConcurrentRooms` `selected` rooms without error.
- Duplicate `displayName` with different `id` → warning event, not merge.
- Removing a room from JSON does not delete `pairings/` file.

## Migration

- Existing installs: on load, if `rooms` empty and `lastReceiverHost` (or equivalent) set, seed one `RoomPrefs` with `selected: true`.