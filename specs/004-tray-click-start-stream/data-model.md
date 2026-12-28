# Data Model: Tray Left-Click Start Streaming

No new persistence. Behavior is defined over existing runtime and settings fields.

## Entities

### Tray primary action (runtime)

| Aspect | Detail |
|--------|--------|
| Trigger | `TrayIconEvent::Click`, `button = Left`, `button_state = Up` |
| Precondition | `StreamSession.is_active()` is false (`Idle` or `Error`, not `Pairing`/`Streaming`/`Stopping`) |
| Effect | Resolve target receiver → call existing stream start path |
| On active session | No operation (no stop, no second stream) |

### Remembered receiver (`AppSettings`)

| Field | Role |
|-------|------|
| `last_receiver_host` | Optional; primary default for quick start |
| `last_receiver_port` | Used with host when starting |
| `last_receiver_name` | Display name; fallback to host |

Updated when any stream starts successfully (existing `start_stream` behavior).

### Discovered receiver (`Vec<RaopReceiver>` in `TrayState`)

In-memory list from last `discover_receivers` / Refresh. Used when no remembered host: start only if `len() == 1`.

### Streaming session (`StreamSession`)

| Phase | Left-click behavior |
|-------|---------------------|
| `Idle` / `Error` | May start |
| `Pairing` / `Streaming` | Ignored |
| `Stopping` | Ignored (treated as active path via `is_active` where applicable) |

## Selection algorithm (FR-002)

```
if session.is_active(): return NoOpActive
if status indicates scanning: return Feedback(scanning)
if last_receiver_host is Some:
    start_stream(host, port, name from settings)
else if receivers.len() == 1:
    start_stream(sole receiver)
else if receivers.is_empty():
    return Feedback(no receivers)
else:
    return Feedback(pick from Stream to…)
```

## State transitions (tray `status` string)

| Event | Typical status |
|-------|----------------|
| User left-click, starting | `Connecting to {name}…` (existing) |
| No receivers | `No AirPlay receivers found — try Refresh` + balloon |
| Multiple, no last | `Choose a receiver from Stream to…` + balloon |
| Scanning | `Scanning for receivers… — try again in a moment` + optional balloon |