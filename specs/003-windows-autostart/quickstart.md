# Quickstart: Validate auto-start at sign-in

## Prerequisites

- Built tray app: `cargo build --release -p win2ap` per [README](../../../README.md)
- Run once manually before testing Run key (confirms correct `Environment.ProcessPath`)

## US1 — Enable auto-start

1. Launch win2ap (tray icon appears).
2. Right-click tray icon → check **Start with Windows**.
3. Confirm no error dialog.
4. Optional: `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v win2ap` shows your exe path.
5. Sign out and sign in (or restart).
6. **Expected**: Tray icon appears within ~2 minutes without manually starting win2ap; no streaming starts automatically.

## US2 — Disable auto-start

1. With auto-start on, uncheck **Start with Windows**.
2. Sign out and sign in.
3. **Expected**: win2ap tray icon absent until you start the app manually; other settings (last receiver, quality) unchanged when you do launch.

## US3 — Effective UI state

1. Enable via win2ap; confirm checkbox checked.
2. Remove `win2ap` from Windows Settings → Apps → Startup (or delete Run value).
3. Reopen tray menu.
4. **Expected**: **Start with Windows** appears unchecked even if `%LOCALAPPDATA%\win2ap\settings.json` still has `"startWithWindows": true`.

## FR-009 — Single instance

1. Start win2ap manually (tray visible).
2. Run the same executable again (double-click or `start win2ap.exe`).
3. **Expected**: Second process exits immediately; only one tray icon.

## Failure — locked registry

On a policy-locked PC (if available), enabling should show an error and leave the menu unchecked.