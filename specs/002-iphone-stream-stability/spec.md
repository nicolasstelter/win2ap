# Feature Specification: iPhone-Parity Streaming Stability

**Feature Branch**: `002-iphone-stream-stability`

**Created**: 2026-12-26

**Status**: Draft

**Input**: User description: "i want the same streaming stability as if i stream from my iphone."

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Continuous listening without dropouts (Priority: P1)

A user streams Windows system audio to the same Apple TV or HomePod they normally use with an iPhone. They listen for an extended period (music, video sound, games) and expect playback to stay continuous—no recurring skips, stutters, or long silent gaps—under typical home Wi‑Fi conditions where iPhone AirPlay already sounds solid.

**Why this priority**: Dropouts and glitches are the primary gap users notice when comparing PC streaming to “it just works” from an iPhone.

**Independent Test**: On a reference setup (documented receiver, PC, and Wi‑Fi), stream the same playlist or looped test tone for 30 minutes with default product settings and count audible interruptions; compare side-by-side with iPhone streaming the same content to the same receiver on the same network.

**Acceptance Scenarios**:

1. **Given** a paired receiver on a typical home LAN, **When** the user starts streaming with product defaults and plays varied audio for 30 minutes, **Then** audible dropouts are no more frequent than when streaming the same content from an iPhone under the same network conditions.
2. **Given** an active stream at default settings, **When** brief Wi‑Fi contention occurs (e.g., another device begins a large download), **Then** playback recovers without requiring the user to restart the stream, and recovery time is comparable to iPhone AirPlay on the same network.
3. **Given** an active stream, **When** the user adjusts system volume or switches between common audio sources (browser, music app, game), **Then** playback on the receiver continues without disconnecting the AirPlay session.

---

### User Story 2 - Reliable session start and reconnect (Priority: P2)

A user starts and stops streaming throughout the day. Each time they choose a receiver, the stream should become audible quickly and remain stable, similar to tapping AirPlay on an iPhone—without repeated PIN prompts (after pairing), mysterious failures, or needing to tweak hidden expert settings.

**Why this priority**: Unstable or slow session bring-up erodes trust even when long sessions would otherwise be fine.

**Independent Test**: Cold-start stream 10 times in a row; measure time-to-audible and success rate; compare to 10 iPhone AirPlay starts to the same receiver.

**Acceptance Scenarios**:

1. **Given** a previously paired receiver, **When** the user starts a new stream, **Then** audio is audible on the receiver within a bounded, user-perceived “few seconds” window consistent with iPhone AirPlay on the same hardware.
2. **Given** a stream that ended normally, **When** the user starts streaming again within minutes, **Then** the session succeeds without re-pairing and without requiring manual cache or process cleanup.
3. **Given** the receiver was briefly unreachable (sleep, network glitch), **When** it becomes available again, **Then** the product offers a clear path to resume streaming (retry or restart) and does not leave the PC in a broken state that only a reboot fixes.

---

### User Story 3 - Stability without being an expert (Priority: P3)

A user does not want to learn buffer sizes, environment variables, or trial-and-error presets. Out of the box—or with the same simple “streaming quality” choices already exposed in the tray—they should reach iPhone-like stability on their network without searching documentation.

**Why this priority**: The request is explicitly about matching iPhone experience, which does not require manual tuning for most users.

**Independent Test**: New user profile (default settings only): complete a scripted listening session and a comparative A/B with iPhone; participant rates stability as “as good as iPhone” or better.

**Acceptance Scenarios**:

1. **Given** a new installation with no custom settings, **When** the user streams on a reference home network, **Then** stability is acceptable per comparative test against iPhone (no worse than iPhone for dropout rate in a 15-minute acceptance script).
2. **Given** the user selects the stability-oriented quality preset from existing streaming settings, **When** they stream on a congested network, **Then** interruptions are reduced versus default presets and approach iPhone behavior on that same network.
3. **Given** the user is not using CLI overrides or expert environment tuning, **When** they report a stability problem, **Then** in-app guidance and stream logs contain enough human-readable session context (duration, preset, delay choice, reconnect events) to diagnose without exposing internal implementation codes.

---

### Edge Cases

- User changes Wi‑Fi access point or VPN while streaming: product degrades gracefully (clear notice, controlled stop or recovery) rather than silent failure or endless glitching.
- PC CPU or disk load spikes during streaming: playback stability should not be materially worse than iPhone under the same network unless the PC is genuinely unable to deliver audio in real time (user sees a clear warning).
- Receiver firmware update or temporary sleep: user understands whether to wake the receiver or restart streaming; pairing data remains valid.
- Very poor network (packet loss sustained above what iPhone also cannot handle): both iPhone and win2ap may fail; product must fail clearly, not stutter indefinitely without explanation.
- Long sessions (2+ hours): no gradual drift into constant micro-stutters or memory-related degradation that iPhone does not exhibit in the same test.
- Multiple rapid stream start/stop cycles: no resource leak that worsens stability on the Nth session.
- User already tuned delay/quality via existing settings: tuning remains available and documented precedence applies; this feature does not remove control, it raises the default ceiling.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The product MUST deliver **continuous AirPlay audio** on a reference home LAN such that **audible dropouts during a 30-minute session** are **no more frequent** than iPhone AirPlay streaming the same content to the same receiver on the same network, using product default settings.
- **FR-002**: The product MUST **recover from transient network congestion** during an active session without requiring the user to reboot the PC, kill background processes, or manually clear caches, when iPhone AirPlay recovers under the same congestion event.
- **FR-003**: The product MUST maintain **session continuity** when the user changes common Windows audio sources or system volume, except when the audio subsystem legitimately stops producing output (user is informed if the stream ends for that reason).
- **FR-004**: The product MUST achieve **time-to-audible** on stream start that is **perceptually comparable** to iPhone AirPlay on the same receiver after pairing is established (no systematic multi-minute waits).
- **FR-005**: The product MUST provide a **defined comparative acceptance procedure** (documented for QA and power users) that pits win2ap against iPhone on the same hardware and network, measuring dropout count, recovery after induced congestion, and session success rate.
- **FR-006**: Default configuration for new users MUST be sufficient to pass the comparative acceptance procedure on the reference setup without expert tuning.
- **FR-007**: Existing user-facing **playback delay and quality preset** controls MUST remain available; improved stability MUST NOT depend on hidden expert-only configuration for typical users.
- **FR-008**: When stability cannot be maintained, the product MUST **surface clear, user-visible status** (tray/CLI message and human-readable stream log entries) indicating stream health degradation, session end, or need to retry—never indefinite silent glitching.
- **FR-009**: Repeated start/stop streaming cycles MUST NOT progressively worsen stability across at least **20 consecutive** session cycles in acceptance testing on the reference setup.
- **FR-010**: Long-running streams MUST remain stable for at least **2 hours** on the reference setup with dropout behavior still no worse than iPhone for the same test content and network.

### Key Entities *(include if feature involves data)*

- **Stability benchmark**: A documented test harness comparing iPhone AirPlay vs win2ap (same receiver, network, content, duration, optional induced congestion)—includes pass/fail thresholds and observation checklist.
- **Stream health episode**: A user-audible glitch, dropout, or recovery event during a session, with coarse classification (e.g., brief gap, sustained silence, disconnect) and timestamp for logs and benchmarks.
- **Reference environment**: Named receiver model, PC class, Wi‑Fi conditions, and test media used for repeatable acceptance (updated when hardware changes, not per-user).
- **Effective streaming profile**: User’s delay and quality preset choices for a session (from existing streaming preferences), used when interpreting stability results.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the reference environment, **100%** of comparative 30-minute trials show **win2ap dropout count ≤ iPhone dropout count** for the same scripted content and network conditions, with product defaults.
- **SC-002**: On the reference environment, **≥ 95%** of 10 consecutive cold stream starts reach audible playback within **10 seconds** after the user initiates streaming, matching or beating iPhone start times in the same trial series.
- **SC-003**: After a standardized mild congestion event (defined in the benchmark), **≥ 90%** of win2ap sessions return to stable playback within **5 seconds** without user restart, when iPhone also recovers in that scenario.
- **SC-004**: In moderated user testing, **≥ 80%** of participants rate win2ap stability as **“same as iPhone” or better** for a 15-minute mixed-use session (music + system sounds) on their own home Wi‑Fi, without using expert settings.
- **SC-005**: Support burden: documented comparative procedure allows a knowledgeable user to verify parity in **under 45 minutes** without source code access; stability-related “works on iPhone but not PC” reports include actionable log context in **100%** of reproduced internal test cases.

## Assumptions

- “Streaming from iPhone” means **native Apple AirPlay audio** to the same class of AirPlay 2 receivers (Apple TV, HomePod, etc.) on a **local network**, not screen mirroring with separate video sync requirements (though reasonable A/V lip-sync remains in scope via existing delay settings).
- Comparison is **fair**: same physical receiver, same Wi‑Fi segment, similar distance to access point, and content matched as closely as practical (same track, comparable loudness).
- iPhone is a **behavioral reference**, not a requirement to replicate proprietary Apple internals; success is defined by **user-observable stability outcomes** in comparative testing.
- Existing features for **playback delay** and **quality presets** (stream quality settings) remain the user-facing tuning layer; this feature raises baseline behavior and may refine preset effectiveness but does not replace user control.
- Extreme networks where iPhone AirPlay also fails are out of scope for “parity”; the product must still fail clearly.
- Scope is **Windows system audio to AirPlay** via win2ap; changing receiver firmware or non-AirPlay protocols is out of scope.
- Hardware meeting existing win2ap requirements (.NET/Node capture path) is capable of real-time audio if CPU is not saturated; stability work targets streaming pipeline and session behavior, not supporting unsupported legacy Windows versions.