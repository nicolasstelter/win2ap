# Quickstart: Validate iPhone-parity stability

**Prerequisites**: Built `target\release\win2ap.exe` per [README](../../../README.md), VB-Cable if using virtual output, paired Apple TV/HomePod.

## 1. Confirm new defaults

1. Delete or rename `%LOCALAPPDATA%\win2ap\settings.json` (optional — tests true defaults).
2. Start tray `win2ap.exe` → **Settings…** — expect **Balanced** / **80 ms**.
3. Stream 5 min; open log → look for:

   ```text
   stream profile: quality=balanced delay=80ms
   Latency target ~80 ms (prebuffer 7 frames, rtp buffer 120 ...
   preset=balanced stability_adapt=1
   ```

   Prebuffer **7**, RTP ≥ **120** packets, and `stability_adapt=1` indicate protocol baseline + adaptive optimizer.

   Also expect `Stability calibration: extra_prebuffer_frames=N (persisted)` and early:

   ```text
   [health] episode=calibration detail=rate=48000 channels=2 sample_type=float period_default_us=...
   ```

## 2. Health logging

During stream, open `%LOCALAPPDATA%\win2ap\stream.log`. Under load you may see:

```text
[health] episode=pcm_backpressure detail=...
[health] episode=pcm_underrun detail=need 704 samples have 0 — hold stash, send silence
[health] episode=calibration detail=capture_p50_ms=8.0 capture_p95_ms=9.2 extra_prebuffer=1 jitter_margin=0
[health] episode=capture_starvation detail=...
[health] episode=stability_tier detail=tier=1 reason=adaptive
[health] episode=recovered detail=airplay_reconnect
[health] episode=stream_pulse detail=stash_frames=11 target=7 tier=0 underruns=0 low_stash=0 capture_p95_ms=8.1 stash_min=7
```

Episode reference: [stream-health-log.md](./contracts/stream-health-log.md).

On stop:

```text
session summary: duration=...s health_pcm=... metrics_capture_p95=8.2 metrics_underrun_full=0 metrics_stash_min=7 ... profile=...
```

## 3. Comparative smoke test (15 min)

Follow [stability-benchmark.md](./contracts/stability-benchmark.md) Procedure A abbreviated (15 min each side). Pass = win2ap glitches not worse than iPhone.

## 4. CLI

```powershell
.\target\release\win2ap.exe stream --pick
```

Same profile lines in `stream.log`; fidelity preset should show `prebuffer 1` for comparison.

## 5. Failure cues

| Symptom | Action |
|---------|--------|
| Tray balloon “Stream interrupted” | Stop → Start; try **Smooth** preset |
| Many `rtp_backpressure` in log | Increase delay slightly or use Smooth |
| Rising `metrics_underrun_full` or `health_pcm_underrun` | Try **Smooth**, direct loopback vs VB-Cable; check `episode=calibration` rate/device |
| `capture_p95_ms` often » 10 | Wrong capture device or heavy resampling; fix Windows output routing |
| No audio after 10 s | Check `stream profile:` line in log; confirm pairing and LAN |