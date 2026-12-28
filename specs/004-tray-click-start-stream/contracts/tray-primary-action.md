# Contract: Tray primary action (left-click)

## Event subscription

The tray event loop MUST drain `TrayIconEvent::receiver()` each frame (unchanged).

## Left-click start

When the application receives:

```text
TrayIconEvent::Click {
  button: MouseButton::Left,
  button_state: MouseButtonState::Up,
  ..
}
```

the handler MUST call the shared quick-start routine **unless** `StreamSession.is_active()` is true.

When `is_active()` is true, the handler MUST NOT call `stop()` and MUST NOT invoke `start_stream`.

## Receiver resolution (order)

1. If `AppSettings.last_receiver_host` is `Some`, start to `(host, last_receiver_port, last_receiver_name || host)`.
2. Else if exactly one entry in `TrayState.receivers`, start to that receiver.
3. Else do not start; update tray status and user-visible feedback per [data-model.md](../data-model.md).

## Equivalence

Quick start via left-click MUST use the same `start_stream` function as menu item under `ID_STREAM_PREFIX`, so PIN prompts, settings, and error balloons match menu-initiated streams.

## Context menu

On Windows, `TrayIconBuilder::with_menu_on_left_click(false)` MUST be set so the pop-up menu appears on **right-click** only, not on left-click. Menu construction in `build_menu` remains available with **Stream to…**, **Stop streaming**, **Settings**, **Refresh receivers**, **Exit**.

## Double-click (Windows)

If `TrayIconEvent::DoubleClick` is still handled, it MUST NOT stop an active stream. It MAY delegate to the same quick-start routine as left-click for backward compatibility.