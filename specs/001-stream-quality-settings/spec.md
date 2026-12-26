# Feature Specification: Streaming Quality and Delay Settings

**Feature Branch**: `001-stream-quality-settings`

**Created**: 2025-12-26

**Status**: Draft

**Input**: User description: "i wanna be able to set the streaming quality and delay"

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Set playback delay (Priority: P1)

A user streams PC audio to an AirPlay receiver and wants to reduce lip-sync issues with video on the TV, or add buffer to stop dropouts on a weak Wi‑Fi link. They open win2ap settings, set a **playback delay** (how far ahead of “live” audio is scheduled on the receiver), save, and start or restart streaming. Audio reaches the receiver with noticeably different timing that matches their choice.

**Why this priority**: Delay directly affects the core experience (sync with video, stability vs responsiveness). Today this is only adjustable through manual environment variables, which most tray users never discover.

**Independent Test**: Change delay to a high and a low value, stream for one minute each, and confirm timing shifts (e.g., clap test vs TV picture, or documented listener observation) without changing receiver or network.

**Acceptance Scenarios**:

1. **Given** win2ap is not streaming, **When** the user sets playback delay to a supported value and starts a stream, **Then** playback on the receiver reflects that delay compared to the previous default.
2. **Given** saved delay settings exist, **When** the user launches win2ap and starts streaming, **Then** the saved delay is used without re-entering values.
3. **Given** the user enters a delay outside allowed bounds, **When** they attempt to save, **Then** they see a clear message and the value is not saved until corrected.

---

### User Story 2 - Choose streaming quality preset (Priority: P2)

A user wants better fidelity when network is strong, or smoother playback when the network is busy. They pick a **quality preset** (e.g., optimized for stability vs optimized for fidelity) from the same settings surface, save, and stream. They perceive the tradeoff described by the preset (fewer glitches vs richer sound).

**Why this priority**: Quality improves satisfaction for diverse networks and speakers, but delay/sync is usually the first pain point users notice.

**Independent Test**: Select each preset, stream the same audio source for several minutes on the same network, and verify observable behavior matches preset descriptions (stability vs fidelity).

**Acceptance Scenarios**:

1. **Given** default settings, **When** the user selects the “high fidelity” preset and starts streaming, **Then** audio quality is prioritized according to the preset label and help text.
2. **Given** default settings, **When** the user selects the “stable / low bandwidth” preset and starts streaming on a constrained network, **Then** playback interruptions are no worse than with the default preset.
3. **Given** saved quality preset, **When** the user starts a new stream session, **Then** that preset is applied automatically.

---

### User Story 3 - Adjust settings from tray and CLI (Priority: P3)

Power users use the CLI; everyday users use the tray app. Both can view and set quality and delay, and both read the same persisted preferences so behavior is consistent.

**Why this priority**: Parity avoids confusion and support burden (“CLI and tray disagree”).

**Independent Test**: Set values in tray, verify CLI stream uses them; set via CLI flags or config command (if offered), verify tray shows updated values after reload or restart.

**Acceptance Scenarios**:

1. **Given** the tray app is running, **When** the user opens streaming settings and changes quality or delay, **Then** values persist across app restarts.
2. **Given** persisted settings, **When** the user runs a CLI stream command, **Then** the stream uses the same quality and delay unless the user explicitly overrides for that invocation.
3. **Given** an active stream, **When** the user changes quality or delay, **Then** the product explains whether the change applies immediately or on the next stream (see Edge Cases).

---

### Edge Cases

- User changes quality or delay **while already streaming**: system applies on **next stream start** and shows a short notice that a restart of streaming is required for the change to take effect.
- Saved settings file missing or corrupt: fall back to safe defaults (balanced quality, moderate delay) and optionally log or surface a one-time warning.
- Extreme delay values: clamp or reject with validation before save; never leave the user with a silent or unusable stream without explanation.
- First-time users: presets include short plain-language descriptions (what improves and what tradeoff to expect).
- Advanced override: if legacy environment-based tuning is still supported, documented precedence is **explicit per-run CLI override > environment override > saved user settings > product defaults**.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: Users MUST be able to set **playback delay** within a documented allowed range (minimum and maximum) using whole-number units meaningful to listeners (milliseconds of buffer/scheduling lead time).
- **FR-002**: Users MUST be able to choose a **streaming quality preset** from a fixed, labeled set that describes fidelity vs stability tradeoffs (at minimum: balanced default, higher fidelity, higher stability).
- **FR-003**: The product MUST **persist** quality and delay choices across application restarts for the same Windows user profile.
- **FR-004**: Tray UI MUST expose quality and delay settings in an discoverable place (e.g., settings submenu or dedicated dialog) with labels and brief help text.
- **FR-005**: CLI streaming MUST use persisted quality and delay by default and MUST allow optional per-invocation overrides documented in user-facing help.
- **FR-006**: When starting a stream, the product MUST apply the effective quality and delay for that session and MUST record them in the existing stream log in human-readable form (values and preset names only, no internal codes required).
- **FR-007**: Invalid or out-of-range delay input MUST be blocked or corrected with a clear user-visible message; MUST NOT start or save silently broken values.
- **FR-008**: Changing settings during an active stream MUST NOT crash or corrupt the session; user MUST be informed if a stream restart is needed for new values to apply.
- **FR-009**: Default values for new installations MUST provide acceptable out-of-box behavior (balanced quality, moderate delay) equivalent to today’s typical experience.

### Key Entities *(include if feature involves data)*

- **Streaming preferences**: User’s chosen quality preset identifier, playback delay value, and optional “last changed” metadata for support/debug narratives.
- **Quality preset**: Named profile with user-facing title and description (intent: fidelity vs stability), not exposed as encoder parameters in the UI.
- **Effective stream profile**: The quality preset and delay actually used for one streaming session (may differ from saved prefs when overrides are used).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: At least 90% of test participants can locate and change delay and quality in under 2 minutes without reading external docs (moderated usability test or structured internal script).
- **SC-002**: After setting a high vs low delay, blind or semi-blind listening tests show a consistent perceived timing shift in the expected direction in 100% of trial pairs on the same hardware.
- **SC-003**: Persisted settings survive 10 consecutive app restarts with zero drift in stored values.
- **SC-004**: Support-related confusion (“how do I fix sync?” / “how do I reduce dropouts?”) is addressable entirely through in-app preset labels and help text without referencing environment variables.
- **SC-005**: On a reference home Wi‑Fi setup, switching to the stability-oriented preset does not increase audible dropouts versus default during a 15-minute stream in acceptance testing.

## Assumptions

- Target users are Windows users already streaming system audio to AirPlay receivers on a local network, using either the tray app or CLI.
- “Quality” is expressed as user-facing presets (fidelity vs stability), not raw codec or bitrate sliders, unless a future feature expands scope.
- “Delay” means scheduling/buffer lead time for smoother playback and A/V sync tuning, not a separate “echo cancellation” product.
- Settings apply when a new streaming session begins; live reconfiguration during an active stream is out of scope for v1 except for clear user messaging.
- Preferences are stored alongside existing win2ap user settings for the same profile (same storage location pattern as receiver and mute preferences).
- Receivers remain AirPlay 2–capable devices on the LAN; no change to discovery, pairing, or PIN flows is required for this feature.