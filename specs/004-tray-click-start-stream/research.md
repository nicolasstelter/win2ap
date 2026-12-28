# Research: Tray Left-Click Start Streaming

## Decision: Use `TrayIconEvent::Click` with left button on release

**Rationale**: `tray-icon` 0.19 exposes `Click { button, button_state, .. }` on all platforms. Windows also emits `DoubleClick`, which the app already used for a start/stop toggle. The spec requires **left single-click** to start when idle; matching `MouseButton::Left` + `MouseButtonState::Up` avoids firing on mouse-down and aligns with typical tray UX.

**Alternatives considered**:

- **Keep only `DoubleClick`**: Rejected — contradicts spec ("left click" / one click).
- **Replace menu start with left-click only**: Rejected — spec FR-007 preserves **Stream to…** and right-click menu.

## Decision: Share one `quick_start_stream` helper with prior double-click selection logic

**Rationale**: Existing `double_click` already implements remembered receiver → sole receiver → implicit no-op when ambiguous. Extracting this into a named function keeps menu `start_stream` calls and tray primary action consistent and satisfies FR-002/FR-003.

**Alternatives considered**:

- **Duplicate logic in click handler**: Rejected — drift risk vs menu path.

## Decision: Left-click is start-only; remove double-click stop toggle

**Rationale**: Spec FR-005 and US3 require that left-click while streaming does not stop; the old double-click **stopped** when active. New behavior: active/connecting → return immediately. `DoubleClick` can delegate to the same start-only helper (so legacy double-click does not stop) or be dropped — both are acceptable; delegating avoids surprising users who still double-click out of habit without reintroducing stop.

**Alternatives considered**:

- **Double-click still toggles**: Rejected — conflicts with making single left-click the canonical start and with "no stop on primary click."

## Decision: Feedback via existing `status` + `balloon` (tracing)

**Rationale**: Tray already updates disabled status menu line and tooltip from `state.status`; `balloon` logs via `tracing` today (same as connection errors). No new notification API required for FR-004.

**Alternatives considered**:

- **Win32 shell notification**: Out of scope; no existing wired balloon UI in Rust tray path.

## Decision: "Scanning" detected via status text prefix

**Rationale**: `refresh_receivers` sets `state.status` to `"Scanning for receivers…"` synchronously before MDNS completes. Left-click during that string shows "still scanning" feedback without a new state field.

**Alternatives considered**:

- **`discovering: bool` flag**: Deferred — optional polish if status coupling proves fragile.