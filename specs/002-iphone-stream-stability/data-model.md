# Data Model: iPhone-Parity Streaming Stability

**Feature**: `002-iphone-stream-stability`  
**Date**: 2026-12-26

No new persisted entities. Runtime-only concepts:

## Stream health episode

Emitted during an active stream; appended to `stream.log` (and selective tray lines).

| Field | Source | Notes |
|-------|--------|-------|
| `timestamp` | Log prefix | Local time `HH:mm:ss` on file lines |
| `kind` | `episode` token | `pcm_backpressure`, `rtp_backpressure`, `recovered`, `disconnect` |
| `detail` | `detail` token | Human-readable; no internal struct dumps |
| `session_id` | C# optional | Short guid prefix on session start line |

**Validation**: Lines MUST match [stream-health-log.md](./contracts/stream-health-log.md).

## Session stability summary

Logged once when streaming stops (normal or error).

| Field | Example |
|-------|---------|
| `duration_sec` | Elapsed streaming phase |
| `health_episodes` | Count by kind |
| `profile` | From `EffectiveStreamProfile.SummaryLine` |

## Reference environment (documentation only)

Not stored in app; defined in benchmark contract: receiver model, Wi‑Fi band, test media, congestion script.

## Relationships

- One streaming session → many health episodes (0..N)
- `EffectiveStreamProfile` (from `001`) → interpreted in summary and benchmark logs