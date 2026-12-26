# Contract: Windows sign-in launch registration

## Registration

| Item | Value |
|------|--------|
| Hive | `HKEY_CURRENT_USER` |
| Key | `Software\Microsoft\Windows\CurrentVersion\Run` |
| Value name | `win2ap` |
| Kind | `REG_SZ` |
| Data | `"<absolute-path-to-win2ap.exe>"` (quotes included in stored string when path contains spaces) |

## Read semantics (`IsEnabled`)

Returns **true** only when:

1. Value `win2ap` exists and is non-empty string, and
2. Normalized path from value equals normalized `Environment.ProcessPath` of the running process.

Otherwise **false** (missing value, parse failure, or path mismatch).

## Write semantics (`Set`)

| `enabled` | Action |
|-----------|--------|
| `true` | Create/open key writable; set value to quoted current executable path; return `false` if `ProcessPath` empty or registry write fails |
| `false` | Delete value `win2ap` if present (`throwOnMissingValue: false`); return `false` on exception |

Never throws to callers.

## User-visible errors

When `Set` returns `false` while enabling:

- Message: inability to update Windows startup (policy or permissions).
- Checkbox reverts to previous effective state.

When disabling fails (rare):

- Similar message; checkbox reflects last known effective state after refresh.