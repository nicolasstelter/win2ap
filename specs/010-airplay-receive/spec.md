# Feature Specification: AirPlay Receive on Windows

**Feature Branch**: `010-airplay-receive`

**Created**: 2025-12-29

**Status**: Draft

**Input**: User description: "Integrate an AirPlay receiver into win2ap so an iPhone (and other AirPlay senders on the LAN) can stream audio to the Windows PC; advertise the PC on the network; play through Windows speakers; pair securely; v1 is audio-only; outbound streaming to Apple TV/HomePod must stay intact; receive mode and send mode do not run at the same time by default."

**Related**: Existing outbound streaming ([006-iphone-like-auto-stream](../006-iphone-like-auto-stream/spec.md), [008-multi-room-airplay](../008-multi-room-airplay/spec.md)); Windows has no built-in AirPlay receive—this feature adds it inside win2ap.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Hear iPhone audio on the PC (Priority: P1)

A user wants music, podcasts, or app audio from an iPhone to play through their Windows PC speakers—without plugging in a cable. They turn on **receive mode** in win2ap, open Control Center on the iPhone, choose the PC by name, and hear audio on the computer within a few seconds after connecting.

**Why this priority**: This is the core reason to add a receiver; without discoverability, pairing, and audible playback, the feature does not exist.

**Independent Test**: On a home LAN, enable receive mode, connect from an iPhone via AirPlay audio, play 15 minutes of mixed content. Confirm continuous playback through the PC output device with acceptable lip-sync for music and speech.

**Acceptance Scenarios**:

1. **Given** receive mode is enabled and the PC is on a private home network, **When** the user selects the PC from the iPhone AirPlay picker, **Then** audio plays through the configured Windows output within **15 seconds** of selection.
2. **Given** an active receive session, **When** the user stops AirPlay from the iPhone or turns off receive mode on the PC, **Then** playback stops cleanly and the PC is no longer shown as an active target (or is shown as available again per product policy).
3. **Given** receive mode is disabled, **When** the user searches for AirPlay targets on the iPhone, **Then** the PC **does not** appear as a receiver.

---

### User Story 2 - Find the PC by name on the network (Priority: P1)

The PC must appear in the iPhone’s AirPlay list with a recognizable name (for example the computer name or a user-chosen label), on the **same LAN** as the phone, without the user typing an IP address.

**Why this priority**: Users expect Apple-like discovery; manual IP entry is a support burden and fails on DHCP changes.

**Independent Test**: Enable receive mode on PC A; confirm iPhone on same Wi‑Fi lists PC A’s advertised name. Disable receive on PC A; confirm listing disappears within a documented short interval.

**Acceptance Scenarios**:

1. **Given** receive mode is on, **When** the iPhone opens the AirPlay device list, **Then** the PC appears with the **display name** configured in win2ap (defaulting to a sensible Windows machine name).
2. **Given** the user changes the display name in settings, **When** they save and receive mode stays on, **Then** the iPhone list shows the **new name** after refresh (within **60 seconds** or after reconnect).
3. **Given** PC and phone are on **different subnets/VLANs** or guest Wi‑Fi that blocks discovery, **When** the user tries to connect, **Then** help text explains **same-network** requirement and common router blocks (without claiming unsupported network topologies work).

---

### User Story 3 - Pair once, reconnect easily (Priority: P1)

The first time an iPhone connects, the user completes pairing (typically a code shown on the PC or phone). Later connections from the **same phone** should reconnect without repeating full setup under normal conditions.

**Why this priority**: AirPlay receivers that re-pair every session feel broken and match neither Apple TV nor user expectations.

**Independent Test**: First connection completes PIN/transient pairing as designed. Disconnect and reconnect three times within one hour; pairing should not be required again unless the user clears pairings or security policy requires it.

**Acceptance Scenarios**:

1. **Given** a new iPhone has never paired with this PC, **When** the user attempts AirPlay to the PC, **Then** the product guides them through **one** pairing flow and stores trust for that sender.
2. **Given** a previously paired iPhone, **When** the user connects again on the same LAN, **Then** audio starts **without** entering a PIN again in the common case.
3. **Given** the user chooses **clear pairings** or **reset receiver** in settings, **When** the iPhone connects again, **Then** pairing is required again and the user is informed why.

---

### User Story 4 - Safe coexistence with “stream to TV” (Priority: P2)

win2ap’s existing job—sending **Windows audio to** Apple TV, HomePod, and similar receivers—must keep working. Running **receive** and **send** at the same time on one PC is **not** supported in v1; the product prevents conflicting modes with clear messaging.

**Why this priority**: Dual-mode without careful audio routing risks silence, feedback, or broken capture; users need a simple rule.

**Independent Test**: With receive mode active, attempt outbound stream—product blocks or offers to stop receive first. With outbound stream active, attempt to enable receive—same. Single-mode users see no new mandatory steps for outbound-only workflows.

**Acceptance Scenarios**:

1. **Given** the user is **streaming Windows audio to a TV/speaker**, **When** they try to enable receive mode, **Then** the product **refuses** until outbound streaming stops, with a short explanation.
2. **Given** receive mode is active, **When** the user tries to start outbound streaming (tray or CLI), **Then** the product **refuses** until receive stops, with a short explanation.
3. **Given** the user only ever uses outbound streaming, **When** they never enable receive mode, **Then** behavior matches the product **before** this feature (regression).

---

### User Story 5 - Output device and volume (Priority: P2)

The user chooses **which Windows playback device** receives AirPlay audio (default speakers, headphones, virtual cable, etc.) and can adjust volume in familiar ways (system volume and/or in-app control where offered).

**Why this priority**: “PC speakers” is ambiguous on machines with HDMI, Bluetooth, and virtual devices.

**Independent Test**: Set output to device B, connect iPhone, confirm audio only on B. Change Windows master volume; perceived loudness changes.

**Acceptance Scenarios**:

1. **Given** multiple playback devices, **When** the user selects an output in receive settings, **Then** AirPlay audio routes to that device while receive mode is on.
2. **Given** an active receive session, **When** the user unplugs or disables the selected device, **Then** the product shows a **clear error** and does not silently play to the wrong device without user acknowledgment.
3. **Given** receive settings, **When** the user restarts win2ap, **Then** the last chosen output device is restored when still available.

---

### User Story 6 - Firewall and troubleshooting (Priority: P2)

First-time receive may require allowing win2ap through Windows Firewall for **inbound** connections from the phone. The product surfaces the same kind of plain-language troubleshooting as outbound streaming.

**Why this priority**: Silent failure when firewall blocks discovery or audio transport is the top support issue for LAN media apps.

**Independent Test**: On a PC with default firewall, enable receive and connect from iPhone after approving the prompt (or using the tray troubleshooting action). Documented steps match installer/help.

**Acceptance Scenarios**:

1. **Given** firewall blocks required inbound traffic, **When** the user tries to receive from an iPhone, **Then** the product offers **actionable** steps (allow app, private network, link to existing troubleshooting UI).
2. **Given** receive worked before a Windows update or network profile change, **When** playback fails, **Then** logs and settings point the user to **firewall and same-network** checks without packet jargon.

---

### User Story 7 - CLI and power users (Priority: P3)

Advanced users can turn receive mode on or off, set display name, and see status from the command line for scripting and QA.

**Why this priority**: Matches existing `discover` / `stream` CLI patterns and enables automated smoke tests.

**Independent Test**: CLI commands enable receive, status shows listening + name; disable returns to idle.

**Acceptance Scenarios**:

1. **Given** the CLI receive command, **When** invoked with valid options, **Then** behavior matches tray receive mode (same pairing and playback rules).
2. **Given** receive is active, **When** the user runs a status/diagnostic command, **Then** output includes whether receive is on, display name, and connected sender summary if any.

---

### Edge Cases

- **Public Wi‑Fi / hostile LAN**: receive mode advertises the PC; help warns to use **private networks** and pairing; optional setting to require PIN every new sender (policy default: paired senders only after first pairing).
- **Second sender while one is playing**: v1 follows **one active AirPlay audio session at a time**; a second phone gets a clear busy/replace message, not mixed streams.
- **Sleep/lock**: PC sleep may drop session; on wake, user reconnects from iPhone; tray shows disconnected state.
- **VPN on PC or phone**: may break discovery; documented as unsupported in v1 unless both sides still see each other on LAN.
- **Outbound multi-room (008) active**: treated as outbound streaming for Story 4—receive disabled until all outbound sessions stop.
- **macOS/iPad as sender**: same flows as iPhone where AirPlay audio is offered; no separate SKU.
- **Video / screen mirroring from iPhone**: **out of scope for v1** (see Assumptions); user sees honest “not supported yet” if they attempt mirror-only features.
- **Receiver library / protocol mismatch with Apple senders**: product discloses that **iPhone compatibility is validated by project QA** on reference hardware; failures include support bundle (version, log excerpt, phone model).

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The product MUST offer a user-controlled **receive mode** that makes the Windows PC discoverable as an **AirPlay audio receiver** on the local network while enabled.
- **FR-002**: The product MUST play received **AirPlay audio** through a user-selected **Windows playback output** with continuity suitable for music and speech on a reference home LAN.
- **FR-003**: The product MUST support **pairing** between the PC and an AirPlay sender before or during the first successful session, and MUST **persist** pairing trust for recognized senders across restarts.
- **FR-004**: The product MUST allow the user to configure a **display name** shown in sender device lists and persist that name.
- **FR-005**: The product MUST enforce **mutual exclusion** between receive mode and outbound streaming (Windows → AirPlay receiver) in v1, with clear user-visible reasons when a mode switch is blocked.
- **FR-006**: The product MUST preserve **all existing outbound** tray, settings, and CLI behaviors when receive mode has never been enabled or is off.
- **FR-007**: The product MUST handle **at most one active received audio stream** at a time in v1; additional senders MUST receive an explicit busy or takeover policy (documented in help—default: reject second sender while first is active).
- **FR-008**: The product MUST guide users through **Windows Firewall and private network** requirements when receive fails for network policy reasons.
- **FR-009**: The product MUST log receive lifecycle events (enable/disable, pair, connect, disconnect, error) in the existing user-accessible log location for support.
- **FR-010**: The product MUST provide a way to **clear receiver pairings** and reset receive settings without uninstalling the app.
- **FR-011**: The product MUST disclose in help or settings that **iPhone screen mirroring and video AirPlay** are **not supported in v1** (audio receive only).
- **FR-012**: The product MUST disclose that receive mode exposes an **AirPlay endpoint on the LAN** and recommend **PIN or pairing** and home/private networks.

### Key Entities

- **Receive session**: Period when a sender is connected and audio is routed to the chosen Windows output; has status, sender display identity, start time, and last error.
- **Receiver identity**: Stable identity of this PC as an AirPlay target (name, instance identity for rediscovery); distinct from outbound **receiver registry** (TVs/HomePods).
- **Paired sender**: A trusted AirPlay sender (e.g. user’s iPhone) with stored credentials and last-seen metadata.
- **Receive settings**: Enabled flag, display name, output device choice, pairing policy, and troubleshooting hints.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a reference home LAN (one Windows PC, one iPhone), a tester can enable receive mode, select the PC from the iPhone, and hear **30 minutes** of mixed audio with **no more than two** user-perceived dropouts requiring reconnect.
- **SC-002**: **90%** of moderated first-time users complete “enable receive → hear music from iPhone” in **under 5 minutes** including first-time pairing and firewall approval when prompted.
- **SC-003**: With receive mode **off**, outbound-only users complete “start stream to TV” in the **same number of steps** as before this feature (regression).
- **SC-004**: After first successful pairing, **three reconnects within one hour** succeed **without re-entering a PIN** in the reference LAN setup.
- **SC-005**: When outbound streaming is active, **100%** of attempts to enable receive mode are blocked with an explanatory message (no silent dual-mode).
- **SC-006**: Documentation or in-product copy states **audio-only v1** and **no simultaneous send+receive**; in comprehension check, **85%** of testers correctly identify both limits.

## Assumptions

- **v1 scope is AirPlay audio receive only**; screen mirroring and video receive are deferred to a future feature.
- Primary senders are **iPhone and iPad** on iOS; Mac AirPlay audio is in scope where behavior matches.
- PC and sender are on the **same logical LAN** with multicast/mDNS allowed, consistent with outbound win2ap requirements.
- **Send and receive do not run concurrently** in v1; chaining receive → virtual cable → outbound multi-room is out of scope unless explicitly specified later.
- Pairing storage is **per Windows user profile**, matching existing settings and pairings layout.
- Compatibility with Apple’s proprietary sender behavior is validated through **project QA on reference devices**; the spec does not guarantee every iOS version on every network without testing.
- Inbound firewall may evolve toward **one application rule** rather than per-peer rules, similar to outbound timing guidance.
- License and distribution notices for the combined app remain governed by existing project policy (no change to user-facing install flow required solely for this feature beyond updated help and permissions).