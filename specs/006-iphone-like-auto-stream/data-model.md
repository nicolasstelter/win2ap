# Data Model: iPhone-Like Auto-Streaming

**Feature**: `006-iphone-like-auto-stream`  
**Date**: 2025-12-29

## Persisted: `AppSettings` (`settings.json`)

**Location**: `%LOCALAPPDATA%\win2ap\settings.json`  
**Serde**: camelCase JSON keys on disk.

| Field | Type | Default | Notes |
|-------|------|---------|-------|
| `streamingQualityPreset` | string enum | `balanced` | `balanced` \| `fidelity` \| `stable` |
| `playbackDelayMs` | integer | `80` | Clamped 30–500 on normalize |
| `stabilityCalibration` | object | see below | **Calibration profile** — invisible to casual users |
| (existing) | … | … | Receiver, mute, virtual output, autostart, etc. |

### `stabilityCalibration` (Calibration profile)

| Field | Type | Default | Validation |
|-------|------|---------|------------|
| `schemaVersion` | uint | `1` | Forward-compatible migrations |
| `recommendedExtraPrebufferFrames` | int | `0` | Clamped 0..preset max on load and after session |
| `lastTier` | uint 0–2 | `0` | Diagnostic from last session |
| `lastSessionHealthy` | bool | `true` | Diagnostic |
| `captureIntervalP95Ms` | float? | null | Learned capture pacing hint |
| `updatedAt` | string? | null | Unix seconds, optional |

**Relationships**: One Windows user profile → one `AppSettings` → one evolving `stabilityCalibration`. User-chosen preset caps `recommendedExtraPrebufferFrames`.

## Session runtime (not persisted)

### EffectiveStreamProfile

Resolved at stream start from settings + optional CLI overrides.

| Field | Role |
|-------|------|
| `qualityPreset` | Quality intent |
| `playbackDelayMs` | Receiver scheduling lead |
| `prebufferFrames`, `rtpBufferPackets` | Baseline buffers |
| `stabilityAdapt` | Enables in-session tiering (false for fidelity) |
| `delaySource`, `qualitySource` | `cli` \| `settings` \| `default` |

### Session adaptation state

Held in `StabilityController` for the active stream only.

| State | Meaning |
|-------|---------|
| `tier` 0–2 | Current adaptive cushion level |
| `adapt_enabled` | Mirrors `stabilityAdapt` |
| Window counters | Stress classification (~60 s windows) |

Transitions: stress → tier up (+2/+4 stash target); calm ~3 min → tier down.

### Stream health episode

Emitted during stream; appended to `stream.log`.

| Field | Notes |
|-------|-------|
| `kind` | See [stream-health-log.md](./contracts/stream-health-log.md) |
| `detail` | Plain text metrics / reasons |
| `timestamp` | Log line prefix |

**Validation**: Lines MUST match health contract format.

### Session stability summary

Logged once on stop:

| Field | Example |
|-------|---------|
| `duration_sec` | Elapsed streaming |
| `health_*` | Per-episode counters |
| `metrics_*` | capture_p95, underruns, stash_min |
| `profile` | EffectiveStreamProfile summary line |

**Side effect**: Updates `stabilityCalibration` from final metrics and tier.

## Reference environment

Documentation-only (benchmark contract): receiver model, Wi‑Fi, test media, capture path profile.

## Entity relationships

```text
AppSettings
├── streamingQualityPreset ──► EffectiveStreamProfile (each session)
├── playbackDelayMs ─────────► EffectiveStreamProfile
└── stabilityCalibration ────► seeds extra prebuffer at session start
                                      │
                                      ▼
                            StabilityController (in-session tier)
                                      │
                    ┌─────────────────┴─────────────────┐
                    ▼                                   ▼
            Stream health episodes              session summary
            (stream.log)                        → apply_session_result
```

## State transitions (calibration)

1. **Stream start**: Load `recommendedExtraPrebufferFrames`; clamp to preset max; log calibration line.
2. **During stream**: Tier may rise/fall; optional `episode=calibration` for playout metrics.
3. **Stream stop**: Compute effective target stash; `apply_session_result` increment/decrement extra; `save()` settings if changed.