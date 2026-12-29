---
description: "Task list for Windows user installer packaging"
---

# Tasks: Installable Windows App for Everyday Users

**Input**: Design documents from `/specs/005-windows-user-installer/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Not requested — manual quickstart + CI release workflow

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Feature pointer, ignore patterns, installer directory

- [x] T001 Confirm `.specify/feature.json` points at `specs/005-windows-user-installer`
- [x] T002 Add `dist/` to `.gitignore` at repository root (Inno staging output)
- [x] T003 Create `installer/` directory with placeholder README pointer to `specs/005-windows-user-installer/contracts/install-layout.md`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Stage script + Inno installer skeleton — blocks all user stories

**Checkpoint**: Local `installer/stage-dist.ps1` + `installer/win2ap.iss` produce setup exe from release build

- [x] T004 Implement `installer/stage-dist.ps1` to `cargo build --release -p win2ap` and copy `win2ap.exe`, `scripts/setup-firewall.ps1`, `LICENSE`, `NOTICE` into `dist/` per `specs/005-windows-user-installer/contracts/install-layout.md`
- [x] T005 Implement `installer/win2ap.iss` (Inno Setup 6): `PrivilegesRequired=lowest`, default `{localappdata}\Programs\win2ap`, license/notice pages, Start + optional Desktop shortcuts, fixed `AppId` for upgrade, `OutputBaseFilename=win2ap-{#MyAppVersion}-x64-setup`
- [x] T006 Add Inno `[Code]` uninstall step in `installer/win2ap.iss` to delete `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `win2ap` per `specs/005-windows-user-installer/contracts/uninstall-cleanup.md`

---

## Phase 3: User Story 1 — Install and launch from tray (Priority: P1) MVP

**Goal**: Tag-built installer; consumer install from Start; firewall script beside exe.

**Independent Test**: `specs/005-windows-user-installer/quickstart.md` US1

- [x] T007 [US1] Add `.github/workflows/release.yml` with `on.push.tags: ['v*.*.*']`, version gate (tag without `v` equals `Cargo.toml` workspace version), stage script, Inno `ISCC`, `SHA256SUMS.txt`, GitHub Release upload per `specs/005-windows-user-installer/contracts/release-artifacts.md`
- [x] T008 [US1] Wire `release.yml` to pass `/DMyAppVersion=` from `cargo metadata` into `ISCC installer/win2ap.iss`

---

## Phase 4: User Story 2 — Uninstall cleanly (Priority: P2)

**Goal**: Apps & Features uninstall removes install dir, shortcuts, Run key; retains `%LOCALAPPDATA%\win2ap\`.

**Independent Test**: quickstart.md US2

- [x] T009 [US2] Enable `CloseApplications` / restart manager for `win2ap.exe` in `installer/win2ap.iss` with user-facing message on failure to close
- [x] T010 [P] [US2] Document data retention on uninstall in `docs/INSTALL.md` per `contracts/uninstall-cleanup.md`

---

## Phase 5: User Story 3 — Upgrade preserves settings (Priority: P2)

**Goal**: In-place upgrade with same `AppId` and `UsePreviousAppDir=yes`.

**Independent Test**: quickstart.md US3

- [x] T011 [US3] Set `UsePreviousAppDir=yes` and consistent `AppId` GUID in `installer/win2ap.iss` for in-place upgrades (FR-009)

---

## Phase 6: User Story 4 — First-run audio routing guidance (Priority: P3)

**Goal**: One-time dismissible VB-Cable / loopback prompt; field `audioRoutingOnboardingDismissed` default `false`.

**Independent Test**: quickstart.md US4

- [x] T012 [US4] Add `audio_routing_onboarding_dismissed` (`#[serde(default)]`, camelCase `audioRoutingOnboardingDismissed`) to `AppSettings` in `crates/win2ap-core/src/settings.rs`
- [x] T013 [US4] Show first-run onboarding (tray balloon or dialog) when VB-Cable absent and `use_virtual_output` and not dismissed in `crates/win2ap/src/tray.rs` or `crates/win2ap/src/ui/settings.rs`; persist dismiss on acknowledgment

---

## Phase 7: User Story 5 — Multiple Windows profiles (Priority: P3)

**Goal**: Per-user install scope documented; no machine-wide installer v1.

**Independent Test**: quickstart.md US5

- [x] T014 [P] [US5] State per-user install default and multi-account behavior in `docs/INSTALL.md` (FR-012, US5)

---

## Phase 8: Polish & Cross-Cutting Concerns

- [x] T015 [P] Add `docs/INSTALL.md` end-user guide (requirements, download from Releases, install, uninstall, VB-Cable, SmartScreen/signing, logs/settings paths) per FR-011
- [x] T016 [P] Update `README.md` with prominent **Install** section linking `docs/INSTALL.md`; keep **Build** for developers (SC-004)
- [x] T017 Run `cargo test -p win2ap-core` and `cargo build --release -p win2ap` after Rust changes
- [x] T018 [P] Verify `installer/stage-dist.ps1` locally and document maintainer commands in `installer/README.md`
- [x] T019 Run manual checklist in `specs/005-windows-user-installer/quickstart.md` where feasible on dev machine

---

## Dependencies & Execution Order

- Phase 1 → Phase 2 → Phase 3 (MVP release pipeline)
- US2/US3 extend `installer/win2ap.iss` after T005
- US4 (`settings.rs`, tray) can parallel Phase 3 after T004 if staffed separately
- Polish after core installer + US4

## Parallel Opportunities

- T010 + T014 + T015 + T016 + T018 after T005
- T012–T013 parallel to T007–T008 (different crates/files)

## MVP Scope

Phases 1–3 (T001–T008): tag-triggered installer on GitHub Releases.

## Implementation Strategy

1. Stage script + Inno (foundation)
2. `release.yml` tag gate (ship path)
3. Uninstall/upgrade Inno flags
4. Onboarding field + UI
5. User docs + README