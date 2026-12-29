# Network stats health log

**Feature**: `009-network-quality-surface`  
**Extends**: [006 stream-health-log](../../006-iphone-like-auto-stream/contracts/stream-health-log.md)

## Line format

```text
[health] episode=network_stats detail=rt_req_per_min=6.0 unavailable_per_min=0.0 retransmitted_per_min=6.0 over_budget_per_min=0.0 stress=normal
```

With multi-room (008):

```text
[health] room=Kitchen episode=network_stats detail=...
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

`tray_message_for_health` maps:

- `stress=busy` → busy Wi‑Fi hint (cooldown in sender)
- `stress=lossy` → glitch-risk hint

`should_show_in_tray`: include `episode=network_stats` only when `stress=busy` or `stress=lossy`.