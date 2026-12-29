---
description: "Task list for installable app in-product updater"
---

# Tasks: Updater for the Installable App

**Input**: Design documents from `/specs/007-installable-app-updater/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Unit tests per plan (semver, SHA256SUMS parse, backoff) — not full TDD mandate

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Workspace deps and feature pointer

- [x] T001 Set `.specify/feature.json` `feature_directory` to `specs/007-installable-app-updater`
- [x] T002 Add `reqwest` (blocking, rustls, json) and `semver` to root `Cargo.toml` workspace dependencies and `crates/win2ap-core/Cargo.toml`

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core updater types, settings fields, module skeleton — blocks all user stories

**Checkpoint**: `cargo test -p win2ap-core` passes with updater unit tests

- [x] T003 Create `crates/win2ap-core/src/updater/mod.rs` exporting `check_for_update`, `UpdateManifest`, `UpdateCheckResult`, `UpdateCheckStatus` per `specs/007-installable-app-updater/contracts/updater-flow.md`
- [x] T004 [P] Implement `crates/win2ap-core/src/updater/sha256_sums.rs` — parse GNU-style `{hex}  {filename}` lines from `SHA256SUMS.txt`
- [x] T005 [P] Implement `crates/win2ap-core/src/updater/manifest.rs` — fetch GitHub `releases/latest` or `WIN2AP_UPDATE_MANIFEST_URL` JSON matching `specs/007-installable-app-updater/contracts/update-manifest.json`
- [x] T006 [P] Implement `crates/win2ap-core/src/updater/semver_cmp.rs` — compare `CARGO_PKG_VERSION` to manifest `version`; ignore draft/prerelease unless env override
- [x] T007 Add persisted fields to `AppSettings` in `crates/win2ap-core/src/settings.rs`: `update_check_mode` enum default `"automatic"` (`automatic`|`manual`), `update_last_check_at`, `update_last_status`, `update_offered_version`, `update_failure_streak` minimum `0` per `specs/007-installable-app-updater/contracts/settings-schema-extension.json`
- [x] T008 Wire `pub mod updater` in `crates/win2ap-core/src/lib.rs` and implement `should_run_automatic_check` / backoff (`update_failure_streak >= 3` → `min(2^streak hours, 168 hours)`) in `crates/win2ap-core/src/updater/mod.rs`
- [x] T009 [P] Add unit tests in `crates/win2ap-core/src/updater/sha256_sums.rs` and `crates/win2ap-core/src/updater/semver_cmp.rs`
- [x] T010 Add JSON fixture `crates/win2ap-core/tests/fixtures/update-manifest.json` and test manifest parse in `crates/win2ap-core/tests/updater_manifest.rs`

---

## Phase 3: User Story 1 — Learn when a newer version is available (Priority: P1) MVP

**Goal**: Automatic and manual checks; notify when update available; up-to-date message.

**Independent Test**: `specs/007-installable-app-updater/quickstart.md` sections 2–3, 7

- [x] T011 [US1] Implement `check_for_update` in `crates/win2ap-core/src/updater/mod.rs` — persist `updateLastCheckAt`, `updateLastStatus`, reset/increment `updateFailureStreak`, set `updateOfferedVersion` when newer
- [x] T012 [US1] Add tray menu **Check for updates…** and result handling in `crates/win2ap/src/tray.rs` (message box or existing notification pattern)
- [x] T013 [US1] Schedule automatic check on tray start and 24h timer in `crates/win2ap/src/main.rs` or `crates/win2ap/src/tray.rs` when `updateCheckMode` is `automatic` and backoff allows
- [x] T014 [US1] Show one-shot update-available notification when `updateOfferedVersion` > running version in `crates/win2ap/src/tray.rs`

---

## Phase 4: User Story 2 — Install an update with one guided flow (Priority: P1)

**Goal**: Download, verify SHA-256, silent Inno upgrade, preserve settings.

**Independent Test**: quickstart.md section 4, 6

- [x] T015 [US2] Implement `download_and_verify` in `crates/win2ap-core/src/updater/mod.rs` — temp dir `%TEMP%\win2ap-updates\{version}\`, HTTPS only, verify against sums before return path
- [x] T016 [US2] Implement `launch_installer` in `crates/win2ap-core/src/updater/mod.rs` — spawn `{setup} /VERYSILENT /SUPPRESSMSGBOXES /NORESTART`, wait exit code 0
- [x] T017 [US2] Add **Updates** section in `crates/win2ap/src/ui/settings.rs` — current version, **Check now**, **Install update** with confirm dialog, progress text, link to release notes URL
- [x] T018 [US2] On successful install path, request app exit and relaunch installed `win2ap.exe` under `{localappdata}\Programs\win2ap\` from `crates/win2ap/src/tray.rs` or dedicated helper in `crates/win2ap/src/updater_ui.rs`
- [x] T019 [US2] Log update phases to `AppPaths::log_file()` from `crates/win2ap-core/src/updater/mod.rs`

---

## Phase 5: User Story 3 — Update safely while streaming (Priority: P2)

**Goal**: Block or defer apply until stream stopped.

**Independent Test**: quickstart.md section 5

- [x] T020 [US3] Expose `is_streaming_active()` from session/tray state in `crates/win2ap/src/tray.rs` (wire to `win2ap-core` session if needed)
- [x] T021 [US3] Gate **Install update** in `crates/win2ap/src/ui/settings.rs` and tray — warn when streaming; offer stop-then-continue via existing stop-stream action

---

## Phase 6: User Story 4 — Power-user and offline behavior (Priority: P3)

**Goal**: Manual-only mode; offline errors; backoff without spam.

**Independent Test**: quickstart.md sections 7–8

- [x] T022 [US4] Add **Automatic / Manual** update check toggle in `crates/win2ap/src/ui/settings.rs` persisting `updateCheckMode` (`automatic`|`manual`)
- [x] T023 [US4] Map network/channel errors to user-safe `Offline` / `ChannelError` strings in `crates/win2ap-core/src/updater/mod.rs` and tray check UI
- [x] T024 [US4] Skip automatic scheduled checks when `updateCheckMode` is `manual` in `crates/win2ap/src/tray.rs`

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: CI manifest, docs, installed-build detection

- [x] T025 [P] Extend `.github/workflows/release.yml` to generate and upload `update-manifest.json` per `specs/007-installable-app-updater/contracts/update-manifest.json`
- [x] T026 [P] Update `specs/005-windows-user-installer/contracts/release-artifacts.md` to list `update-manifest.json` asset (cross-ref only)
- [x] T027 [P] Document in-app updater in `docs/INSTALL.md` — automatic vs manual, fallback browser download
- [x] T028 Gate updater UI when not running from installed layout (optional: detect via path contains `Programs\win2ap` or env `WIN2AP_UPDATER=1` for dev) in `crates/win2ap/src/tray.rs`
- [x] T029 Run `cargo test -p win2ap-core` and `cargo build --release -p win2ap` from repository root

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)** → **Foundational (Phase 2)** → **US1 + US2 (P1)** → **US3 (P2)** → **US4 (P3)** → **Polish**

### User Story Dependencies

- **US1**: After Phase 2 — no apply/download required for MVP notify/check
- **US2**: After US1 check types; independently testable with mock manifest URL
- **US3**: After US2 install entry points exist
- **US4**: Mostly settings + scheduler; can parallelize after T007

### Parallel Opportunities

- T004, T005, T006, T009, T010 in parallel after T003
- T025, T026, T027 in parallel in Polish phase

### MVP Scope

Phases 1–3 (through T014): user can see **update available** / **up to date** via tray.

---

## Parallel Example: Foundational

```text
T004 sha256_sums.rs | T005 manifest.rs | T006 semver_cmp.rs | T009 unit tests
```

## Implementation Strategy

1. Complete Phases 1–2 (updater core + settings).
2. Ship US1 (check + notify) — validate with `WIN2AP_UPDATE_MANIFEST_URL`.
3. Add US2 (download/verify/install + Settings UI).
4. US3 stream gate, US4 preferences, Polish CI/docs.