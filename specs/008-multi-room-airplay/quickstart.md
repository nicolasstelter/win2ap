# Quickstart: Multi-Room Streaming (QA)

**Feature**: `008-multi-room-airplay`  
**Prerequisites**: Two+ AirPlay 2 receivers on LAN, win2ap build with multi-room, pair each receiver once.

## A. Two-room happy path (10 min)

1. Open tray → **Stream to…** → enable **Room A** and **Room B** → **Play** (or CLI equivalent when implemented).
2. Play mixed content (music + YouTube clip).
3. **Pass**: Both audible within 10 s; content matches PC; no duplicate capture glitches on PC speakers (per mute settings).

## B. Failure isolation

1. While streaming, power off or unplug **Room B** network.
2. **Pass**: Room A keeps playing within 5 s of detected failure; tray shows B failed/reconnecting.
3. Restore B; **Pass**: User can retry B without restarting A (or bounded auto-reconnect succeeds).

## C. Single-room regression

1. Select only **Room A**; left-click tray start.
2. **Pass**: Same steps and timing as pre-008 single-receiver build on same LAN.

## D. Volume persistence

1. Set B volume to 20%, A to 80%; stop all.
2. Restart app; start A+B again.
3. **Pass**: Relative volumes restored (subject to receiver reporting).

## E. Sync honesty (manual)

1. Play sharp click track on A and B simultaneously.
2. **Pass**: Offset may be audible; **Settings/help** states rooms are not synchronized.

## F. CPU spot check (optional)

1. Stream 15 min to three rooms; note Task Manager CPU vs single-room 15 min run.
2. **Pass**: Ratio ≤ 1.5× (SC-003) on reference PC class.

## Logs

Look for `output=<name>` on `[health]` lines; session end should log per-output summaries or one multi-output summary with a breakdown. Legacy logs may use `speaker=` or `room=`.