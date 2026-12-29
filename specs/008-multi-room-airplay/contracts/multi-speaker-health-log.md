# Multi-speaker stream health log

**Feature**: `008-multi-room-airplay` (multi-speaker streaming)  
**Extends**: [006 stream-health-log](../../006-iphone-like-auto-stream/contracts/stream-health-log.md)

## Output tagging

When more than one output may be active, each `[health]` line MUST include:

```text
[health] output=<displayName or id> episode=<kind> detail=<...>
```

`output=` MUST be stable for the session (prefer `id` in logs if display name duplicates). Legacy logs may use `speaker=` or `room=`; parsers should accept all three.

## Coordinator events (no output tag)

| episode | When |
|---------|------|
| `capture_hub_start` | Shared capture opened |
| `capture_hub_stop` | Last speaker ended; capture released |
| `multi_speaker_all_failed` | All outputs down → idle |

## Per-speaker episodes

All episode kinds from 006 may appear with an `output=` prefix. Additional kinds:

| episode | Meaning |
|---------|---------|
| `speaker_join` | Speaker added mid-session |
| `speaker_leave` | User disabled output or TEARDOWN complete |
| `speaker_reconnect_scheduled` | Backoff before retry (`detail=attempt N delay_ms=...`) |
| `speaker_gave_up` | Reconnect budget exhausted |

Legacy episode names (`room_*`) may appear in older logs.

Tray-visible subset: inherit 006 `should_show_in_tray` per speaker; prefix tray message with speaker name when multiple active.

## Session summary

On multi-speaker stop, log either:

- One line per output: `session summary output=<id> ...`, or
- One aggregate line with `speakers=N` and worst-case metrics.

Must include per-speaker `health_*` counters when available. Implementation today: one aggregate summary per `StreamSession::stop`.