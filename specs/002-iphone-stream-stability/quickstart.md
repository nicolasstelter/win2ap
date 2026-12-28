# Quickstart: Validate iPhone-parity stability

**Prerequisites**: Built `target\release\win2ap.exe` per [README](../../../README.md), VB-Cable if using virtual output, paired Apple TV/HomePod.

## 1. Confirm new defaults

1. Delete or rename `%LOCALAPPDATA%\win2ap\settings.json` (optional — tests true defaults).
2. Start tray `win2ap.exe` → **Streaming quality…** — expect **Balanced** / **80 ms**.
3. Stream 5 min; open log → look for:

   ```text
   stream profile: quality=balanced delay=80ms
   Latency target ~80 ms (prebuffer 6 frames, rtp buffer 120 ...
   preset=balanced stability_adapt=1
   ```

   Prebuffer **6**, RTP ≥ **120** packets, and `stability_adapt=1` indicate protocol baseline + adaptive optimizer.

## 2. Health logging

During stream, open `%LOCALAPPDATA%\win2ap\stream.log`. Under load you may see:

```text
[health] episode=pcm_backpressure detail=...
[health] episode=stability_tier detail=tier=1 reason=adaptive
[health] episode=recovered detail=airplay_reconnect
```

On stop:

```text
session summary: duration=...s health_pcm=... health_rtp=... ...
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
| No audio after 10 s | Check PCM_READY in log; rebuild publish |