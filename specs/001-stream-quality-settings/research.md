# Research: Streaming Quality and Delay Settings

**Feature**: `001-stream-quality-settings`  
**Date**: 2025-12-26

## R1 — How delay is controlled today

**Decision**: Expose user delay as **milliseconds** in settings; at stream start convert to the existing Node pipeline variables `WIN2AP_LATENCY_MS` and `WIN2AP_LATENCY_FRAMES` (44100 Hz stereo, 352-sample frames).

**Rationale**: Latency is already implemented via environment variables set in `AirPlayStreamSession` (hard-coded 80 ms / 4410 frames) and consumed in `scripts/airplay-send.js` and patched `@lox-audioserver/node-airplay-sender` (`audioLatency`, `latencyMin`, `resyncClock`). Frame count must stay aligned with ms: `frames = round(ms × 44100 / 1000)`.

**Alternatives considered**:

| Alternative | Why rejected |
|-------------|--------------|
| Frame-only slider in UI | Spec requires listener-meaningful ms; frames are an implementation detail. |
| Live delay change mid-stream | Spec v1 defers to next session; avoids RTP clock re-anchor complexity. |
| TuneBladePi `stream-legacy --latency-ms` only | Primary path is Node AirPlay 2 sender, not RAOP legacy session. |

## R2 — What “quality preset” can mean in this stack

**Decision**: Three presets map to **buffering aggressiveness** (prebuffer frames + minimum RTP packet buffer), not codec or bitrate. Audio remains ALAC 44.1 kHz / 16-bit stereo (fixed by AirPlay 2 path and `patch-airplay-lib.js`).

| Preset ID | User label (draft) | `WIN2AP_PREBUFFER_FRAMES` | `WIN2AP_RTP_BUFFER_PACKETS` (new) | Intent |
|-----------|-------------------|---------------------------|-----------------------------------|--------|
| `balanced` | Balanced (default) | 1 | derived from delay ms (current formula) | Same as today’s tuned low-latency default. |
| `fidelity` | Lower delay / responsive | 1 | `max(4, ceil(ms-based packets))` | Tighter playout; best on strong LAN. |
| `stable` | Smoother / weak Wi‑Fi | 4 | `max(12, 2 × ms-based packets)` | More headroom before playout and drain. |

**Rationale**: The sender has no user-facing bitrate knob; perceptual “quality” differences on a LAN come from dropouts and buffer underruns. Prebuffer and RTP ring size are already the levers in `airplay-send.js` (`PREBUFFER_FRAMES`, `PACKETS_IN_BUFFER`).

**Alternatives considered**:

| Alternative | Why rejected |
|-------------|--------------|
| Revert circular-buffer patch per preset | Requires different `node_modules` patches or runtime file edits; fragile. |
| Separate delay per preset | Spec treats delay as independent user control; presets only adjust stability margins. |
| PCM vs ALAC toggle | Breaks AirPlay 2 receivers; out of scope. |

## R3 — Configuration precedence

**Decision**: Resolve **effective profile** at session start in this order (highest wins):

1. CLI flags `--delay-ms` / `--quality` on `win2ap stream …`
2. Process environment (`WIN2AP_LATENCY_MS`, `WIN2AP_LATENCY_FRAMES`, `WIN2AP_PREBUFFER_FRAMES`, `WIN2AP_RTP_BUFFER_PACKETS`) if set when win2ap launches
3. Persisted `settings.json` fields
4. Built-in defaults (`balanced`, 80 ms)

**Rationale**: Matches spec edge case and preserves power-user README workflows without breaking them.

## R4 — Tray UI pattern

**Decision**: Add **“Streaming quality…”** menu item opening a small modal (`Form`) with preset dropdown, delay numeric up/down (30–500 ms), Save/Cancel, and help text. While streaming, allow edit but show banner: “Takes effect after you stop and start streaming.”

**Rationale**: Consistent with existing WinForms tray (`TrayApplicationContext`, `PinPromptForm`); avoids embedding complex controls in context menu.

**Alternatives considered**:

| Alternative | Why rejected |
|-------------|--------------|
| Separate settings file | Spec requires same persistence location as existing `AppSettings`. |
| Registry | Project already uses `%LOCALAPPDATA%\win2ap\settings.json`. |

## R5 — Validation bounds

**Decision**: Allow delay **30–500 ms** inclusive; reject or clamp on save with user-visible error if outside range.

**Rationale**: Below ~30 ms risks underruns on typical Wi‑Fi; above 500 ms is unusable for most sync use cases. Default 80 ms matches current hard-coded behavior.

## R6 — Testing approach

**Decision**: No automated unit test project for WinForms in repo today; validation via **manual quickstart** (log lines, clap/sync check) plus optional small pure-C# tests for `StreamingProfileResolver` if added under a future test project.

**Rationale**: Matches existing project (integration-heavy, tray + Node). Resolver logic is the only easily unit-testable slice.