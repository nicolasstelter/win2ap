# Implementation Plan: Auto-Start at Windows Sign-In

**Branch**: `003-windows-autostart` | **Date**: 2025-12-26 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/003-windows-autostart/spec.md`

## Summary

Users enable **Start with Windows** from the tray menu. win2ap registers in the current user's `HKCU\...\Run` key (no admin), removes the entry when disabled, and shows the **effective** on/off state from the registry on each menu open. A **named mutex** prevents a second tray instance when sign-in launches while the app is already running. Preference is mirrored in `%LOCALAPPDATA%\win2ap\settings.json` for diagnostics; registry is the launch source of truth.

## Technical Context

**Language/Version**: C# / .NET 8 (WinForms tray), no CLI changes required

**Primary Dependencies**: `Microsoft.Win32.Registry` (BCL), existing `AppSettings` JSON persistence

**Storage**: `AppSettings.StartWithWindows` (boolean, default `false`) plus `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` value `win2ap`

**Testing**: Manual [quickstart.md](./quickstart.md); optional unit tests for path normalization on `StartupRegistration` (no test project today)

**Target Platform**: Windows 10 1809+ x64

**Project Type**: Desktop tray application (`WinAirPlay`)

**Performance Goals**: Negligible; one registry read on menu display, one write on toggle

**Constraints**: User-level Run key only; must not auto-start streaming; silent second-instance exit

**Scale/Scope**: One tray checkbox menu item, one service class, single-instance guard in `Program.cs`

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution (`.specify/memory/constitution.md`) is still a template — **not ratified**. Interim gates:

| Gate | Status |
|------|--------|
| Extend existing `AppSettings` / JSON | Pass |
| No new external services | Pass |
| Reuse vendor-proven Run-key pattern (TuneBladePi) | Pass |
| Minimal scope (no auto-connect) | Pass |
| Test-first constitution | **Waived** — quickstart covers acceptance |

**Post-design re-check**: Same; no violations.

## Project Structure

### Documentation (this feature)

```text
specs/003-windows-autostart/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── settings-schema.json
│   └── windows-run-registration.md
├── checklists/requirements.md
└── tasks.md
```

### Source Code (repository root)

```text
src/WinAirPlay/
├── Program.cs                    # Single-instance mutex before Application.Run
├── StartupRegistration.cs        # NEW — HKCU Run read/write, path match
├── SingleInstance.cs             # NEW — named mutex (pattern from _vendor)
├── TrayApplicationContext.cs     # Checkable "Start with Windows" menu item
└── AirPlayStreamSession.cs       # AppSettings.StartWithWindows field
```

**Structure Decision**: All logic in existing `WinAirPlay` project; no new assemblies.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Settings JSON contract | [contracts/settings-schema.json](./contracts/settings-schema.json) |
| Run key contract | [contracts/windows-run-registration.md](./contracts/windows-run-registration.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **StartupRegistration** — `IsEnabled()`, `Set(bool)`, `GetRegisteredPath()`, `PathsMatch()`; value name `win2ap`, quoted `Environment.ProcessPath`.
2. **SingleInstance** — Acquire mutex in tray entry path; exit 0 if already running.
3. **AppSettings** — `StartWithWindows` with default false; save on successful toggle.
4. **Tray** — CheckOnClick item; on open refresh `Checked` from `IsEnabled()`; on click call `Set`, revert checkbox + MessageBox on failure; detect stale path and repair when enabling.
5. **Docs** — README one-line note under tray usage.

**Next command**: `/speckit-tasks`