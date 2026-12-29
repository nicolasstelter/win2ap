# Data model: Windows user installer

This feature adds **packaging and registration** entities. Runtime streaming entities are unchanged; per-user data continues to use `AppPaths` under `%LOCALAPPDATA%\win2ap\`.

## Release package

| Field | Description | Validation |
|-------|-------------|------------|
| `version` | Semantic product version (matches `Cargo.toml` workspace version) | `MAJOR.MINOR.PATCH`; monotonic for releases |
| `setupFileName` | Published installer filename | Pattern `win2ap-{version}-x64-setup.exe` |
| `sha256` | Hex digest of setup exe | 64-char lowercase hex; published beside artifact |
| `targetOs` | Supported OS label | `Windows 10 1809+ x64`, `Windows 11 x64` |
| `publishedAt` | Release timestamp | ISO-8601 on GitHub Release |
| `signed` | Whether Authenticode signature present | Boolean; documented in release notes |

**Relationships**: One release package contains exactly one primary setup exe per architecture (x64 only for v1).

## Installation record (Windows)

Registered by Inno Setup uninstall entry (per-user).

| Field | Description | Validation |
|-------|-------------|------------|
| `displayName` | Apps list name | `win2ap` (or branded string consistent with tray) |
| `displayVersion` | Shown version | Matches `Release package.version` |
| `installLocation` | Absolute directory | Ends with `win2ap`; contains `win2ap.exe` |
| `uninstallCommand` | Quiet uninstall path | Points to `unins000.exe` in install dir or equivalent |
| `publisher` | Publisher string | Project/maintainer name; matches signed cert subject when signed |
| `estimatedSize` | Optional KB estimate | Derived from staged files |

**State transitions**:

```text
(none) --[install success]--> installed
installed --[uninstall success]--> (none)   # install dir removed; HKCU Run cleared
installed --[upgrade installer]--> installed   # same AppId; version bumped
```

## Install-time choices

Persisted only in Inno install log / optional `install.ini` is **not** required for v1.

| Field | Default | Notes |
|-------|---------|-------|
| `createDesktopShortcut` | `true` (consumer default) | FR-003 optional checkbox |
| `launchAfterInstall` | `true` | Optional; starts tray app once |
| `installScope` | `perUser` | FR-012; no machine-wide path in v1 |

## Per-user application data (existing)

Location: `%LOCALAPPDATA%\win2ap\` (override via `WIN2AP_DATA_DIR` for tests).

| Artifact | Path | Installer interaction |
|----------|------|------------------------|
| Settings | `settings.json` | **Preserved** on upgrade and uninstall |
| Pairings | `pairings/*.json` | **Preserved** on upgrade and uninstall |
| Logs | `stream.log` | **Preserved** |

Installer does **not** migrate data from arbitrary `Downloads\win2ap.exe` locations.

## Onboarding preference (new field)

Stored in existing `AppSettings` (`settings.json`).

| Field | Type | Default | Purpose |
|-------|------|---------|---------|
| `audioRoutingOnboardingDismissed` | `boolean` | `false` | FR-013: suppress repeat first-run VB-Cable / loopback guidance |

**Validation**: If missing on load, treat as `false` (serde default).

## Sign-in launch registration (existing)

See [003 windows-run-registration](../003-windows-autostart/contracts/windows-run-registration.md).

| Event | Behavior |
|-------|------------|
| Install | Does not auto-enable Run key |
| Uninstall | Remove `win2ap` Run value under HKCU |
| Upgrade | If auto-start enabled, path may be stale until user toggles or app repairs on settings open (existing `paths_match` logic) |