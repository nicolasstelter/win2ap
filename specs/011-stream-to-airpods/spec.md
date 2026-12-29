# Feature Specification: Stream to AirPods (Personal Listening)

**Feature Branch**: `011-stream-to-airpods`

**Created**: 2026-12-29

**Status**: Draft

**Input**: User description: "I wanna stream to my AirPods."

**Related**: [006-iphone-like-auto-stream](../006-iphone-like-auto-stream/spec.md) (reliable playback and calibration); [001-stream-quality-settings](../001-stream-quality-settings/spec.md) (delay and quality intents); [008-multi-room-airplay](../008-multi-room-airplay/spec.md) (AirPods are a single personal receiver, not multi-room).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Hear the PC in my AirPods like AirPlay on iPhone (Priority: P1)

A Windows user wears AirPods (or similar Apple personal listening devices) and wants **the same system audio** they would send to a HomePod or Apple TV—music, browser, calls, games—**in the headphones**, without juggling cables or duplicate apps. They open win2ap, pick their AirPods from the receiver list, start streaming, and hear the PC within a few seconds with continuous playback under typical home Wi‑Fi.

**Why this priority**: This is the core outcome behind “stream to my AirPods”; everything else is polish or education.

**Independent Test**: On a home LAN where the AirPods (or equivalent personal receiver) appear as a selectable AirPlay target, pair once, stream 20 minutes of mixed content with product defaults, and confirm audible output in the headphones with no more frequent dropouts than streaming to a reference HomePod or Apple TV on the same network.

**Acceptance Scenarios**:

1. **Given** AirPods that advertise as an AirPlay receiver on the same LAN as the PC, **When** the user selects them and starts streaming, **Then** Windows system audio plays in the AirPods within a few seconds.
2. **Given** a previously paired AirPods receiver, **When** the user starts streaming again, **Then** audio starts **without repeating the full pairing flow** unless trust was reset on the Apple side.
3. **Given** an active stream to AirPods, **When** the user switches between common PC audio sources (browser, music app, game), **Then** playback in the headphones continues unless Windows has no audio to capture, in which case the user sees a clear reason.

---

### User Story 2 - Personal listening tuned for headphones (Priority: P2)

The user expects **lower perceived lag** and comfortable volume when listening on earbuds or over-ear AirPods—not the same “fill the room” intent as a HomePod. They do not want to read technical buffer documentation; the product should **default to a headphone-friendly experience** while still allowing the existing plain-language quality choices when someone wants smoother or more responsive playback.

**Why this priority**: Headphone listening is more sensitive to latency and sudden level changes than living-room speakers; without tuning, users blame the product even when the network is fine.

**Independent Test**: Compare default start-to-audible time and subjectively perceived lip-sync delay (speech or UI sounds) for the same PC content streaming to AirPods versus a TV speaker at default presets; AirPods path must be **no worse than room speaker** on the same network and must offer an optional lower-delay intent that reduces perceived lag on the next session.

**Acceptance Scenarios**:

1. **Given** the user selects an AirPods-class receiver, **When** they start streaming with defaults, **Then** the product applies a **personal listening profile** (responsive timing bias and sensible volume behavior) without extra setup steps.
2. **Given** personal listening defaults, **When** the user chooses a smoother quality intent before streaming, **Then** playback favors stability over minimal delay on the **next** stream start, with a short explanation that headphones may feel slightly behind live PC audio.
3. **Given** multi-room is available elsewhere in the product, **When** the user targets AirPods only, **Then** the flow stays **single-receiver simple** (no requirement to configure room groups).

---

### User Story 3 - Clear path when AirPods do not show up (Priority: P2)

Many Windows users pair AirPods **only over Bluetooth**, so they **do not appear** in the AirPlay receiver list. The user still expects honest guidance: what win2ap can do (LAN AirPlay receivers) versus what to do for Bluetooth headphones (Windows sound output), without feeling misled into thinking AirPlay and Bluetooth are the same thing.

**Why this priority**: “Stream to AirPods” is a common request that fails silently today if discovery lists only Apple TVs and HomePods; clear messaging prevents abandoned installs and support churn.

**Independent Test**: On a PC with AirPods connected via Bluetooth only (no AirPlay advertisement), open discovery / Stream to… and confirm the product surfaces **actionable guidance** within one screen; moderated users can state whether AirPods will work with win2ap on that setup.

**Acceptance Scenarios**:

1. **Given** no AirPlay-capable personal receiver on the LAN, **When** the user searches for AirPods in win2ap, **Then** they see plain language that **win2ap streams to AirPlay receivers on the network**, and Bluetooth-only AirPods must be used via **Windows playback to the headphones** (not through this AirPlay send path).
2. **Given** the user owns both a room speaker and AirPods, **When** only the room speaker appears in discovery, **Then** help text explains that **AirPods may appear when connected through an Apple device or receiver that forwards AirPlay**, and lists the most common home setups without jargon.
3. **Given** guidance is shown, **When** the user dismisses it, **Then** the product does not nag on every click unless they explicitly ask for help again.

---

### User Story 4 - Start and stop without breaking room streaming habits (Priority: P3)

The user sometimes streams to the TV and sometimes to AirPods. Tray and CLI flows should treat AirPods as **just another saved receiver**—same start/stop, same mute and routing preferences—so switching targets does not require reinstalling or clearing pairings for other devices.

**Why this priority**: Personal listening is intermittent; friction when switching receivers undermines daily use.

**Independent Test**: Alternate 10 times between a paired TV and paired AirPods receiver (start, stop, start); success rate and time-to-audible must match existing single-receiver behavior documented for the tray feature.

**Acceptance Scenarios**:

1. **Given** paired TV and paired AirPods, **When** the user picks AirPods in Stream to… and starts, **Then** the previous receiver stops if policy is single active stream, and AirPods become the active target with saved preferences applied.
2. **Given** the user last streamed to AirPods, **When** they left-click tray start, **Then** streaming resumes to AirPods without re-selecting from the list.
3. **Given** streaming to AirPods, **When** the user stops, **Then** Windows audio routing returns to normal according to existing capture mode rules (virtual cable or loopback), same as stopping to any other receiver.

---

### Edge Cases

- AirPods appear intermittently (case open/close, switching between iPhone and PC network): discovery list refreshes; stale targets are labeled unavailable instead of failing mysteriously.
- User starts stream while AirPods are on another Apple device’s output: user sees that the receiver is busy or unavailable and how to hand off audio on the Apple side.
- Very low receiver battery or firmware sleep: stream fails with retry guidance, not endless silence.
- User enables multi-room and includes AirPods with room speakers: product warns that **lip-sync between ears and room is not guaranteed**; user can confirm or drop room speakers.
- PIN pairing on a headless or phone-only AirPods path: pairing instructions reference where the user will see the code (companion screen or audio cue), consistent with other receivers.
- VPN or guest Wi‑Fi isolates mDNS: discovery empty; troubleshooting points to same-LAN requirement as existing product docs.
- User expects microphone / bidirectional call routing: out of scope for send-only streaming; scope boundary stated if they enable related receive features elsewhere.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: When a user’s AirPods (or equivalent Apple personal listening device) **advertise as an AirPlay receiver** on the same LAN, the product MUST allow **discovery, pairing, and streaming** with the same trust model as other receivers.
- **FR-002**: Streaming to a classified **personal listening receiver** MUST deliver **continuous system audio** under typical home LAN conditions, with dropout frequency **no worse** than streaming to a reference room speaker on the same PC and network for a 20-minute mixed-content test.
- **FR-003**: For personal listening receivers, the product MUST apply a **default profile** biased toward **responsive playback** (lower perceived delay than room-default presets) while remaining within supported delay bounds; users MUST still be able to choose smoother or fidelity-biased intents before streaming.
- **FR-004**: The product MUST **persist** the personal listening receiver as a named target (user-visible label, remembered volume preference) across sessions on the same Windows profile.
- **FR-005**: Tray and CLI start/stop flows MUST treat AirPods like any other **single paired receiver**, including honoring saved streaming preferences (mute, routing mode, quality intent) unless overridden for one run.
- **FR-006**: When the user’s last successful target was a personal listening receiver, **quick start** (e.g., tray left-click) MUST resume to that receiver without mandatory re-selection.
- **FR-007**: Discovery and Stream to… MUST **identify or badge** personal listening devices differently from room speakers when the product can infer device class from discovery metadata or user rename, so users can find “AirPods” quickly in a busy list.
- **FR-008**: If the user attempts to include personal listening and room speakers in one multi-room session, the product MUST **warn** that synchronized playback across ears and rooms is not guaranteed and require explicit confirmation before starting.
- **FR-009**: When no personal listening receiver appears on the LAN, the product MUST show **plain-language guidance** distinguishing **AirPlay send targets** from **Bluetooth-only headphones on Windows**, including the recommended path for hearing PC audio on Bluetooth AirPods without falsely claiming AirPlay support.
- **FR-010**: On pairing or connection failure specific to a personal receiver (busy, asleep, trust revoked), the product MUST show a **recoverable message** (retry, re-pair, check Apple device handoff) rather than hanging in a silent streaming state.
- **FR-011**: Personal listening streams MUST respect **user mute** and **stop** commands with the same immediacy as other receivers; stopping MUST release capture according to existing single-capture rules.

### Key Entities *(include if feature involves data)*

- **Personal listening receiver**: A paired AirPlay target intended for on-ear or in-ear use; carries display name, device class hint, saved volume, optional per-device quality bias, pairing trust state, and last-seen availability.
- **Personal listening profile**: Default timing and quality intent applied when the active receiver is classified as personal listening; overridable by user’s global or per-run quality choice.
- **Listening guidance**: Dismissible help content tied to discovery empty state or explicit “Why don’t I see my AirPods?” entry; records that the user has seen it to avoid repeat nagging.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On a qualifying home LAN setup (AirPods visible as an AirPlay receiver), **90%** of moderated first-time users complete “find device → hear PC audio in AirPods” in **under 3 minutes** including one-time pairing.
- **SC-002**: On that setup, **95%** of 20-minute default streaming sessions complete with **no more than one** user-visible interruption requiring manual restart, matching room-speaker baseline on the same network.
- **SC-003**: On Bluetooth-only AirPods setups, **90%** of moderated users correctly answer whether win2ap will stream to their headphones **after reading in-product guidance** (without support escalation).
- **SC-004**: Switching between two paired receivers (room speaker and AirPods) **10 times** succeeds **at least 9 times** without re-pairing or clearing application data, with median time-to-audible **under 8 seconds** per start.

## Assumptions

- Users who say “AirPods” usually mean **Apple personal listening hardware** (AirPods, AirPods Pro, AirPods Max, or Beats-branded equivalents in the same ecosystem); the feature generalizes to any **personal-class AirPlay receiver**, not only a specific SKU.
- win2ap remains a **send-to-AirPlay-receiver** product on the LAN; **native Bluetooth audio streaming from Windows to AirPods is out of scope** for this feature—users on Bluetooth-only setups rely on Windows routing for local headphone output.
- AirPods often appear as AirPlay targets only when **connected through an Apple TV, HomePod, Mac, or other Apple relay** on the same network; the spec covers making that path work well, not inventing LAN advertisements Windows cannot see.
- Personal listening uses the **same single-capture** model as today; multi-room including ears plus rooms is optional and honesty about sync limits follows [008-multi-room-airplay](../008-multi-room-airplay/spec.md).
- Factory reliability and calibration expectations from [006-iphone-like-auto-stream](../006-iphone-like-auto-stream/spec.md) apply; this feature adds classification, defaults, and guidance—not a separate protocol stack.
- **Receive mode** (phone → PC speakers) from [010-airplay-receive](../010-airplay-receive/spec.md) is a different direction and is not required for send-to-AirPods unless the user explicitly enables it for other reasons.