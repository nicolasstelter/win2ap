# Feature Specification: Multi-Room AirPlay Streaming

**Feature Branch**: `008-multi-room-airplay`

**Created**: 2025-12-29

**Status**: Draft

**Input**: User description: "Learn from Zephon takeaway #1 — stream Windows system audio to more than one AirPlay receiver at the same time using one shared capture; each room/receiver has its own session; failures and reconnects must not stop other rooms; document honest limits (no whole-home clock sync in v1)."

**Related**: [006-iphone-like-auto-stream](../006-iphone-like-auto-stream/spec.md) (single-receiver stability and calibration); Zephon as a behavioral reference for multi-room UX and limitations disclosure.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Play the PC in several rooms at once (Priority: P1)

A user wants the same Windows audio (music, video, games) to play on two or more AirPlay speakers at the same time—for example kitchen and living room HomePods, or a HomePod plus Apple TV. They enable the receivers they want, start streaming once, and hear audio on every selected room without starting separate apps or duplicate captures.

**Why this priority**: This is the core multi-room value; without simultaneous output to multiple receivers, the feature does not exist.

**Independent Test**: Pair two receivers on a home LAN. Select both, start one stream, play 10 minutes of mixed content. Confirm both play continuously; stopping one room does not stop the other.

**Acceptance Scenarios**:

1. **Given** two or more paired receivers on the same LAN, **When** the user selects multiple receivers and starts streaming, **Then** each selected receiver plays the same PC audio within a few seconds of start.
2. **Given** multi-room streaming is active, **When** the user disables one receiver, **Then** that receiver stops and **other selected receivers keep playing**.
3. **Given** multi-room streaming is active, **When** one receiver disconnects or fails mid-session, **Then** **remaining receivers continue** and the product shows which room failed.

---

### User Story 2 - One capture, predictable resource use (Priority: P1)

The product captures Windows audio **once** and distributes it to every active receiver. The user does not run multiple tray instances or hear doubled CPU load from redundant loopback captures.

**Why this priority**: A second capture per room breaks routing (VB-Cable default device), wastes CPU, and desynchronizes sources.

**Independent Test**: Stream to three receivers for 15 minutes while monitoring that only one capture path is active (observable via product status or logs in QA). Audio on all rooms matches the same PC moment (allowing per-room delay settings).

**Acceptance Scenarios**:

1. **Given** N selected receivers, **When** streaming runs, **Then** the product uses **a single active capture** of the configured Windows audio source for all N sessions.
2. **Given** the user adds a receiver while streaming, **Then** the new room joins **without restarting capture** for rooms already playing (join may take a few seconds).
3. **Given** the last active receiver stops or is deselected, **Then** capture stops and PC audio routing returns to normal single-receiver behavior.

---

### User Story 3 - Per-room controls without breaking single-room habits (Priority: P2)

Each receiver (“room”) can be turned on or off, have its own volume, and optionally its own latency/smoothness preference (aligned with existing balanced / stable intent). Users who only ever pick one receiver see the same simple flow as today.

**Why this priority**: Multi-room users expect per-speaker volume; single-room users must not pay extra complexity.

**Independent Test**: With one receiver selected, left-click tray start matches current product behavior. With two rooms, change volume on room A only and confirm room B is unchanged.

**Acceptance Scenarios**:

1. **Given** one receiver selected, **When** the user starts streaming via tray or CLI, **Then** behavior matches the existing single-receiver experience (no new mandatory steps).
2. **Given** multiple rooms enabled, **When** the user adjusts volume for one room, **Then** that adjustment applies **only** to that receiver and is **remembered** for the next session.
3. **Given** different latency intents per room, **When** both play, **Then** the product **informs the user** that rooms may play slightly out of step (no claim of perfect multi-room sync).

---

### User Story 4 - Honest limits and recovery (Priority: P2)

Users understand that multi-room is **not** the same as Apple’s locked stereo pair or whole-home synchronized group. Each room may be offset by tens to hundreds of milliseconds. Reconnect behavior is bounded so one flaky room does not spin forever.

**Why this priority**: Misleading “every room in perfect sync” creates support burden; clear limits match competitor honesty (e.g. Zephon) and set QA expectations.

**Independent Test**: Play the same click track on two rooms; measure offset (documented as acceptable if above zero). Induce Wi‑Fi loss on one room; verify bounded reconnect attempts and clear “gave up” state without killing the other room.

**Acceptance Scenarios**:

1. **Given** two or more rooms playing, **When** the user listens for echo between rooms, **Then** product help or in-UI copy states that **rooms are not clock-synchronized** in this version.
2. **Given** a room loses connection after it was playing, **When** reconnect is attempted, **Then** retries are **bounded** with visible status and the user can manually restart that room without restarting others.
3. **Given** every enabled room has failed and none is playing, **When** the controller detects all-down state, **Then** playback stops cleanly (capture released) and the user can press start again.

---

### User Story 5 - CLI and persistence (Priority: P3)

Power users list receivers, select several by name or address, and stream from the command line. Room selection, volume, and hidden/disabled state persist across app restarts.

**Why this priority**: Parity with existing CLI discover/stream and with multi-room apps that script listening tests.

**Independent Test**: `discover` lists receivers; stream command accepts multiple targets; restart app and confirm last room toggles and volumes restore.

**Acceptance Scenarios**:

1. **Given** saved room preferences, **When** the user reopens the app, **Then** known receivers appear with prior on/off, volume, and latency intent where still valid on the network.
2. **Given** CLI multi-target stream, **When** the user passes two receiver identifiers, **Then** both receive audio until interrupt or stop, consistent with GUI behavior.

---

### Edge Cases

- Two receivers with the **same display name**: user is warned to rename in the Home app; product does not silently merge distinct devices.
- User selects **maximum supported rooms** (assumed cap below): clear message if they try to exceed it.
- **First start fails** on one room while others succeed: failed room shows error; successful rooms keep playing; user can retry the failed room only.
- **Pairing PIN** required on a new room while others play: PIN flow scopes to that room without dropping others.
- **DRM / exclusive-mode** capture limitations apply once to shared capture (same as single-room).
- **Firewall / inbound timing**: product continues to guide user so timing traffic works; multi-room does not require separate firewall flows per room if one rule covers the app (assumption documented).
- Receiver asleep: room shows offline or connecting; other rooms unaffected.
- User changes **global** quality or delay while multi-room is active: policy matches 006—inform if restart required; per-room overrides remain where specified.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The product MUST allow the user to select **two or more** AirPlay receivers and stream the **same** Windows system audio to all selected receivers **concurrently**.
- **FR-002**: The product MUST use **one shared capture** of the configured audio source for all active receivers during a multi-room session.
- **FR-003**: The product MUST run **independent playback sessions per receiver** such that failure, stop, or reconnect on one receiver MUST NOT automatically stop other active receivers.
- **FR-004**: The product MUST support **per-receiver volume** that applies during playback and persists across sessions for that receiver.
- **FR-005**: The product MUST support **per-receiver enable/disable** (room on/off) during an active multi-room session without tearing down unaffected rooms.
- **FR-006**: The product MUST preserve **existing single-receiver** tray, settings, and CLI flows when only one receiver is selected.
- **FR-007**: The product MUST **disclose in user-facing help or UI** that multi-room playback is **not guaranteed to be sample-synchronized** across receivers in v1.
- **FR-008**: The product MUST apply **bounded automatic reconnect** per room after that room was successfully playing, with user-visible status and a manual retry path after give-up.
- **FR-009**: The product MUST **persist** per-receiver preferences (selected/on, volume, latency intent where offered) and restore them on next launch when the receiver is still discoverable.
- **FR-010**: The product MUST identify receivers uniquely where possible (address or stable id); when only name collides, the product MUST warn the user rather than route to an arbitrary device.
- **FR-011**: When **all** enabled rooms have failed or stopped playing, the product MUST end the shared capture session and return to an idle state that allows a fresh start.
- **FR-012**: Multi-room streaming MUST remain subject to the same **pairing, LAN, and firewall** requirements as single-room streaming documented in install/help material.

### Key Entities

- **Room**: A user-facing target bound to one AirPlay receiver; attributes include display name, network identity, enabled flag, volume, latency intent, connection status, and last error summary.
- **Multi-room session**: A period during which shared capture is active and zero or more rooms may be playing; owns global stop and capture lifecycle.
- **Receiver registry**: Saved list of known receivers and per-room preferences, updated when the user pairs or changes controls.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a reference home LAN with two AirPlay 2 receivers, a user can start multi-room streaming and hear audio on **both** within **10 seconds** without pairing twice.
- **SC-002**: During a **30-minute** multi-room test (two receivers, varied content), **neither room** exhibits more audible dropouts than the same receiver streaming alone under 006 acceptance thresholds, and **one room failing does not silence the other** for more than **5 seconds** after failure is detected.
- **SC-003**: With **three** receivers selected, measured CPU use for streaming is **not more than 1.5×** single-receiver streaming on the same PC (shared capture efficiency).
- **SC-004**: In moderated testing, **90%** of participants correctly understand that rooms may be **slightly out of sync** after reading the in-product disclosure (one-sentence comprehension check).
- **SC-005**: Single-receiver users (one room selected) complete start streaming in the **same number of steps** as before this feature (regression check).

## Assumptions

- Target receivers are **AirPlay 2**-class devices on the same LAN as the PC, consistent with existing win2ap scope.
- **v1 excludes** sample-accurate multi-room synchronization and native Apple stereo-pair formation; users may still use Apple's stereo pairs as **one** logical receiver if the OS presents them as one AirPlay target.
- Reasonable **maximum concurrent rooms** default is **eight**; product may enforce a lower cap if resources require it, documented in help.
- Per-room latency intent reuses existing **quality / delay** vocabulary from 006 rather than inventing a parallel tuning model.
- Shared capture uses the same **loopback vs virtual cable** routing model as today; multi-room does not add a second default-device switch.
- Inbound firewall guidance may evolve toward **one rule per application** rather than per receiver; users need timing packets to reach the PC for all rooms.