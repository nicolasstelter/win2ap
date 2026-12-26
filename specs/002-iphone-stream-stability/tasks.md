---
description: "Task list for iPhone-parity streaming stability"
---

# Tasks: iPhone-Parity Streaming Stability

**Input**: Design documents from `/specs/002-iphone-stream-stability/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/](./contracts/)

**Tests**: Not requested — validation via [quickstart.md](./quickstart.md) and [contracts/stability-benchmark.md](./contracts/stability-benchmark.md).

**Organization**: By user story; MVP = US1 after Foundation.

## Path Conventions

- C#: `src/WinAirPlay/`
- Node: `scripts/airplay-send.js`
- Docs: `README.md`, `specs/002-iphone-stream-stability/`

---

## Phase 1: Setup

- [x] T001 Review `specs/002-iphone-stream-stability/contracts/stream-health-log.md` and `contracts/stability-benchmark.md`
- [x] T002 [P] Confirm `dotnet build src/WinAirPlay/WinAirPlay.csproj` succeeds from repo root

---

## Phase 2: Foundational (Blocking)

- [x] T003 Update `PresetBuffers` in `src/WinAirPlay/StreamingProfileResolver.cs`: `balanced` → prebuffer **4**, RTP `max(48, msPackets + 24)`; `stable` → prebuffer **6**; `fidelity` unchanged
- [x] T004 Implement `[health]` episode logging per contract in `scripts/airplay-send.js`
- [x] T005 Increase PCM bounded channel capacity to **256** frames and batch TCP writes (up to **8** frames) in `src/WinAirPlay/AirPlayStreamSession.cs`
- [x] T006 Parse `[health]` lines, count episodes, emit `session summary:` on `StopAsync` in `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: Deeper buffers + health logs + session summary

---

## Phase 3: User Story 1 — Continuous listening (P1) 🎯 MVP

**Independent Test**: 30 min default stream; compare dropouts to iPhone (benchmark Procedure A).

- [x] T007 [US1] Forward `recovered` and `disconnect` health lines to tray via `ShouldShowInTray` in `src/WinAirPlay/AirPlayStreamSession.cs`
- [x] T008 [US1] Log session start id line for benchmark correlation in `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: US1 — continuous playback with observability

---

## Phase 4: User Story 2 — Reliable start / reconnect (P2)

**Independent Test**: 10× cold start; error recovery messaging.

- [x] T009 [US2] Show balloon on `StreamPhase.Error` with retry / Smooth preset hint in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T010 [US2] Ensure `StopAsync` clears health counters and awaits process kill in `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: US2 — clear recovery path

---

## Phase 5: User Story 3 — Stability without expert tuning (P3)

**Independent Test**: Fresh settings; balanced prebuffer 4 in startup log.

- [x] T011 [US3] Update Balanced preset help text (iPhone-like default buffering) in `src/WinAirPlay/StreamingSettingsForm.cs`
- [x] T012 [US3] Document stability benchmark link in `README.md`

**Checkpoint**: US3 — defaults and docs

---

## Phase 6: Polish

- [x] T013 Run `dotnet build` for `WinAirPlay.csproj` after all changes
- [x] T014 Mark quickstart validation notes in `specs/002-iphone-stream-stability/quickstart.md` if log strings changed

---

## Dependencies

- Phases 3–5 depend on Phase 2.
- US2/US3 can proceed after Phase 2 in parallel (different files).

## MVP scope

Phases 1–3 (through T008).