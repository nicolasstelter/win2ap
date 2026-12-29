# Quickstart: Validate iPhone-like auto-streaming

**Feature**: `006-iphone-like-auto-stream`  
**Prerequisites**: Built `target\release\win2ap.exe` per [README](../../../README.md), paired Apple TV/HomePod, optional VB-Cable.

## 1. Defaults + invisible calibration

1. Optional fresh profile: rename `%LOCALAPPDATA%\win2ap\settings.json`.
2. Start `win2ap.exe` → open streaming settings — expect **Balanced** and **80 ms** delay (optional controls; not required for parity testing).
3. Stream 5+ minutes; open `%LOCALAPPDATA%\win2ap\stream.log`:

   ```text
   stream profile: quality=balanced delay=80ms prebuffer=7 rtp>=120 stability_adapt=1 ...
   Stability calibration: extra_prebuffer_frames=N (persisted)
   [health] episode=calibration detail=rate=... 
   ```

4. Stop stream; reopen `settings.json` — `stabilityCalibration` may update (`recommendedExtraPrebufferFrames`, `captureIntervalP95Ms`, `updatedAt`).
5. Start a **second** stream without changing settings — `N` should reflect learned value from step 4.

Data model: [data-model.md](./data-model.md). Settings shape: [contracts/settings-schema.json](./contracts/settings-schema.json).

## 2. Health logging (diagnostic)

During stream, expect pulses and stress lines as needed:

```text
[health] episode=stream_pulse detail=stash_frames=... target=... tier=... emit_fps=... class=healthy
[health] episode=diagnosis detail=class=capture_stall ...
[health] episode=stability_tier detail=tier=1 reason=adaptive
[health] episode=calibration detail=capture_p50_ms=... capture_p95_ms=... extra_prebuffer=... jitter_margin=...
[health] episode=recovered detail=airplay_reconnect
[health] episode=recovered detail=capture_famine_hold_released
```

Full contract: [contracts/stream-health-log.md](./contracts/stream-health-log.md).

On stop:

```text
session summary: duration=...s health_pcm_underrun=... metrics_capture_p95=... metrics_stash_min=... profile=stream profile: ...
```

## 3. Comparative smoke (15 min)

Run [stability-benchmark.md](./contracts/stability-benchmark.md) Procedure A abbreviated (15 min iPhone vs win2ap, defaults only). **Pass** = win2ap glitches not worse than iPhone.

## 4. Calibration learning smoke (Procedure E light)

Three 10–15 min sessions on the same PC over two days (or after one mild congestion event). Do not change delay/quality. Compare dropout counts session 1 vs 3; confirm `recommendedExtraPrebufferFrames` moves only when sessions were stressed.

## 5. CLI parity

```powershell
.\target\release\win2ap.exe stream <host> --delay-ms 120 --quality stable
```

Log must show `delay=cli` / `quality=cli` in profile summary. Omit flags to use saved settings + calibration.

## 6. Adaptation signals (VB-Cable)

On `stream_pulse` lines, confirm the control loop is reacting:

- **`low_stash`** climbing with **`tier=0`** for minutes **and** `emit_fps` near 125 → should see **`tier`** rise to 1+ and/or **`machine_extra`** increase after ~30–90s (also check `in_session_extra_prebuffer` calibration lines).
- **`class=capture_stall`** or **`capture_trickle`** → expect playout hold, then `recovered` (`capture_famine_hold_released` or `capture_thread_restart`). Extra prebuffer should **not** climb for this class.
- **`capture_p95_ms`** often above 11 → expect **`jitter_margin`** &gt; 0 after the first minute; if not, file a bug.
- After fixes, **`low_stash`** per 30s window should trend down once **`effective_prebuffer`** rises.

Optional A/B: switch Settings to **direct loopback**; if distortions disappear, cable jitter is the main stressor (adaptation should still catch up on VB-Cable).

## 7. Failure cues

| Symptom | Action |
|---------|--------|
| Tray “Stream interrupted” / disconnect health | Stop → Start; receiver wake; check LAN |
| Many `rtp_backpressure` | Congested Wi‑Fi; tier should rise; try **stable** preset if manual override needed |
| Rising `metrics_underrun_full` | Read `episode=diagnosis` `class=`; stall/trickle is capture, not buffer depth |
| `class=capture_stall` for >5 s | Capture restart then AirPlay reconnect; if it repeats, try direct loopback vs VB-Cable |
| `capture_p95_ms` often » 10 | Fix Windows output routing or reduce virtual cable chain |
| No audio after 10 s | Pairing, firewall, or receiver sleep |
| `stability_adapt=0` on balanced | Wrong preset file or fidelity selected |

## 8. Optional controls check (SC-006)

Time-boxed: find delay + quality in tray settings in under 2 minutes; change delay, restart stream, confirm perceived timing shift. Invalid delay (e.g. 10 ms) must be rejected in UI or on save per FR-012.