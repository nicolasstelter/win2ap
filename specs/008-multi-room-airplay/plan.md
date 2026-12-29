# Implementation Plan: Multi-Room AirPlay Streaming

**Branch**: `008-multi-room-airplay` | **Date**: 2025-12-29 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/008-multi-room-airplay/spec.md`

## Summary

Let users stream **one Windows capture** to **multiple AirPlay 2 receivers** at once, with **isolated per-room sessions** (failure/reconnect does not stop siblings), **per-room volume and optional latency intent**, and **honest UI** that rooms are not sample-synchronized in v1. Technical approach: refactor `win2ap-core` from a single `StreamSession`/`AirPlaySender` pair into a **shared capture hub** plus **one sender worker per active room**, coordinated by a **multi-room controller**; extend `settings.json` with a **room registry**; tray/CLI multi-target selection; reuse 006 stability/calibration **per room** where possible; document limits and QA in contracts.

## Technical Context

**Language/Version**: Rust (edition 2021), Windows x64

**Primary Dependencies**: `cidermill-airplay` (one session per room), existing WASAPI loopback (`LoopbackCapture`), tray/settings UI (`win2ap`)

**Storage**: Extend `%LOCALAPPDATA%\win2ap\settings.json` with `rooms[]` (per-receiver prefs); optional receiver cache file for fast tray paint; existing `pairings/` per host

**Testing**: `cargo test` for hub fan-out, room lifecycle, settings merge; manual multi-receiver acceptance in [quickstart.md](./quickstart.md)

**Target Platform**: Windows 10 1809+ x64

**Project Type**: Desktop tray + CLI

**Performance Goals**: ≤ 10 s time-to-audible on all selected rooms on reference LAN; ≤ 1.5× CPU vs single-room with three rooms (SC-003); no duplicate loopback captures

**Constraints**: No multi-room PTP/BMCA sync in v1; max **8** concurrent rooms (configurable cap); single-receiver path must remain behavior-compatible; bounded per-room reconnect after successful play; shared VB-Cable / default-device routing unchanged

**Scale/Scope**: Core session refactor + settings/schema + tray room list + CLI multi-target; firewall story may consolidate to exe-wide inbound allow (research)

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution is still a template — interim gates:

| Gate | Status |
|------|--------|
| Extend Rust stack (no second capture process) | Pass |
| Single-receiver regression when one room selected | Pass |
| Tray + CLI share persisted room settings | Pass |
| Spec FR-007 honest sync limits surfaced in UI | Pass |
| Test-first constitution | **Waived** — unit tests on hub/controller + manual multi-room QA |

**Post-design re-check**: Pass; controller + hub add complexity but are required for FR-002/FR-003; see [research.md](./research.md) for rejected alternatives.

## Project Structure

### Documentation (this feature)

```text
specs/008-multi-room-airplay/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── settings-schema-extension.json
│   ├── multi-room-health-log.md
│   └── multi-room-limits.md
└── tasks.md                    # Phase 2 — /speckit-tasks
```

### Source Code (repository root)

```text
crates/win2ap-core/src/
├── audio/capture.rs          # LoopbackCapture — single producer
├── audio/mod.rs                # NEW: capture hub fan-out (or capture_hub.rs)
├── session.rs                  # Evolve: MultiRoomSession or coordinator
├── room.rs                     # NEW: per-room lifecycle, volume, reconnect budget
├── sender.rs                   # AirPlaySender — one instance per room
├── settings.rs                 # rooms[] persistence
├── health.rs                   # Per-room episode prefix / aggregation
├── profile.rs                  # Per-room optional latency override
└── discovery.rs                # Stable receiver identity

crates/win2ap/src/
├── tray.rs                     # Room toggles, multi-start
├── cli.rs                      # stream --receiver A --receiver B
└── ui/settings.rs              # Multi-room help / limits copy
```

**Structure Decision**: Rust workspace only; introduce `room` + capture hub modules rather than forking a second app (Zephon-style library split is reference only).

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Multi-room controller state machine | FR-003 isolated failure, FR-011 all-down idle | Sequential single-session restarts would stop other rooms |
| Per-room stability/calibration | 006 parity per receiver | One global tier would over-buffer responsive rooms or under-buffer fragile ones |
| Capture hub queues | FR-002 single capture; slow room start must not skew drift | Direct broadcast without per-room queues risks overflow on slow SETUP (Zephon lesson) |

## Phase 0 Output

See [research.md](./research.md).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Settings extension | [contracts/settings-schema-extension.json](./contracts/settings-schema-extension.json) |
| Health log conventions | [contracts/multi-room-health-log.md](./contracts/multi-room-health-log.md) |
| User-visible limits | [contracts/multi-room-limits.md](./contracts/multi-room-limits.md) |
| Manual validation | [quickstart.md](./quickstart.md) |

## Phase 2

Run `/speckit-tasks` to generate [tasks.md](./tasks.md) — **not** part of this command.