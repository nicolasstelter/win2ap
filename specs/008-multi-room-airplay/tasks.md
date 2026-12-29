# Tasks: Multi-Room AirPlay Streaming

**Input**: Design documents from `/specs/008-multi-room-airplay/`

## Phase 1: Foundational

- [x] T001 [P] Add `SpeakerPrefs` and settings fields in `crates/win2ap-core/src/speaker.rs` + `settings.rs`
- [x] T002 [P] Add `CaptureFanout` in `crates/win2ap-core/src/capture_hub.rs`
- [x] T003 Room profile resolution and migration from `last_receiver_*` in `settings.rs`

## Phase 2: User Story 1+2 — Multi capture + isolated rooms (P1)

- [x] T004 Implement `StreamSession::start_multi` and per-room workers in `session.rs`
- [x] T005 [P] Speaker-tagged `[health]` log lines per `contracts/multi-speaker-health-log.md`
- [x] T006 Per-room reconnect budget (3×, 2/4/8 s) in room worker loop

## Phase 3: User Story 3+4 — CLI, tray, disclosure (P2)

- [x] T007 CLI `--receiver` repeated + multi-host stream in `crates/win2ap/src/cli.rs`
- [x] T008 Tray “Stream selected rooms” + room sync on refresh in `tray.rs`
- [x] T009 Multi-room limits copy in `ui/settings.rs`

## Phase 4: Polish

- [x] T010 Unit tests: fanout, room id, settings rooms in `win2ap-core`
- [x] T011 `cargo test -p win2ap-core` and `cargo build -p win2ap`