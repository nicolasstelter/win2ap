# Network stats health log

**Feature**: `009-network-quality-surface`  
**Extends**: [006 stream-health-log](../../006-iphone-like-auto-stream/contracts/stream-health-log.md)

## Line format

```text
[health] episode=network_stats detail=rt_req_per_min=6.0 unavailable_per_min=0.0 retransmitted_per_min=6.0 over_budget_per_min=0.0 stress=normal
```

With multi-room (008):

```text
[health] output=Kitchen episode=network_stats detail=...
```

## Fields

| Field | Meaning |
|-------|---------|
| `rt_req_per_min` | Receiver retransmit requests per minute (delta / window) |
| `unavailable_per_min` | Replies not served (backlog miss) per minute |
| `retransmitted_per_min` | Packets re-sent per minute |
| `over_budget_per_min` | Replies dropped due to budget per minute |
| `stress` | `normal` \| `busy` \| `lossy` — tray hint input only |

## Tray

Tray hints use a separate line after the 5-minute cooldown gate in the sender:

```text
[health] episode=network_stats_tray detail=stress=busy
```

`tray_message_for_health` maps `network_stats_tray` (`stress=busy` / `stress=lossy`) to plain-language balloons.

`episode=network_stats` (full rates) is **log-only** for support; it does not drive the tray.

When `stress` is `busy` or `lossy`, also log one diagnostic line per sample:

```text
[health] episode=network_stats_diag detail=packets_built_per_min=… sync_per_min=… packets_requested_per_min=… displaced_per_min=… replies_queued=… control_other_per_min=… control_foreign_per_min=… skipped_per_min=…
```

Log-only; not counted in session `health_*` counters or tray.