# Contract: Stream health log lines

**Feature**: `006-iphone-like-auto-stream` (same contract as `002` — Rust implementation)  
**Consumers**: Tray UI (subset), `%LOCALAPPDATA%\win2ap\stream.log`, QA benchmark scoring

**Implementation**: `crates/win2ap-core` (`health.rs`, `sender.rs`, `session.rs`)

## Format

Health lines are written to **stream.log** (and forwarded to the tray when applicable):

```text
[health] episode=<kind> detail=<free-text>
```

- `kind` is one of: `pcm_backpressure`, `pcm_underrun`, `pcm_drop`, `capture_starvation`, `stash_backlog`, `rtp_backpressure`, `recovered`, `disconnect`, `reconnecting`, `give_up`, `stability_tier`, `rtsp_retry`, `tv_pause`, `tv_play`, `calibration`, `stream_pulse` (diagnostic)
- `detail` MUST be plain ASCII; no JSON blobs required
- Log lines MAY be prefixed with `[HH:mm:ss]` timestamps

## Triggers (Rust sender)

| kind | When |
|------|------|
| `pcm_backpressure` | Internal PCM stash exceeds prebuffer + 4 frames while streaming |
| `pcm_underrun` | Stash low or RTP packet due below one frame; full underruns **hold stash** and send silence; `detail` may include `low stash=` or `hold stash, send silence` |
| `calibration` | WASAPI device format; playout `capture_p50_ms` / `capture_p95_ms`, `extra_prebuffer`, `jitter_margin`; or `in_session_extra_prebuffer=N reason=chronic_low_stash` when stash stays low ≥30s |
| `pcm_drop` | Stash trimmed to cap (oldest samples dropped) |
| `capture_starvation` | Capture queue full or sender idle with stash below target |
| `stash_backlog` | Stash well above playout target (latency building; may sound late/skippy) |
| `rtp_backpressure` | AirPlay audio write blocks or queue is full |
| `stream_pulse` | Every 30s while streaming (`stash_frames`, `target`, `tier`, `underruns`, `low_stash`, `capture_p95_ms`, `stash_min`) |
| `recovered` | After backpressure, stash falls below threshold; or reconnect / TV auto-resume (see detail) |
| `disconnect` | Device error / disconnected status from sender |
| `reconnecting` | Session scheduling reconnect after control link loss |
| `give_up` | Reconnect attempts exhausted; stream ends |
| `stability_tier` | Adaptive tier changed up or down (`detail=tier=0|1|2 …`) |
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
session summary: duration=<sec>s health_pcm=<n> health_pcm_underrun=<n> health_pcm_drop=<n> health_capture_starvation=<n> health_stash_backlog=<n> health_rtp=<n> health_recovered=<n> health_disconnect=<n> health_stability_tier=<n> health_tv_pause=<n> metrics_capture_p95=<ms|-> metrics_underrun_full=<n> metrics_underrun_low=<n> metrics_capture_idle=<n> metrics_stash_min=<n|-> profile=<summaryLine>
```

`stream_pulse` and `calibration` lines are diagnostic only and are **not** included in `health_*` counters. Session end updates persisted `stabilityCalibration` in user settings using **effective** playout target (base + persisted extra + jitter margin + tier), `metrics_underrun_low`, `metrics_stash_min`, and `final_tier`. Increments `recommendedExtraPrebufferFrames` when stressed; decays only on fully healthy sessions (`final_tier=0`, low underruns, stash_min near effective target). High `capture_p95_ms` with virtual cable may log `WARNING:` suggesting direct loopback or **stable** preset.