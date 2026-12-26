# Data Model: Auto-Start at Windows Sign-In

## Auto-start preference (persisted)

| Field | Type | Default | Rules |
|-------|------|---------|-------|
| `startWithWindows` | boolean | `false` | User intent: wants sign-in launch when last toggle succeeded |
| (implicit) other `AppSettings` fields | — | — | Unchanged; auto-start does not modify streaming/receiver fields |

**Lifecycle**:

1. User checks **Start with Windows** → `StartupRegistration.Set(true)` → on success `startWithWindows = true` + `Save()`.
2. User unchecks → `Set(false)` → on success `startWithWindows = false` + `Save()`.
3. External removal of Run value → UI shows unchecked on next menu open; JSON may still say `true` until user toggles (UI explains via effective state).

## Sign-in launch registration (system)

| Attribute | Value |
|-----------|--------|
| Hive | `HKEY_CURRENT_USER` |
| Key path | `Software\Microsoft\Windows\CurrentVersion\Run` |
| Value name | `win2ap` |
| Value data | Quoted absolute path to current tray executable (`Environment.ProcessPath`) |
| Active when | Value exists and normalized path equals current process path |

**State transitions**:

```text
[off] --user enable + Set(true) success--> [on]
[on]  --user disable + Set(false) success--> [off]
[on]  --external delete / policy block--> [off effective, JSON may lag]
[on stale path] --user re-enable--> [on] (overwrites Run value with current exe)
```

## Single-instance guard (runtime, not persisted)

| Concept | Rule |
|---------|------|
| Mutex name | Fixed app-specific GUID string (one owner per Windows user session) |
| Second launch | Exit immediately with code 0; no second tray icon |

## Relationships

- **One** Windows user profile → **at most one** Run value `win2ap`.
- **One** running tray process → owns mutex; sign-in spawn is a no-op if mutex held.