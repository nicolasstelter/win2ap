---
description: "Task list for iPhone-like auto-streaming"
---

# Tasks: iPhone-Like Auto-Streaming

**Input**: Design documents from `/specs/006-iphone-like-auto-stream/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, quickstart.md

**Tests**: Unit tests only where they lock calibration/settings behavior (no full TDD mandate).

**Organization**: By user story (US1–US4); core streaming logic largely exists in Rust — tasks focus on gaps, UX, and acceptance docs.

## Format: `[ID] [P?] [Story] Description`

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Align on contracts and verify baseline build

- [x] T001 Review `specs/006-iphone-like-auto-stream/contracts/` and `quickstart.md` against current Rust layout in `crates/win2ap-core` and `crates/win2ap`
- [x] T002 Run `cargo test -p win2ap-core` and `cargo test -p win2ap` from repo root; note baseline pass before changes

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Settings and calibration persistence match `data-model.md` and `contracts/settings-schema.json`

**Checkpoint**: Foundation ready — user story work can begin

- [x] T003 [P] Add `stabilityCalibration` JSON roundtrip test (`recommendedExtraPrebufferFrames` 0..=6, camelCase) in `crates/win2ap-core/src/settings.rs`
- [x] T004 Clamp `stability_calibration.recommended_extra_prebuffer_frames` to **0..=6** on `AppSettings::normalize()` in `crates/win2ap-core/src/settings.rs`
- [x] T005 [P] Add `normalize()` call for `stability_calibration.recommended_extra_prebuffer_frames` clamp test in `crates/win2ap-core/src/settings.rs`

---

## Phase 3: User Story 1 — Tap-equivalent streaming (Priority: P1) MVP

**Goal**: Continuous playback, self-recovery messaging, health observability (FR-001, FR-002, FR-009)

**Independent Test**: 15 min default stream; compare glitches to iPhone (`quickstart.md` §3)

### Implementation for User Story 1

- [x] T006 [US1] Update stream-error tray balloon in `crates/win2ap/src/tray.rs` to prioritize stop→start retry (iPhone-like) before suggesting Smooth/delay
- [x] T007 [P] [US1] Confirm `crates/win2ap-core/src/health.rs` maps `give_up`, `disconnect`, `reconnecting` per `specs/006-iphone-like-auto-stream/contracts/stream-health-log.md` (adjust copy if gaps)

**Checkpoint**: User Story 1 messaging and health contract alignment

---

## Phase 4: User Story 2 — Self-calibration (Priority: P1)

**Goal**: Per-machine learning visible in logs only; persists across sessions (FR-003, FR-004)

**Independent Test**: Two sessions without settings changes; `settings.json` `stabilityCalibration` updates; log shows persisted extra (`quickstart.md` §1)

### Implementation for User Story 2

- [x] T008 [US2] On session stop in `crates/win2ap-core/src/session.rs`, log human-readable line when `recommended_extra_prebuffer_frames` changes after `apply_session_result` (e.g. `Stability calibration: updated extra_prebuffer_frames=N`)
- [x] T009 [P] [US2] Add unit test in `crates/win2ap-core/src/session.rs` or `calibration.rs` that stressed metrics increment extra and healthy session decays (extend existing calibration tests if needed)

**Checkpoint**: User Story 2 learn/persist path documented in logs + tests

---

## Phase 5: User Story 3 — Fast session start (Priority: P2)

**Goal**: Reliable bring-up and retry path (FR-005, FR-006)

**Independent Test**: Benchmark Procedure B (`contracts/stability-benchmark.md`)

### Implementation for User Story 3

- [x] T010 [US3] Ensure session start logs `stream profile:` and calibration lines in `crates/win2ap-core/src/session.rs` include `stability_adapt` for defaults (audit only; fix log gaps if missing)

**Checkpoint**: User Story 3 start telemetry complete

---

## Phase 6: User Story 4 — Optional controls (Priority: P3)

**Goal**: Plain-language delay/preset UI; fidelity vs adaptation help (FR-007, FR-012)

**Independent Test**: Find and change delay/preset in &lt;2 min; restart notice while streaming (`quickstart.md` §7)

### Implementation for User Story 4

- [x] T011 [US4] Add preset descriptions (balanced auto-tunes; fidelity = less adaptation; stable = max cushion) and playback-delay help in `crates/win2ap/src/ui/settings.rs` under Streaming section
- [x] T012 [US4] Strengthen streaming-active save notice in `crates/win2ap/src/ui/settings.rs`: quality/delay apply on **next stream start** (FR-012 messaging)

**Checkpoint**: User Story 4 UI matches spec optional-controls story

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Docs and validation entry points for spec 006

- [x] T013 [P] Point stability benchmark to `specs/006-iphone-like-auto-stream/contracts/stability-benchmark.md` and mention auto-calibration in `README.md`
- [x] T014 [P] Add `006-iphone-like-auto-stream` validation pointer in `specs/README.md`
- [x] T015 Run `cargo test -p win2ap-core` and `cargo build --release -p win2ap` after all changes; record pass in this file notes section

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (1)** → **Foundational (2)** → **US1/US2 (P1)** → **US3 (P2)** → **US4 (P3)** → **Polish (7)**

### User Story Dependencies

- **US1** and **US2** can proceed in parallel after Phase 2 (different files)
- **US3** depends on session logging from US2 only for ordering preference, not blocking
- **US4** independent of US1–US3 after Phase 2

### Parallel Opportunities

- T003 + T005 (settings tests)
- T007 + T009 (health vs calibration tests)
- T013 + T014 (docs)

---

## Parallel Example: User Story 1 + 2

```text
T007 [P] [US1] health.rs tray copy audit
T009 [P] [US2] calibration unit tests
```

---

## Implementation Strategy

### MVP First (User Stories 1 + 2)

1. Complete Phases 1–2
2. Complete US1 + US2 (smooth defaults + calibration persist)
3. **STOP and VALIDATE** with `quickstart.md` §1–§3

### Incremental Delivery

4. US3 start telemetry → US4 settings copy → Polish README

---

## Notes

- JSON keys: `streamingQualityPreset`, `playbackDelayMs`, `stabilityCalibration` per data-model.md
- Preset enum: `balanced` | `fidelity` | `stable`; delay **30–500** ms
- Do not expose `recommendedExtraPrebufferFrames` in settings UI
- **T015 (2025-12-29)**: `cargo test -p win2ap-core -p win2ap` — 85 tests passed; `cargo build --release -p win2ap` succeeded