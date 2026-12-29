# Multi-room stream health log

**Feature**: `008-multi-room-airplay`  
**Extends**: [006 stream-health-log](../../006-iphone-like-auto-stream/contracts/stream-health-log.md)

## Room tagging

When more than one room may be active, each `[health]` line MUST include:

```text
[health] room=<displayName or id> episode=<kind> detail=<...>
```

`room=` MUST be stable for the session (prefer `id` in logs if display name duplicates).

## Coordinator events (no room tag)

| episode | When |
|---------|------|
| `capture_hub_start` | Shared capture opened |
| `capture_hub_stop` | Last room ended; capture released |
| `multi_room_all_failed` | FR-011 all-down → idle |

## Per-room episodes

All episode kinds from 006 may appear with a `room=` prefix. Additional kinds:

| episode | Meaning |
|---------|---------|
| `room_join` | Room added mid-session |
| `room_leave` | User disabled room or TEARDOWN complete |
| `room_reconnect_scheduled` | Backoff before retry (`detail=attempt N delay_ms=...`) |
| `room_gave_up` | Reconnect budget exhausted |

Tray-visible subset: inherit 006 `should_show_in_tray` per room; prefix tray message with room name when multiple active.

## Session summary

On multi-room stop, log either:

- One line per room: `session summary room=<id> ...`, or
- One aggregate line with `rooms=N` and worst-case metrics.

Must include per-room `health_*` counters when available.