# Feature Specification: Tray Left-Click Start Streaming

**Feature Branch**: `004-tray-click-start-stream`

**Created**: 2025-12-28

**Status**: Draft

**Input**: User description: "left click on the tray icon shall start streaming"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - One-click start from the tray (Priority: P1)

A user keeps win2ap in the notification area while working on their PC. They want the fastest path to hear PC audio on their Apple TV or other AirPlay receiver: a single left click on the win2ap tray icon should begin streaming without opening a submenu or hunting for "Stream to…".

**Why this priority**: This is the requested behavior—the primary tray interaction becomes "start streaming," reducing friction for daily use.

**Independent Test**: With win2ap idle in the tray and a valid target receiver available, left-click the tray icon once and confirm audio streaming begins (tray shows active/streaming state and receiver plays audio).

**Acceptance Scenarios**:

1. **Given** win2ap is running in the tray and **not** streaming, **and** a remembered last receiver is available on the network, **When** the user left-clicks the tray icon once, **Then** win2ap starts streaming to that receiver using current saved settings (quality, mute-local, routing).
2. **Given** win2ap is not streaming, **and** there is **no** remembered receiver but exactly **one** AirPlay receiver was found on the network, **When** the user left-clicks the tray icon, **Then** win2ap starts streaming to that sole receiver.
3. **Given** left-click start was triggered, **When** pairing or connection requires a PIN, **Then** the user is prompted for the PIN in the same way as when starting from the tray menu, and streaming continues after a valid PIN is entered.

---

### User Story 2 - Clear feedback when one-click start is not possible (Priority: P2)

A user left-clicks expecting streaming to start, but no suitable target exists yet (no receivers, multiple receivers without a clear default, or scan still in progress). They need immediate, plain-language feedback—not silence or a generic error.

**Why this priority**: One-click start must fail gracefully so users do not think the app is broken.

**Independent Test**: With no remembered receiver and zero or multiple discovered receivers (per scenario), left-click the tray icon and verify status/tooltip or notification explains what to do next.

**Acceptance Scenarios**:

1. **Given** win2ap is not streaming and **no** AirPlay receivers are currently known, **When** the user left-clicks the tray icon, **Then** the product updates status (tooltip and/or tray menu status line) to indicate that no receivers were found and suggests refreshing or checking the network—streaming does not start.
2. **Given** win2ap is not streaming, **and** **multiple** receivers are available but **no** remembered last receiver, **When** the user left-clicks the tray icon, **Then** streaming does not start automatically and the user is directed (via status and/or brief notification) to choose a receiver from **Stream to…** on the tray menu.
3. **Given** a receiver scan is still in progress, **When** the user left-clicks the tray icon before results are ready, **Then** the product either waits briefly for scan completion and then applies the same start rules, or explains that discovery is in progress—without starting to a random or stale target.

---

### User Story 3 - Tray menu and other interactions unchanged (Priority: P3)

A user who prefers the context menu (right-click), explicit **Stream to…** choices, **Stop streaming**, or **Settings** should see no regression. Left-click is an additional fast path, not a replacement for the menu.

**Why this priority**: Preserves power-user flows and avoids accidental stops or settings changes from the primary click.

**Independent Test**: Right-click opens the tray menu with existing items; start/stop/settings from the menu still work after using left-click start.

**Acceptance Scenarios**:

1. **Given** win2ap is in the tray, **When** the user opens the tray context menu (standard right-click on the notification icon), **Then** all existing actions remain available (status, Stream to…, Stop, Settings, Refresh, Exit) with the same meanings as before this feature.
2. **Given** win2ap **is** streaming, **When** the user left-clicks the tray icon, **Then** streaming **continues** (left-click does not stop an active stream); stopping remains available via **Stop streaming** on the menu or other existing controls documented in the product.
3. **Given** the user started streaming via left-click, **When** they use **Stop streaming** from the menu, **Then** streaming stops and a subsequent left-click can start again using the same receiver-selection rules.

---

### Edge Cases

- **Already streaming**: Left-click while active does not restart or stop the session; avoids interrupting playback and duplicate connection attempts.
- **Last receiver offline**: Remembered host is unreachable—user sees a clear connection failure (same quality of feedback as menu-initiated start) and tray returns to a recoverable idle state.
- **Settings changed mid-session**: Left-click start always honors persisted settings at the moment of start; active sessions are not restarted by left-click.
- **First run / never streamed**: With no last receiver and multiple devices on the network, user must pick once from the menu; that choice becomes the remembered target for future one-click starts.
- **PIN canceled or wrong**: If the user dismisses PIN entry, streaming does not proceed and status reflects that pairing was not completed.
- **Concurrent menu action**: User left-clicks while also choosing a menu item—behavior remains predictable (no duplicate streams; single active session policy unchanged).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: When win2ap is in the tray and **not** actively streaming, a **single left-click** on the notification-area icon MUST attempt to **start streaming** without requiring the user to open the context menu.
- **FR-002**: Receiver selection for left-click start MUST follow this order: (1) remembered last successfully used receiver if still listed as available, (2) otherwise the only discovered receiver if exactly one exists, (3) otherwise do not auto-start and inform the user to choose from **Stream to…**.
- **FR-003**: Left-click start MUST apply the user's saved streaming preferences (quality preset, local mute, audio routing/device choice) identical to starting from the tray menu for the same receiver.
- **FR-004**: When left-click start cannot proceed (no target, ambiguous multiple targets, or discovery incomplete per product rules), the product MUST provide **visible feedback** (tooltip status line and/or non-blocking notification) explaining why and the next step.
- **FR-005**: When win2ap is **already** streaming or connecting, left-click MUST NOT stop streaming and MUST NOT spawn a second parallel stream.
- **FR-006**: Left-click start MUST support the same pairing/PIN flow as menu-initiated starts when the receiver requires it.
- **FR-007**: Right-click (or platform-standard gesture to open the tray menu) MUST continue to expose the full existing menu; this feature MUST NOT remove or hide **Stream to…**, **Stop streaming**, or **Settings**.
- **FR-008**: Successful left-click start MUST update tray presentation to the active/streaming state (icon and status) in the same way as a successful menu-initiated start.
- **FR-009**: On connection failure after left-click start, the product MUST surface a clear, actionable message and return to a state where the user can retry via left-click or the menu.

### Key Entities *(include if feature involves data)*

- **Tray primary action**: User gesture of left-clicking the notification icon to trigger start-streaming when idle.
- **Remembered receiver**: Last receiver host, port, and display name persisted per user profile, used as the default target for one-click start.
- **Discovered receiver**: An AirPlay-capable endpoint found on the local network, listed under **Stream to…**.
- **Streaming session**: A single active or connecting stream from PC audio to one receiver; at most one per win2ap tray instance.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: In structured QA, a user with a remembered receiver and win2ap idle can start streaming with **one left-click** in under **3 seconds** from click to "connecting" feedback visible in the tray (excluding optional PIN entry time).
- **SC-002**: **100%** of test cases where a valid default target exists (remembered receiver available, or exactly one discovered receiver) result in a started stream without opening the context menu.
- **SC-003**: **100%** of test cases with zero receivers or multiple receivers and no remembered target result in **no** erroneous stream start and show guidance within **2 seconds** of the click.
- **SC-004**: **0** duplicate concurrent streams are observed in test passes when users left-click repeatedly or combine left-click with menu actions while a session is active or connecting.
- **SC-005**: Tray menu regression pass: all pre-existing menu actions succeed in **100%** of scripted scenarios after this feature is enabled.

## Assumptions

- "Left click" means the primary mouse button on the tray notification icon on Windows, consistent with standard taskbar/notification-area behavior.
- Right-click (or equivalent) continues to open the win2ap context menu; left-click does not open that menu.
- Receiver-selection defaults match the product's existing "quick start" intent (remembered receiver, else sole discovery); this feature extends that intent from a less discoverable gesture to left-click unless the product already documents another quick-start gesture, in which case left-click becomes the canonical quick start.
- Stopping an active stream remains a deliberate action via **Stop streaming** or existing controls—not via left-click.
- Single-instance tray behavior and one active streaming session per running win2ap instance remain unchanged.