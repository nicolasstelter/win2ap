# Research: Auto-Start at Windows Sign-In

## Decision: HKCU Run registry value

**Rationale**: Standard per-user startup on Windows without administrator rights, immediate effect, easy removal when disabled. Same approach as bundled TuneBladePi reference implementation.

**Alternatives considered**:

| Alternative | Why not |
|-------------|---------|
| Task Scheduler logon trigger | More complex UX and repair; overkill for tray app |
| Startup folder shortcut | Orphan shortcuts on uninstall/move; harder to detect effective state |
| MSI installer `Run` flag | Requires elevated installer flow; out of scope for portable/dev runs |
| All-users `HKLM\Run` | Needs admin; conflicts with spec FR-003 |

## Decision: Registry as effective-state source of truth

**Rationale**: Windows (Task Manager, Settings → Apps → Startup) manipulates the same Run key. UI checkbox MUST reflect `StartupRegistration.IsEnabled()` when the menu is shown, not only the last saved JSON flag (FR-005).

**Alternatives considered**:

- JSON-only flag without registry — fails at actual auto-start.
- JSON drives registry only on app exit — stale UI if user edits startup externally.

## Decision: Single named mutex, silent second instance

**Rationale**: Sign-in launch while a session is still running must not show duplicate tray icons (FR-009). Exit code 0 without UI matches common tray app behavior; optional future: activate existing tray.

**Alternatives considered**:

- No mutex — violates FR-009.
- Show error dialog on duplicate — noisy at every boot if user hibernated with app open.

## Decision: Tray menu checkbox (not streaming settings dialog)

**Rationale**: Streaming settings dialog is scoped to quality/delay. Auto-start is a global app preference; a checkable tray item matches mute-local pattern and is discoverable within one click (SC-001).

**Alternatives considered**:

- New general settings form — larger scope.
- Only CLI flag — tray users would not benefit.

## Decision: Path mismatch repair on enable

**Rationale**: FR-010 requires detecting when Run value points at an old executable path (reinstall/move). On enable, always write current `Environment.ProcessPath`. On menu display, if registry points elsewhere but value exists, show unchecked / treat as off until user re-enables.

**Alternatives considered**:

- Compare paths on every startup only — user would not see mismatch until reboot.