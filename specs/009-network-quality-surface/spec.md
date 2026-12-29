# Feature Specification: User-Visible Network Quality

**Feature Branch**: `009-network-quality-surface`

**Created**: 2025-12-29

**Status**: Draft

**Input**: User description: "Surface user-visible network quality during AirPlay streaming — sample sender RTP/retransmit statistics periodically and optionally notify when Wi‑Fi looks stressed; complement with existing health episodes; honest limits (stats ≠ guaranteed audible glitches)."

**Related**: [006 stream health log](../006-iphone-like-auto-stream/contracts/stream-health-log.md); [008 multi-speaker health](../008-multi-room-airplay/contracts/multi-speaker-health-log.md).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Know when Wi‑Fi is stressing the stream (Priority: P1)

While streaming to a HomePod or Apple TV, the user hears occasional glitches or wonders if the network is the problem. Without reading `stream.log`, they get a **plain-language tray hint** when the stream has seen sustained network stress (retransmit pressure or unrecoverable replay requests), and the hint **does not spam** them on every blip.

**Why this priority**: Direct answer to “is it my Wi‑Fi?” — reduces support friction and matches competitor UX (loss lines / profile hints).

**Independent Test**: On a reference LAN, stream 10 minutes with induced mild congestion; confirm at most one tray notification per stress episode and message suggests Stable preset or wired PC.

**Acceptance Scenarios**:

1. **Given** an active stream with **low** network stress, **When** the user streams for 15 minutes, **Then** they receive **no** network-quality tray balloons beyond normal connect/recover messages.
2. **Given** an active stream where the receiver **repeatedly requests audio replays** above a documented threshold, **When** stress persists for at least one sampling window, **Then** the user sees **one** tray message that Wi‑Fi looks busy and may affect playback (plain language, no packet jargon).
3. **Given** a stream where **unrecoverable replay requests** occur in a window, **When** the condition is detected, **Then** the user sees a **stronger** one-shot hint that some audio may have glitched due to the network.

---

### User Story 2 - Support and power users can read structured logs (Priority: P1)

A user or maintainer opens `stream.log` after a bad session and finds **periodic network quality lines** with rates (requests and unrecoverable replays per minute) alongside existing `[health]` episodes.

**Why this priority**: Enables diagnosis without new tools; aligns with stream-health contract culture.

**Independent Test**: Stream 5 minutes; grep log for `episode=network_stats` at least once while audio is flowing; fields parse per contract.

**Acceptance Scenarios**:

1. **Given** active audio streaming, **When** at least 60 seconds elapse, **Then** the log contains at least one `[health] episode=network_stats` line with per-minute rates.
2. **Given** session end, **When** the session summary is written, **Then** totals or last-window network stress counters are included or recoverable from `network_stats` lines in that session.

---

### User Story 3 - Multi-room streams tag quality per room (Priority: P2)

A user streams to two rooms. Network stress on **Kitchen** does not attribute stats to **Living Room**.

**Why this priority**: 008 multi-room is live; quality must be per receiver.

**Independent Test**: Multi-output stream; induce failure on one path (or single-output test with two workers) — log lines carry `output=` when multiple outputs are active.

**Acceptance Scenarios**:

1. **Given** multi-output streaming, **When** `network_stats` is logged, **Then** each line includes the same `output=` convention as other per-output health lines.

---

### User Story 4 - Honest limits in product copy (Priority: P2)

Help or the first network hint explains that **statistics show receiver replay activity**, not a guarantee of what the user heard.

**Why this priority**: Avoid false promises; be explicit that stats are indirect indicators of network stress.

**Independent Test**: First network tray hint in a session includes or references short honest wording (or Settings → Troubleshooting has a static sentence).

**Acceptance Scenarios**:

1. **Given** any network-quality tray notification, **When** shown, **Then** wording does **not** claim perfect correlation with audible glitches.

---

### Edge Cases

- Streaming not yet in RTP phase (pairing / pre-buffer): no `network_stats` until sender is active.
- Brief spike below threshold: no tray noise.
- Reconnect clears rate windows without corrupting totals.
- Fidelity preset / minimal adaptation: network stats still logged; tray hints still allowed.
- User dismisses tray: no repeated identical hint within cooldown (e.g. 5 minutes) unless stress worsens tier.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: During active RTP streaming, the product MUST **sample sender replay statistics** on a fixed interval (default 60 seconds, aligned with existing pulse cadence where practical) and emit structured **`[health] episode=network_stats`** log lines.
- **FR-002**: Each `network_stats` line MUST include **per-minute rates** for receiver replay requests and **unrecoverable** replay responses (documented field names in contract).
- **FR-003**: The product MUST raise **at most one tray notification per cooldown period** per stream when replay request rate exceeds a **documented high threshold**, with plain-language guidance (e.g. try Stable preset, wired LAN).
- **FR-004**: The product MUST raise a **distinct one-shot tray notification** when unrecoverable replay rate in a window is **greater than zero**, subject to the same cooldown family.
- **FR-005**: Tray and log copy MUST **not** use raw protocol jargon as the primary user message (rates belong in logs).
- **FR-006**: Multi-output sessions MUST prefix per-output `network_stats` with **`output=`** when applicable (FR from 008).
- **FR-007**: Network-quality tray hints MUST be **suppressed** when the user is not actively in the Streaming phase.
- **FR-008**: Existing health episodes (`rtp_backpressure`, `disconnect`, `reconnecting`) MUST continue to work; network stats **add** visibility without replacing them.

### Key Entities

- **Network stats sample**: Snapshot deltas over an interval — replay requests/min, unrecoverable/min, optional resent/min for logs.
- **Network stress tier**: `normal` | `busy` | `lossy` derived from thresholds for tray copy only.
- **Notification cooldown**: Per-session timestamps to prevent tray spam.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a 10-minute reference stream, **100%** of sessions with RTP active produce **≥1** `network_stats` log line.
- **SC-002**: In a controlled “busy Wi‑Fi” script, **≥80%** of runs trigger a tray hint within **3 minutes** of sustained stress.
- **SC-003**: In a controlled “clean Wi‑Fi” script, **≤1** network-quality tray hint per **30 minutes**.
- **SC-004**: Moderated users correctly paraphrase that hints mean **“network may be busy”** not **“app is broken”** (comprehension check on hint text).

## Assumptions

- Sender library exposes cumulative replay counters on the active realtime sender (validated in research).
- Thresholds are tuned on a home LAN with HomePod mini or Apple TV; documented in contract for QA adjustment.
- v1 does not add a Settings graph; tray + log only.
- Session summary may append `health_network_stats=` count rather than full rate history.