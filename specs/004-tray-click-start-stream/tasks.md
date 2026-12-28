---
description: "Task list for tray left-click start streaming"
---

# Tasks: Tray Left-Click Start Streaming

**Input**: Design documents from `/specs/004-tray-click-start-stream/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Not requested — manual quickstart only

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Align feature pointer and verify build

- [x] T001 Confirm `.specify/feature.json` points at `specs/004-tray-click-start-stream`
- [x] T002 Verify `cargo build -p win2ap` succeeds before changes

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Shared quick-start helper used by click and menu paths

**Checkpoint**: Foundation ready — user story handlers can call `quick_start_stream`

- [x] T003 Implement `quick_start_stream` in `crates/win2ap/src/tray.rs` per `specs/004-tray-click-start-stream/contracts/tray-primary-action.md` (FR-002 order; FR-005 `is_active()` guard)

---

## Phase 3: User Story 1 — One-click start (Priority: P1) MVP

**Goal**: Left-click starts streaming when idle with remembered or sole receiver.

**Independent Test**: quickstart.md US1 scenarios

- [x] T004 [US1] Handle `TrayIconEvent::Click` (`MouseButton::Left`, `MouseButtonState::Up`) → `quick_start_stream` in `crates/win2ap/src/tray.rs`
- [x] T005 [US1] Wire remembered-receiver and sole-receiver branches to existing `start_stream` in `crates/win2ap/src/tray.rs`

**Checkpoint**: User Story 1 independently testable

---

## Phase 4: User Story 2 — Feedback when start impossible (Priority: P2)

**Goal**: No receivers, ambiguous targets, or scanning show clear status/balloon.

**Independent Test**: quickstart.md US2 scenarios

- [x] T006 [US2] On empty receiver list: set status `No AirPlay receivers found — try Refresh` and `balloon` in `crates/win2ap/src/tray.rs`
- [x] T007 [US2] On multiple receivers without `last_receiver_host`: set status `Choose a receiver from Stream to…` and `balloon` in `crates/win2ap/src/tray.rs`
- [x] T008 [US2] When `state.status` starts with `Scanning`: feedback without starting in `crates/win2ap/src/tray.rs`

**Checkpoint**: User Story 2 independently testable

---

## Phase 5: User Story 3 — Menu unchanged; no stop on primary click (Priority: P3)

**Goal**: Right-click menu intact; left-click while streaming no-ops; double-click does not stop.

**Independent Test**: quickstart.md US3 scenarios

- [x] T009 [US3] Early-return in `quick_start_stream` when `session.is_active()` in `crates/win2ap/src/tray.rs`
- [x] T010 [US3] Replace double-click stop toggle with `quick_start_stream` (start-only) in `crates/win2ap/src/tray.rs`

**Checkpoint**: User Story 3 independently testable

---

## Phase 6: Polish & Cross-Cutting Concerns

- [x] T011 [P] Add tray left-click note to `README.md` if tray usage section exists
- [x] T012 Run `cargo clippy -p win2ap -- -D warnings` and manual steps in `specs/004-tray-click-start-stream/quickstart.md`

---

## Dependencies & Execution Order

- Phase 2 blocks Phases 3–5
- US1 → US2 can be same PR in `tray.rs` (sequential in file)
- US3 after US1 helper exists

## Parallel Opportunities

- T011 can run in parallel with T003–T010 (different file)

## MVP Scope

Phases 1–3 (through T005) deliver core left-click start.

## Implementation Strategy

1. T003 helper → T004–T005 click wiring (MVP)
2. T006–T008 feedback paths
3. T009–T010 active guard + double-click alignment
4. T011–T012 validate

## Phase 7: Convergence

- [x] T013 In `quick_start_stream`, use remembered receiver only when `last_receiver_host`/`last_receiver_port` match an entry in `state.receivers`; otherwise fall through to sole-receiver or ambiguous-target feedback per FR-002 (`partial`)
- [x] T014 Treat in-flight connect (`status` starts with `Connecting`) like an active session: `quick_start_stream` must no-op and must not spawn a second `start_stream` thread per FR-005 and SC-004 (`partial`)
- [x] T015 On stream start failure after left-click, reset tray `status` to a recoverable idle message (e.g. re-run post-refresh status logic) and `rebuild_tray_menu` on the UI thread per FR-009 (`partial`)
- [x] T016 When quick-start cannot proceed, set tray tooltip to the feedback `status` (or truncated) instead of only `TOOLTIP_IDLE`, so left-click users see guidance without opening the menu per FR-004 and US2 (`partial`)