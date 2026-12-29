# Tasks: AirPlay Receive

## Phase 1: Foundational

- [x] T001 `ReceiveSettings` + paths for identity/controllers
- [x] T002 `ReceiveService` + cidermill host loop + WASAPI render
- [x] T003 mDNS register `_airplay._tcp` / `_raop._tcp`

## Phase 2: P1 audio + discovery + pairing

- [x] T004 Wire logging `[receive]` via `log_to_file`
- [x] T005 Persistent `ControllerStore` + identity load/save

## Phase 3: P2 mutex + UI

- [x] T006 Block `StreamSession::start_multi` when receive active
- [x] T007 Tray toggle + settings section (audio-only disclaimer)
- [x] T008 Clear receiver pairings action

## Phase 4: P3 CLI

- [x] T009 `win2ap receive` / `receive --status`