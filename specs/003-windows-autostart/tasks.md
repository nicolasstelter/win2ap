---
description: "Task list for auto-start at Windows sign-in"
---

# Tasks: Auto-Start at Windows Sign-In

**Input**: Design documents from `/specs/003-windows-autostart/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Not requested — manual quickstart only

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Align feature pointer and verify build

- [x] T001 Confirm `.specify/feature.json` points at `specs/003-windows-autostart`
- [x] T002 Verify `dotnet build src/WinAirPlay/WinAirPlay.csproj` succeeds before changes

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Registry helper, settings field, and single-instance guard

**Checkpoint**: Foundation ready — user story UI can wire to `StartupRegistration`

- [x] T003 [P] Add `StartupRegistration.cs` in `src/WinAirPlay/` per `specs/003-windows-autostart/contracts/windows-run-registration.md` (value name `win2ap`, path match via `IsEnabled`)
- [x] T004 [P] Add `SingleInstance.cs` in `src/WinAirPlay/` with unique mutex GUID; `TryAcquire()` returns false for second instance
- [x] T005 Add `StartWithWindows` boolean default `false` to `AppSettings` in `src/WinAirPlay/AirPlayStreamSession.cs`
- [x] T006 Wire `SingleInstance.TryAcquire()` in `src/WinAirPlay/Program.cs` tray entry path; exit 0 when not first instance

---

## Phase 3: User Story 1 — Turn on auto-start (Priority: P1) MVP

**Goal**: User enables **Start with Windows**; next sign-in launches tray app without streaming.

**Independent Test**: Enable menu item, sign out/in, tray icon appears (see quickstart.md US1)

- [x] T007 [US1] Add checkable `ToolStripMenuItem` **Start with Windows** in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T008 [US1] On enable click: call `StartupRegistration.Set(true)`; on success set `startWithWindows` true and `AppSettings.Save()` in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T009 [US1] On `Set(false)` failure while disabling: revert checkbox and show MessageBox per FR-006 in `src/WinAirPlay/TrayApplicationContext.cs` (enable path in T008)

**Checkpoint**: User Story 1 independently testable

---

## Phase 4: User Story 2 — Turn off auto-start (Priority: P2)

**Goal**: Uncheck removes Run value; sign-in no longer launches win2ap.

**Independent Test**: quickstart.md US2

- [x] T010 [US2] On disable click: call `StartupRegistration.Set(false)`; on success set `startWithWindows` false and `Save()` in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T011 [US2] On `Set(false)` failure: revert checkbox and show error in `src/WinAirPlay/TrayApplicationContext.cs`

---

## Phase 5: User Story 3 — Accurate on/off state (Priority: P3)

**Goal**: Menu reflects registry effective state; stale paths show off until re-enabled.

**Independent Test**: quickstart.md US3

- [x] T012 [US3] Refresh **Start with Windows** `Checked` from `StartupRegistration.IsEnabled()` before menu opens in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T013 [US3] On failed enable: revert checkbox to `IsEnabled()` and show policy error in `src/WinAirPlay/TrayApplicationContext.cs`

---

## Phase 6: Polish & Cross-Cutting Concerns

- [x] T014 [P] Document tray **Start with Windows** in `README.md`
- [x] T015 Run manual steps in `specs/003-windows-autostart/quickstart.md` (sign-in test when feasible)

---

## Dependencies & Execution Order

- Phase 2 blocks Phases 3–5
- US2/US3 extend the same menu handler in `TrayApplicationContext.cs` — apply T007–T013 sequentially on that file
- T003 and T004 can parallelize with T005

## Parallel Example: Foundational

```text
T003 StartupRegistration.cs
T004 SingleInstance.cs
(then T005 AppSettings, T006 Program.cs)
```

## Implementation Strategy

### MVP

Complete through Phase 3 (T001–T009) and validate US1 via quickstart.

### Suggested MVP scope

User Story 1 only (enable + sign-in launch).

---

## Notes

- Registry is effective-state source; `startWithWindows` in JSON mirrors last successful toggle.