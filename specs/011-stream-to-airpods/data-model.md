# Data Model: Stream to AirPods

Product persistence and orchestration types only — wire pairing unchanged (HAP credentials via `adapters::cidermill`, contract shape `iopp_ap::hap::HapCredential`). See [boundaries.md](./boundaries.md).

## ReceiverClass

Classification for UX and default streaming profile. Serialized on each `SpeakerPrefs` entry.

| Value | Meaning |
|-------|---------|
| `personal` | On-ear / in-ear listening (AirPods, Beats, etc.) |
| `room` | Room-filling speaker / TV (HomePod, Apple TV, …) |
| `unknown` | Not classified; use global defaults until user overrides |

**Source of truth**:

1. User override `userReceiverClass` on speaker (wins)
2. Else heuristic from discovery `name` / `txt` at pair or refresh time
3. Default `unknown`

## SpeakerPrefs (extension)

Existing [008 room model](../008-multi-room-airplay/data-model.md) plus:

| Field | Type | Required | Notes |
|-------|------|----------|-------|
| `receiverClass` | `personal` \| `room` \| `unknown` | no (default `unknown`) | Persisted classification |
| `userReceiverClass` | same enum or null | no | When set, blocks auto re-classify on discovery refresh |

**Validation**:

- `userReceiverClass` when non-null must be a valid enum value.
- Personal + room in same multi-room start: UI gate only; no schema rejection.

**Relationships**: Same `id` = `host:port`; pairings remain in `%LOCALAPPDATA%\win2ap\pairings\` unchanged.

## PersonalListeningProfile (logical, not separate JSON object)

Not a new settings blob. Resolved at stream start:

| Input | Effect |
|-------|--------|
| Speaker `qualityPreset` / `playbackDelayMs` set | Use speaker overrides (FR-003: user choice wins) |
| Speaker class `personal` and no per-speaker preset | Default quality intent → **fidelity** (responsive) |
| Speaker class `room` or `unknown` | Existing global `streamingQualityPreset` + delay |
| CLI `--quality` / `--delay-ms` | Overrides for that run (unchanged precedence) |

Calibration (`stabilityCalibration`) remains **per PC** from 006; personal speakers do not get a separate calibration file.

## ListeningGuidance (AppSettings)

| Field | Type | Default | Notes |
|-------|------|---------|-------|
| `listeningGuidanceDismissed` | bool | false | FR-009: do not nag on every open |
| `listeningGuidanceShownAt` | ISO-8601 string or null | null | Optional analytics/support |

## State transitions

### Speaker classification

```text
discovered → heuristic class → persisted on speakers[] row
user sets userReceiverClass → frozen until cleared
discovery refresh → update receiverClass only if userReceiverClass is null
```

### Stream start (single personal)

```text
select personal speaker → profile_for_speaker (fidelity default) → StreamSession / capture_hub
```

### Stream start (multi-speaker with personal)

```text
selected speakers include personal AND room → confirm (FR-008) → on accept → hub
```

## Discovery view model (ephemeral)

Tray/CLI list item:

| Field | Source |
|-------|--------|
| `displayName` | `RaopReceiver::name` |
| `host`, `port` | discovery |
| `receiverClass` | heuristic + merged speaker prefs |
| `badge` | “Personal” / “Room” / none for unknown |
| `available` | mDNS resolved recently; gray out stale (edge case) |