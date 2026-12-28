# Implementation Plan: Tray Left-Click Start Streaming

**Branch**: `004-tray-click-start-stream` | **Date**: 2025-12-28 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/004-tray-click-start-stream/spec.md`

## Summary

A **single left-click** on the notification-area icon starts streaming when idle, using the same receiver-selection rules as today's hidden double-click path (remembered last receiver, else the only discovered device). While connecting or streaming, left-click is a no-op. Failure paths update tray status/tooltip and show the existing balloon helper. Refactor tray code so menu starts and left-click share one `quick_start_stream` function; remove double-click **toggle** (stop on double-click) so stop stays on the menu only.

## Technical Context

**Language/Version**: Rust (edition 2021), workspace crates `win2ap` + `win2ap-core`

**Primary Dependencies**: `tray-icon` 0.19 (`TrayIconEvent::Click`, `MouseButton`, `MouseButtonState`), `winit` event loop, existing `StreamSession` / `start_stream` in tray

**Storage**: No schema changes — reuses `AppSettings.last_receiver_*` in `%LOCALAPPDATA%\win2ap\settings.json`

**Testing**: Manual [quickstart.md](./quickstart.md); `cargo build -p win2ap` / `cargo clippy -p win2ap`

**Target Platform**: Windows 10+ x64 (tray app)

**Project Type**: Desktop tray application

**Performance Goals**: Immediate (<100 ms) handling on click; no extra network scan on click unless user chose Refresh

**Constraints**: One active session; left-click must not open or replace context menu; no new dependencies

**Scale/Scope**: Single file primary change (`crates/win2ap/src/tray.rs`), optional README note

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution (`.specify/memory/constitution.md`) is still a template — **not ratified**. Interim gates:

| Gate | Status |
|------|--------|
| Reuse `StreamSession` / existing `start_stream` | Pass |
| No new persisted fields | Pass |
| Tray-only UX change | Pass |
| Test-first constitution | **Waived** — quickstart acceptance |

**Post-design re-check**: Same; no violations.

## Project Structure

### Documentation (this feature)

```text
specs/004-tray-click-start-stream/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   └── tray-primary-action.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
crates/win2ap/src/
└── tray.rs          # Click handler, quick_start_stream, retire double-click toggle

crates/win2ap-core/src/
├── session.rs       # StreamPhase / is_active (unchanged)
└── settings.rs      # last_receiver_* (unchanged)
```

**Structure Decision**: All behavior in existing Rust tray module; no new crates.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Tray interaction contract | [contracts/tray-primary-action.md](./contracts/tray-primary-action.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. Add `quick_start_stream(state: &mut TrayState) -> QuickStartOutcome` with FR-002 selection order and FR-005 guard (`session.is_active()` early return).
2. In event loop, handle `TrayIconEvent::Click { button: Left, button_state: Up, .. }` → `quick_start_stream`.
3. Replace `double_click` body with `quick_start_stream` or remove `DoubleClick` handler to avoid stop-toggle conflicting with spec.
4. On `CannotStart` outcomes, set `state.status`, `rebuild_tray_menu`, `balloon` with plain-language text (FR-004).
5. Rebuild release binary per project skill after `cargo build`.