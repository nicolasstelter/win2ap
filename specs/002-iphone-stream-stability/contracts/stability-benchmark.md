# Contract: iPhone vs win2ap stability benchmark

**Purpose**: Repeatable acceptance for SC-001–SC-003 (comparative listening + metrics).

## Reference environment (record in test notes)

- Apple TV or HomePod (AirPlay 2), firmware noted
- Windows PC running published `win2ap.exe` (single Rust binary; no Node / no capture helper)
- Same Wi‑Fi AP and band for phone and PC; ~3 m from AP unless testing weak signal
- iPhone on same LAN, native AirPlay (Music app or Control Center)

## Capture path profiles (run at least one full Procedure A per profile)

1. **Direct loopback** — Settings: virtual cable off, default or explicit render device.
2. **VB-Cable** — Virtual output on; Windows default playback on CABLE Input.
3. **Congested LAN** — Same as (1) or (2) plus Procedure C download stress.

For each profile, record `[health] episode=calibration` (WASAPI `rate=`, `capture_p95_ms` in later pulses) and session `metrics_*` fields.

## Test media

- 30 min: looped lossless or high-bitrate stream (same album on iPhone and PC)
- Optional: 15 min mixed desktop audio (browser + notification sounds)

## Procedure A — Dropout comparison (30 min)

1. Pair both devices to receiver if needed.
2. Stream from **iPhone** 30 min; note audible dropouts (count + approximate time).
3. Stream from **win2ap** defaults (balanced / 80 ms delay) 30 min; count dropouts.
4. **Pass**: win2ap dropouts ≤ iPhone dropouts.

## Procedure B — Cold start (10×)

1. Stop all AirPlay.
2. For iPhone: start AirPlay 10×; record seconds until audible each time.
3. For win2ap: left-click tray icon (or **Stream to…**) 10×; record seconds until audio or tray shows streaming.
4. **Pass**: ≥ 95% win2ap starts ≤ 10 s; median within ~2 s of iPhone median.

## Procedure C — Mild congestion recovery

1. Start win2ap stream; confirm stable 2 min.
2. Start large download on another LAN device (e.g., speed test or file copy) for 60 s.
3. Stop download; observe recovery within 5 s without restarting win2ap.
4. Repeat with iPhone stream; compare recovery.
5. **Pass**: win2ap recovers in ≥ 90% trials when iPhone also recovers; `[health] episode=recovered` may appear in log.

## Procedure D — Start/stop cycles

1. Start and stop win2ap streaming 20 consecutive times.
2. On 21st start, run Procedure A for 15 min.
3. **Pass**: no worsening dropout rate vs first start of the day.

## Scoring log

Count `[health]` episodes in `stream.log` per session, or use the `session summary:` counters on stop. Optional spreadsheet columns: `trial_id`, `capture_profile` (loopback|cable|congested), `dropouts_audible`, `time_to_audible_s`, `health_pcm`, `health_pcm_underrun`, `health_capture_starvation`, `health_rtp`, `health_stability_tier`, `metrics_capture_p95`, `metrics_underrun_full`, `metrics_stash_min`, `settings_extra_prebuffer` (from `stabilityCalibration.recommendedExtraPrebufferFrames`).