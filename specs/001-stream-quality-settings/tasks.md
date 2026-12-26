---
description: "Task list for streaming quality and delay settings"
---

# Tasks: Streaming Quality and Delay Settings

**Input**: Design documents from `/specs/001-stream-quality-settings/`

**Prerequisites**: [plan.md](./plan.md), [spec.md](./spec.md), [research.md](./research.md), [data-model.md](./data-model.md), [contracts/](./contracts/)

**Tests**: Not requested in spec — validation via [quickstart.md](./quickstart.md) only (Polish phase).

**Organization**: Tasks grouped by user story for independent delivery (MVP = User Story 1 after Foundation).

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (different files, no dependencies on incomplete tasks in same phase)
- **[Story]**: Maps to spec user stories US1–US3

## Path Conventions

- C# tray/CLI: `src/WinAirPlay/`
- Node sender: `scripts/`
- Docs: `README.md`, `specs/001-stream-quality-settings/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Confirm workspace and design artifacts before code changes

- [x] T001 Review implementation contracts in `specs/001-stream-quality-settings/contracts/cli-stream.md`, `contracts/node-stream-env.md`, and `contracts/settings-schema.json`
- [x] T002 [P] Verify baseline build with `dotnet build src/WinAirPlay/WinAirPlay.csproj` from repository root

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Core model, resolver, Node contract, and session wiring — **blocks all user stories**

**⚠️ CRITICAL**: No user story work until this phase is complete

- [x] T003 Add `StreamingQualityPreset` (string, one of `balanced`|`fidelity`|`stable`, default `balanced`) and `PlaybackDelayMs` (int, default `80`, validate **30–500 inclusive**) to `AppSettings` with JSON serialization in `src/WinAirPlay/AirPlayStreamSession.cs`
- [x] T004 Create `EffectiveStreamProfile`, `StreamProfileOverrides`, and `OverrideSource` types in new `src/WinAirPlay/StreamingProfileResolver.cs`
- [x] T005 Implement preset buffering table (`balanced` / `fidelity` / `stable` → `PrebufferFrames`, `RtpBufferPackets`) and `LatencyFrames = round(PlaybackDelayMs × 44100 / 1000)` in `src/WinAirPlay/StreamingProfileResolver.cs` per `specs/001-stream-quality-settings/research.md`
- [x] T006 Implement resolution precedence **CLI → environment → saved settings → default** in `src/WinAirPlay/StreamingProfileResolver.cs` per `specs/001-stream-quality-settings/contracts/cli-stream.md`
- [x] T007 [P] Honor `WIN2AP_RTP_BUFFER_PACKETS` in `scripts/airplay-send.js` per `specs/001-stream-quality-settings/contracts/node-stream-env.md`
- [x] T008 Extend `AirPlayStreamSession.StartAsync` to accept optional `StreamProfileOverrides`, call resolver with `AppSettings.Load()`, apply `WIN2AP_LATENCY_MS`, `WIN2AP_LATENCY_FRAMES`, `WIN2AP_PREBUFFER_FRAMES`, `WIN2AP_RTP_BUFFER_PACKETS` on Node process, and write human-readable profile line to stream log in `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: Foundation ready — resolver + session apply delay and presets to Node env

---

## Phase 3: User Story 1 - Set playback delay (Priority: P1) 🎯 MVP

**Goal**: Users set **playback delay (ms)** with persistence; streams use resolved delay on next session start.

**Independent Test**: Per spec — change delay high vs low, stream one minute each; confirm timing shift. CLI: `win2ap stream <host> --delay-ms 200`. Log shows effective ms.

### Implementation for User Story 1

- [x] T009 [US1] Reject invalid `--delay-ms` outside **30–500** with stderr message and exit code 1 in `src/WinAirPlay/CliHost.cs`
- [x] T010 [US1] Parse `--delay-ms` in `StreamFromArgs` and pass `StreamProfileOverrides` into `StartAsync` in `src/WinAirPlay/CliHost.cs`
- [x] T011 [US1] Load `AppSettings` in CLI stream path so saved `PlaybackDelayMs` applies when flag omitted in `src/WinAirPlay/CliHost.cs`
- [x] T012 [P] [US1] Create `src/WinAirPlay/StreamingSettingsForm.cs` with delay `NumericUpDown` (minimum 30, maximum 500) and block Save with message when out of range
- [x] T013 [US1] On Save, update `AppSettings.PlaybackDelayMs` and call `AppSettings.Save()` from `src/WinAirPlay/StreamingSettingsForm.cs`
- [x] T014 [US1] Ensure tray streaming (`TrayApplicationContext`) uses settings-backed profile when starting `AirPlayStreamSession` (no hard-coded latency env) in `src/WinAirPlay/TrayApplicationContext.cs` and `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: Delay configurable via CLI and tray form; persists; affects next stream

---

## Phase 4: User Story 2 - Choose streaming quality preset (Priority: P2)

**Goal**: Users pick **balanced / fidelity / stable** preset; buffering reflects preset on stream start.

**Independent Test**: Per spec — select each preset, stream several minutes; stable shows fewer dropouts on weak Wi‑Fi; log shows preset name.

### Implementation for User Story 2

- [x] T015 [P] [US2] Add quality preset `ComboBox` with display names and help text from `specs/001-stream-quality-settings/data-model.md` in `src/WinAirPlay/StreamingSettingsForm.cs`
- [x] T016 [US2] Persist `StreamingQualityPreset` on Save (enum values `balanced`, `fidelity`, `stable` only) in `src/WinAirPlay/StreamingSettingsForm.cs`
- [x] T017 [US2] Verify resolver maps each preset to `WIN2AP_PREBUFFER_FRAMES` and `WIN2AP_RTP_BUFFER_PACKETS` values documented in `specs/001-stream-quality-settings/research.md` in `src/WinAirPlay/StreamingProfileResolver.cs`
- [x] T018 [US2] Extend startup log in `scripts/airplay-send.js` to include RTP buffer packet count when preset/env sets it
- [x] T019 [US2] On `AppSettings.Load()`, coerce unknown `StreamingQualityPreset` to `balanced` without throwing in `src/WinAirPlay/AirPlayStreamSession.cs`

**Checkpoint**: Quality preset persisted and applied with distinct buffer behavior

---

## Phase 5: User Story 3 - Adjust settings from tray and CLI (Priority: P3)

**Goal**: Tray and CLI parity, overrides, discoverability, and safe behavior while streaming.

**Independent Test**: Per spec — set in tray, confirm CLI `stream --pick` matches; `--delay-ms` overrides saved; tray shows saved values after restart; active stream shows restart notice.

### Implementation for User Story 3

- [x] T020 [US3] Add **Streaming quality…** tray menu item opening `StreamingSettingsForm` in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T021 [US3] Parse `--quality` with values `balanced`|`fidelity`|`stable` in `src/WinAirPlay/CliHost.cs`
- [x] T022 [US3] Print effective quality preset and delay (and override source) to stdout when streaming starts in `src/WinAirPlay/CliHost.cs`
- [x] T023 [US3] When `_session.IsActive`, show notice that changes apply after stop and restart streaming on Save in `src/WinAirPlay/StreamingSettingsForm.cs` or `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T024 [US3] Document `stream` flags `--delay-ms` and `--quality` in `Usage()` in `src/WinAirPlay/CliHost.cs`
- [x] T025 [US3] Pass `AppSettings` from tray into `StartAsync` so tray and CLI share one resolver code path in `src/WinAirPlay/TrayApplicationContext.cs`
- [x] T026 [P] [US3] Initialize form fields from current `AppSettings` each time dialog opens in `src/WinAirPlay/StreamingSettingsForm.cs`

**Checkpoint**: Full tray + CLI parity per spec edge cases and precedence

---

## Phase 6: Polish & Cross-Cutting Concerns

**Purpose**: Documentation and release validation

- [x] T027 [P] Update `README.md`: tray **Streaming quality…**, defaults (80 ms, balanced), precedence CLI → env → settings → defaults
- [x] T028 [P] Ensure published layout copies updated `scripts/airplay-send.js` (check `scripts/run-stream.ps1` or publish instructions in `README.md`)
- [x] T029 Execute manual validation scenarios in `specs/001-stream-quality-settings/quickstart.md` and note results in commit or PR description
- [x] T030 Run `dotnet publish` for `src/WinAirPlay/WinAirPlay.csproj` and smoke-test `release\win2ap.exe stream --help` shows new flags

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1** → **Phase 2** → **Phases 3–5** (US1 → US2 → US3 recommended order) → **Phase 6**
- **Phase 2 blocks all user stories**

### User Story Dependencies

| Story | Depends on | Notes |
|-------|------------|--------|
| US1 (P1) | Phase 2 | MVP; delay-only path before US2 UI preset control |
| US2 (P2) | Phase 2, US1 form shell (T012) | Adds preset to same dialog |
| US3 (P3) | US1 + US2 | Menu, CLI flags, messaging, help |

### Parallel Opportunities

- **Phase 1**: T002 ∥ T001
- **Phase 2**: T007 ∥ T003–T006 (after T004 exists for T005–T006)
- **US1**: T012 ∥ T009–T011 (after T008)
- **US2**: T015 ∥ T017–T019
- **US3**: T026 ∥ T020–T025
- **Polish**: T027 ∥ T028

### Parallel Example: User Story 1

```text
# After Phase 2 complete:
T012 — StreamingSettingsForm.cs (delay UI)
T010 — CliHost.cs --delay-ms parsing
# Then T013, T014 integrate
```

---

## Implementation Strategy

### MVP First (User Story 1 only)

1. Phase 1 + Phase 2
2. Phase 3 (US1)
3. Validate with quickstart sections 1–2 and delay portions of section 3
4. Stop/demo before presets and tray menu polish if needed

### Incremental Delivery

1. Foundation → US1 (delay) → US2 (presets) → US3 (parity & UX) → Polish

### Task Count Summary

| Phase | Tasks |
|-------|------:|
| Setup | 2 |
| Foundational | 6 |
| US1 | 6 |
| US2 | 5 |
| US3 | 7 |
| Polish | 4 |
| **Total** | **30** |

---

## Notes

- Do not reintroduce hard-coded `WIN2AP_LATENCY_MS` / `4410` in `AirPlayStreamSession` after T008
- JSON property names: `streamingQualityPreset`, `playbackDelayMs` per `specs/001-stream-quality-settings/contracts/settings-schema.json`
- No mid-stream RTP reclock in v1 — messaging only (FR-008)