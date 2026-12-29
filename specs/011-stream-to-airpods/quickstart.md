# Quickstart: Stream to AirPods

Proves [spec.md](./spec.md) acceptance paths without implementation detail.

## Prerequisites

- **iopp** repo at `../../coding/iopp` (see [README.md](../../README.md)) — required for `iopp_ap` path dependency in CI and local builds
- Built or installed `win2ap` (`cargo build --release -p win2ap` or setup.exe)
- Home LAN; PC Wi‑Fi profile **Private**
- **Path A**: AirPods (or relay) visible in `win2ap discover`
- **Path B** (guidance only): AirPods paired to PC via Bluetooth only

## Path A — AirPlay-visible personal receiver

1. `win2ap discover` — note a target whose name includes **AirPods** or **Beats** (or use Apple TV/HomePod relay per [listening-guidance.md](./contracts/listening-guidance.md)).
2. Tray → **Stream to…** → confirm **Personal** badge if shown → start stream.
3. Enter PIN on first pair if prompted; play 20 minutes mixed audio (browser + local player).
4. **Expect**: continuous audio in headphones; `[health]` lines in `%LOCALAPPDATA%\win2ap\stream.log` comparable to streaming to Apple TV on same PC.
5. Stop stream; left-click tray start again → **Expect**: resumes same target without re-pair (FR-006).
6. Settings → verify room row has `receiverClass` personal (or user override).

### Profile check (FR-003)

1. Clear per-room quality override for the AirPods room.
2. Start stream — **Expect**: log/profile summary shows **fidelity** (or equivalent responsive intent) rather than balanced default for a **room**-class TV.

## Path B — Bluetooth-only (guidance)

1. Pair AirPods to Windows via Bluetooth; ensure they do **not** appear in `win2ap discover`.
2. Open **Stream to…** or Settings → **Personal listening** help.
3. **Expect**: copy from [listening-guidance.md](./contracts/listening-guidance.md) within one screen; **Got it** dismisses and does not reappear on every tray click.
4. Moderated check: user can explain that win2ap needs an AirPlay target, not BT alone (SC-003).

## Path C — Switch TV ↔ AirPods (FR-005 / SC-004)

1. Pair both Apple TV and AirPods-visible target.
2. Alternate start/stop 10 times, switching target in **Stream to…**.
3. **Expect**: ≥ 9 successes; median start under ~8 s (informal stopwatch).

## Path D — Multi-room + personal (FR-008)

1. Enable two rooms: one **personal**, one **room**.
2. Start multi-room stream.
3. **Expect**: confirm dialog per [personal-listening-limits.md](./contracts/personal-listening-limits.md) before audio starts.

## Regression

- Single Apple TV stream with default **balanced** unchanged when `receiverClass` is `room` or `unknown`.
- Multi-room-only room speakers: no personal confirm dialog.