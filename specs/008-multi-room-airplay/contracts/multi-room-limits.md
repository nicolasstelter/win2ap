# Multi-room user-visible limits (copy contract)

**Feature**: `008-multi-room-airplay`  
**Audience**: Install doc, Settings → Streaming, tray first-run hint.

## Required disclosure (FR-007)

Short form (tray tooltip or settings one-liner):

> Playing to multiple speakers at once may be slightly out of sync between rooms. Apple stereo pairs and whole-home synced groups are not recreated by win2ap.

Long form (settings help):

> Each speaker uses its own connection and timing. You may hear an echo or delay between rooms. For matched stereo, use a **stereo pair** in the Apple Home app and stream to that pair as **one** speaker. win2ap does not guarantee sample-accurate multi-room sync in this version.

## Supported scope

- AirPlay 2 receivers on the same LAN as the PC.
- Up to **8** rooms at once (default cap; may be lower if the PC struggles).
- Same capture limitations as single-room (DRM, exclusive mode).

## Not in v1

- Sample-locked multi-room playback.
- Automatic formation of Apple stereo pairs from separate room toggles.
- Reconnect on CLI one-shot `stream` after give-up (manual re-run required — matches Zephon CLI limitation unless product chooses otherwise in implement).