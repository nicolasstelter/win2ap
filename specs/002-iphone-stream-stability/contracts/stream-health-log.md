# Contract: Stream health log lines

**Consumers**: Tray UI (subset), `%LOCALAPPDATA%\win2ap\stream.log`, QA benchmark scoring

**Implementation**: `crates/win2ap-core` (`health.rs`, `sender.rs`, `session.rs`)

## Format

Health lines are written to **stream.log** (and forwarded to the tray when applicable):

```text
[health] episode=<kind> detail=<free-text>
```

- `kind` is one of: `pcm_backpressure`, `pcm_underrun`, `pcm_drop`, `capture_starvation`, `stash_backlog`, `rtp_backpressure`, `recovered`, `disconnect`, `reconnecting`, `give_up`, `stability_tier`, `rtsp_retry`, `tv_pause`, `tv_play`, `stream_pulse` (diagnostic)
- `detail` MUST be plain ASCII; no JSON blobs required
- Log lines MAY be prefixed with `[HH:mm:ss]` timestamps

## Triggers (Rust sender)

| kind | When |
|------|------|
| `pcm_backpressure` | Internal PCM stash exceeds prebuffer + 4 frames while streaming |
| `pcm_underrun` | RTP packet due but stash samples insufficient (likely audible glitch) |
| `pcm_drop` | Stash trimmed to cap (oldest samples dropped) |
| `capture_starvation` | Capture queue full or sender idle with stash below target |
| `stash_backlog` | Stash well above playout target (latency building; may sound late/skippy) |
| `rtp_backpressure` | AirPlay audio write blocks or queue is full |
| `stream_pulse` | Periodic snapshot when underruns or low stash in last 30s (`detail=stash_frames=…`) |
| `recovered` | After backpressure, stash falls below threshold; or reconnect / TV auto-resume (see detail) |
| `disconnect` | Device error / disconnected status from sender |
| `reconnecting` | Session scheduling reconnect after control link loss |
| `give_up` | Reconnect attempts exhausted; stream ends |
| `stability_tier` | Adaptive tier changed (`detail=tier=0|1|2 …`) |
| `rtsp_retry` | RTSP client retrying after `end` (`detail=end attempt=N`) |
| `tv_pause` | Receiver indicates media remote pause |
| `tv_play` | Receiver indicates play |

Detail `airplay_reconnect` on `recovered` means flush + clock resync after AirPlay reconnect.

Detail `tv_pause_auto_resume` on `recovered` means sender attempted resume after unsolicited TV pause.

## Tray visibility

`should_show_in_tray` in `health.rs` includes `[health]` lines for `recovered`, `reconnecting`, `disconnect`, `stability_tier`, `give_up`, `rtsp_retry`, and `tv_pause`. User-facing tray overrides map `rtsp_retry` → “Rejoining AirPlay control link…”, `tv_pause` → “Apple TV paused playback — resuming…”, and `recovered` + `tv_pause_auto_resume` → “Playback resumed on TV.” Backpressure lines remain log-only.

## Session summary

On session stop, append:

```text
session summary: duration=<sec>s health_pcm=<n> health_rtp=<n> health_recovered=<n> health_disconnect=<n> health_tv_pause=<n> profile=<summaryLine>
```