# Contract: Stream health log lines

**Consumers**: Tray UI (subset), `%LOCALAPPDATA%\win2ap\stream.log`, QA benchmark scoring

## Format

All health lines are written to **stderr** by `airplay-send.js` and copied to `stream.log` by `AirPlayStreamSession`.

```text
[health] episode=<kind> detail=<free-text>
```

- `kind` is one of: `pcm_backpressure`, `rtp_backpressure`, `recovered`, `disconnect`, `reconnecting`, `give_up`, `stability_tier`, `rtsp_retry`, `tv_pause`, `tv_play`
- `detail` MUST be plain ASCII; no JSON blobs required
- C# MAY prefix file lines with `[HH:mm:ss]` as today

## Triggers (Node)

| kind | When |
|------|------|
| `pcm_backpressure` | Stash exceeds prebuffer + 4 PCM frames while `ready` and audio started |
| `rtp_backpressure` | `airtunes.write(frame)` returns false (RTP queue full) |
| `recovered` | After backpressure, stash falls below ~2 frames; or reconnect / TV auto-resume (see detail) |
| `disconnect` | Device error / disconnected status from sender |
| `reconnecting` | RTSP session ended; sender scheduling `airtunes.add` retry |
| `give_up` | Reconnect attempts exhausted; Node exits |
| `stability_tier` | Adaptive tier changed (`detail=tier=0|1|2 …`) |
| `rtsp_retry` | Patched RTSP client retrying TCP after `end` (`detail=end attempt=N`) |
| `tv_pause` | Receiver event channel indicates media remote pause (`Tpaus`) |
| `tv_play` | Receiver event channel indicates play (`Tpbpr` / play token) |

Detail `airplay_reconnect` on `recovered` means flush + clock resync after AirPlay reconnect.

Detail `tv_pause_auto_resume` on `recovered` means sender attempted heartbeat/flush/reset after unsolicited TV pause.

## Tray visibility

C# `ShouldShowInTray` includes `[health]` lines for `recovered`, `reconnecting`, `disconnect`, `stability_tier`, `give_up`, `rtsp_retry`, and `tv_pause`. User-facing tray overrides map `rtsp_retry` → “Rejoining AirPlay control link…”, `tv_pause` → “Apple TV paused playback — resuming…”, and `recovered` + `tv_pause_auto_resume` → “Playback resumed on TV.” Backpressure lines remain log-only.

## Session summary (C#)

On `StopAsync`, append:

```text
session summary: duration=<sec>s health_pcm=<n> health_rtp=<n> health_recovered=<n> health_disconnect=<n> health_tv_pause=<n> profile=<summaryLine>
```