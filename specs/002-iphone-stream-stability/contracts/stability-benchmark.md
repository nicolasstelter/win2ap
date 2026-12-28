# Contract: iPhone vs win2ap stability benchmark

**Purpose**: Repeatable acceptance for SC-001–SC-003 (comparative listening + metrics).

## Reference environment (record in test notes)

- Apple TV or HomePod (AirPlay 2), firmware noted
- Windows PC running published `win2ap.exe` (single Rust binary; no Node / no capture helper)
- Same Wi‑Fi AP and band for phone and PC; ~3 m from AP unless testing weak signal
- iPhone on same LAN, native AirPlay (Music app or Control Center)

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
3. For win2ap: tray **Stream to…** 10×; record seconds until balloon “Streaming…”.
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

Count `[health]` episodes in `stream.log` per session; optional spreadsheet columns: `trial_id`, `dropouts_audible`, `time_to_audible_s`, `health_rtp`, `health_pcm`.