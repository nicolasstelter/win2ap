# Feature Specification: iPhone-Like Auto-Streaming

**Feature Branch**: `006-iphone-like-auto-stream`

**Created**: 2025-12-29

**Status**: Draft

**Input**: User description: "the program must calibrate itself and simply work like when im using my iphone to stream"

**Consolidates**: [001-stream-quality-settings](../001-stream-quality-settings/spec.md) (playback delay and quality choices) and [002-iphone-stream-stability](../002-iphone-stream-stability/spec.md) (comparative stability and session reliability) into one product outcome: **no manual tuning required for typical users**, with optional controls when someone wants sync or a stronger stability/fidelity lean.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Tap-equivalent streaming that stays smooth (Priority: P1)

A user streams Windows audio to the same Apple TV or HomePod they use with an iPhone. They start streaming from the tray or CLI and listen for music, video sound, or games. Playback stays continuous under typical home Wi‑Fi—no recurring skips, stutters, or long silent gaps—and **feels as dependable as picking AirPlay on an iPhone**, without opening advanced settings or documentation.

**Why this priority**: Continuous, trustworthy playback is what users mean by “just works”; anything else breaks the iPhone mental model.

**Independent Test**: On a documented reference setup (receiver, PC, Wi‑Fi), stream the same content for 30 minutes with **factory defaults only** and count audible interruptions; run the same test from an iPhone to the same receiver; win2ap must perform no worse. Repeat on a second home network if available.

**Acceptance Scenarios**:

1. **Given** a paired receiver on a typical home LAN, **When** the user starts streaming with product defaults and plays varied audio for 30 minutes, **Then** audible dropouts are **no more frequent** than iPhone AirPlay for the same content and network.
2. **Given** an active default stream, **When** brief Wi‑Fi contention occurs (e.g., another device starts a large download), **Then** playback **recovers on its own** without rebooting the PC or restarting the whole app, within a timeframe comparable to iPhone on the same event.
3. **Given** an active stream, **When** the user changes system volume or switches between common audio sources (browser, music app, game), **Then** playback on the receiver continues unless Windows legitimately has no audio output (user is told if the stream stops for that reason).

---

### User Story 2 - Self-calibration so each PC “learns” how to stream (Priority: P1)

A user installs win2ap once. The product **adjusts its own buffering and timing** for this machine’s audio path and their usual network conditions. Across sessions, streaming **gets more reliable** without the user entering buffer sizes, environment variables, or trial-and-error values. Calibration is **invisible**: no jargon dialogs—at most a brief “optimizing playback” style status if something is still settling on first start.

**Why this priority**: “Calibrate itself” is explicit in the request; iPhone behavior is per-device adaptive, not one global manual preset.

**Independent Test**: On a fresh user profile, complete three separate 15-minute streams on the same PC over two days (or after a deliberate mild network change). Measure dropout rate on stream 3 versus stream 1; stream 3 must be **no worse** than stream 1 and should meet the comparative iPhone bar. User never touches delay or quality settings during the test.

**Acceptance Scenarios**:

1. **Given** a new installation with no custom settings, **When** the user completes several streaming sessions on the same PC, **Then** the product **retains learned calibration** and applies it on the next start without user action.
2. **Given** calibration has run on this PC, **When** the user starts streaming after a normal reboot, **Then** time-to-audible and stability are **at least as good** as the first session on that machine (no “every cold start is a bad day”).
3. **Given** measurably worse conditions (e.g., busier Wi‑Fi than the previous session), **When** playback stress appears, **Then** the product **temporarily increases cushion** to protect audio and **relaxes** when conditions calm, without asking the user to pick a new preset.
4. **Given** calibration or adaptation is in progress at stream start, **When** audio becomes audible, **Then** the user is **not required** to confirm technical parameters; streaming is usable within the same time bounds as User Story 3.

---

### User Story 3 - Fast, boring session start (Priority: P2)

Throughout the day the user starts and stops streaming. Each time they pick a receiver, audio should become audible **within a few seconds**, like Control Center AirPlay—no repeated PIN prompts after pairing, no mysterious “stuck” states that only a reboot fixes.

**Why this priority**: Slow or flaky bring-up destroys trust even when long sessions would be fine.

**Independent Test**: Cold-start stream 10 times in a row to a paired receiver; measure time-to-audible and success rate; compare to 10 iPhone starts to the same receiver.

**Acceptance Scenarios**:

1. **Given** a previously paired receiver, **When** the user starts a new stream, **Then** audio is audible within a **few seconds** consistent with iPhone on the same hardware.
2. **Given** a stream that ended normally, **When** the user starts again within minutes, **Then** the session succeeds **without re-pairing** and without manual cache or process cleanup.
3. **Given** the receiver was briefly unreachable (sleep, network glitch), **When** it is available again, **Then** the product offers a **clear retry or restart path** and does not leave the PC in a broken state.

---

### User Story 4 - Simple optional controls when needed (Priority: P3)

Most users never open settings. When someone needs **lip-sync with TV video** or wants to **bias toward smoother or richer sound**, they use **plain-language choices** (playback delay and a small set of quality intents)—the same ideas as stream quality settings—not expert knobs. **Auto-calibration remains on** for stability presets; the fidelity-oriented choice may trade a little extra responsiveness for sound priority, as described in help text.

**Why this priority**: Consolidates prior specs without forcing power users to lose control; defaults must not depend on these controls.

**Independent Test**: Locate delay and quality choices in under two minutes (moderated script). Change delay high vs low and confirm perceived timing shift on the next stream. Confirm CLI and tray share the same saved preferences unless the user overrides one run.

**Acceptance Scenarios**:

1. **Given** the user sets a supported playback delay and starts a new stream, **Then** timing on the receiver reflects that choice compared to default.
2. **Given** saved delay and quality intent, **When** the user restarts the app and streams, **Then** those choices apply automatically.
3. **Given** invalid delay input, **When** the user tries to save, **Then** they see a **clear message** and invalid values are not stored.
4. **Given** settings changed while streaming, **When** the user saves, **Then** they are told if a **stream restart** is needed for the change to take effect.

---

### Edge Cases

- New user, no calibration history: defaults must still pass the 15-minute comparative acceptance script on the reference home network.
- User clears or corrupts settings: fall back to safe factory defaults, optionally one visible warning; calibration may rebuild over subsequent sessions.
- User overrides delay or quality while auto-calibration is active: **saved user choices win** for delay and fidelity vs stability intent; calibration still optimizes within that intent.
- Wi‑Fi change or VPN toggle mid-stream: graceful notice and controlled stop or recovery, not endless glitching.
- PC load too high to deliver real-time audio: clear warning; do not pretend iPhone parity is possible on an overloaded machine.
- Network worse than iPhone can handle: both may fail; product **fails clearly**, not silent infinite stutter.
- Sessions of 2+ hours: no gradual degradation (micro-stutters, worsening gaps) that iPhone does not show in the same test.
- 20+ rapid start/stop cycles: stability must not progressively worsen.
- Extreme delay values: rejected or clamped with explanation before save.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: With **factory defaults only**, the product MUST deliver continuous AirPlay audio on a reference home LAN such that **audible dropouts in 30 minutes** are **no more frequent** than iPhone AirPlay for the same content, receiver, and network.
- **FR-002**: The product MUST **recover from transient network congestion** during an active session without requiring PC reboot or manual cache clearing when iPhone recovers under the same event.
- **FR-003**: The product MUST **self-calibrate**: observe capture and playback health during sessions and **persist per-machine learnings** so later streams on that PC start from improved baseline timing/cushion without user configuration.
- **FR-004**: The product MUST **adapt during a session** when stress is detected (e.g., gaps, underruns, chronic low-buffer playout, reconnect pressure) by **increasing playback cushion temporarily** and **stepping down** after sustained stable playback, without user intervention, except when the user has chosen a fidelity-first intent that explicitly accepts less adaptation (documented in preset help). On VB-Cable profiles, rising `underrun_low` / low stash with lagging `stash_min` MUST correlate with tier or in-session `machine_extra` increases visible in `stream_pulse` within a few minutes.
- **FR-005**: The product MUST achieve **time-to-audible** on stream start **perceptually comparable** to iPhone after pairing (no systematic multi-minute waits).
- **FR-006**: The product MUST maintain **session continuity** for common Windows volume and audio-source changes unless there is legitimately no audio to send.
- **FR-007**: The product MUST expose **optional** user-facing **playback delay** (bounded range, meaningful units) and **quality intent presets** (at minimum: balanced default, higher fidelity, higher stability) in the tray and CLI, with shared persistence; **typical users MUST NOT need these** to meet FR-001 on the reference network.
- **FR-008**: The product MUST ship a **documented comparative acceptance procedure** (QA and knowledgeable users) measuring dropout count, recovery after mild induced congestion, cold-start success, and time-to-audible—iPhone vs win2ap on the same hardware and network.
- **FR-009**: When playback cannot be kept stable, the product MUST show **clear status** (tray/CLI and human-readable session log) for degradation, end, or retry—never indefinite silent glitching.
- **FR-010**: **Twenty consecutive** start/stop cycles on the reference setup MUST NOT progressively worsen stability.
- **FR-011**: Streams of **at least two hours** on the reference setup MUST remain no worse than iPhone for the same test content and network.
- **FR-012**: Invalid delay or quality inputs MUST be blocked or corrected with clear messaging; settings changes during an active stream MUST NOT corrupt the session.

### Key Entities *(include if feature involves data)*

- **Calibration profile**: Per-machine remembered adjustments that improve baseline streaming for that PC (learned across sessions; invisible to casual users).
- **Session adaptation state**: Short-lived increases or decreases to playback cushion during the current stream based on observed stress and recovery (not user-editable as raw numbers).
- **Streaming preferences**: Optional user choices—playback delay and quality intent—persisted for the Windows user profile.
- **Quality intent**: Named user-facing profile (balanced, fidelity, stability) describing tradeoffs in plain language, not raw encoder parameters.
- **Stability benchmark**: Documented side-by-side procedure versus iPhone with pass/fail thresholds and observation checklist.
- **Stream health episode**: User-audible glitch, dropout, disconnect, or recovery, with coarse type and timestamp for logs and benchmarks.
- **Reference environment**: Named receiver, PC class, Wi‑Fi conditions, and test media for repeatable acceptance.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: On the reference environment, **100%** of comparative 30-minute trials with **defaults only** show win2ap **dropout count ≤ iPhone** for the same scripted content and network.
- **SC-002**: On the reference environment, **≥ 95%** of 10 consecutive cold starts reach audible playback within **10 seconds**, matching or beating iPhone in the same trial series.
- **SC-003**: After a standardized mild congestion event in the benchmark, **≥ 90%** of win2ap sessions return to stable playback within **5 seconds** without user restart when iPhone also recovers.
- **SC-004**: Fresh profile, three sessions over two days **without manual tuning**: session 3 dropout rate **≤ session 1** and session 3 meets the SC-001 bar versus iPhone.
- **SC-005**: **≥ 80%** of moderated participants rate stability as **“same as iPhone” or better** for a 15-minute mixed-use session on their home Wi‑Fi using defaults only.
- **SC-006**: **≥ 90%** of test participants can find and change delay and quality intent in **under two minutes** when asked (optional controls).
- **SC-007**: Persisted optional preferences survive **10 consecutive app restarts** with no drift.
- **SC-008**: A knowledgeable user can run the full comparative benchmark and interpret results in **under 45 minutes** without source access.

## Assumptions

- “Like iPhone” means **native AirPlay audio** to AirPlay 2-class receivers on a **local network**; screen mirroring A/V sync is out of scope except where **optional playback delay** helps lip-sync with video.
- iPhone is a **behavioral reference**, not a requirement to copy proprietary Apple internals; success is **user-observable** in comparative tests.
- Self-calibration and in-session adaptation are **automatic**; users are not shown buffer-size sliders or internal metric names in normal UI.
- Optional delay and quality intents remain the **user-facing tuning layer**; auto-calibration optimizes within those intents and factory defaults.
- Fair comparison uses the same receiver, Wi‑Fi segment, and matched content; extreme networks where iPhone also fails are out of scope for “parity” but must fail clearly.
- Scope is **Windows system audio to AirPlay** via win2ap; changing receiver firmware or non-AirPlay protocols is out of scope.
- Prior numbered specs **001** and **002** remain historical design artifacts; new planning and acceptance for “calibrate and simply work” trace to **this** spec.