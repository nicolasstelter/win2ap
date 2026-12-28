# Quickstart: Validate tray left-click start

## Prerequisites

- Release or debug binary: `cargo build --release -p win2ap`
- At least one AirPlay receiver on the LAN (or Apple TV) for happy-path tests
- win2ap running in the notification area

## US1 — Left-click start with remembered receiver

1. Start a stream once via tray menu **Stream to…** to a device, then **Stop streaming**.
2. Left-click the win2ap tray icon once.
3. **Expected**: Status/tooltip shows connecting within ~3 s; icon switches to streaming state; audio plays on receiver after PIN if required.

## US1 — Sole receiver, no history

1. Clear last receiver (delete `lastReceiverHost` from `%LOCALAPPDATA%\win2ap\settings.json` or use a fresh profile).
2. Ensure only one receiver is visible after **Refresh receivers**.
3. Left-click tray icon.
4. **Expected**: Stream starts to that device without opening the menu.

## US2 — No receivers

1. Disconnect from network or block mDNS (or refresh with none visible).
2. Left-click tray icon.
3. **Expected**: No stream; status explains no receivers; suggestion to Refresh (balloon/log message).

## US2 — Multiple receivers, no last

1. Clear `lastReceiverHost` in settings; confirm **Refresh** lists 2+ devices.
2. Left-click tray icon.
3. **Expected**: No auto-start; message to pick **Stream to…**.

## US3 — Menu regression

1. Right-click tray icon.
2. **Expected**: Status line, **Stream to…**, **Stop streaming**, **Settings**, **Refresh receivers**, **Exit** present and functional.
3. While streaming, left-click tray icon.
4. **Expected**: Stream continues.
5. **Stop streaming** from menu; left-click again.
6. **Expected**: Stream can restart.

## Build check

```powershell
cargo build -p win2ap
cargo clippy -p win2ap -- -D warnings
```

**Expected**: Success with no new warnings in `tray.rs`.