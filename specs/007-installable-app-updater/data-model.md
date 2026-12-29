# Data model: Installable app updater

## Entities

### UpdateChannelConfig

Runtime configuration for where to look for updates (not necessarily persisted verbatim—defaults compiled in, overrides optional).

| Field | Type | Rules |
|-------|------|--------|
| `githubOwner` | string | Default project owner |
| `githubRepo` | string | Default `win2ap` |
| `manifestUrl` | string optional | If set, fetched instead of live API (mirrors, tests) |
| `allowPrerelease` | boolean | Default `false` |

### UpdateManifest (remote)

Normalized view after parsing GitHub API or static JSON.

| Field | Type | Rules |
|-------|------|--------|
| `version` | semver string | Must match `{version}` in setup filename |
| `tag` | string | e.g. `v0.2.1` |
| `setupFileName` | string | `win2ap-{version}-x64-setup.exe` |
| `setupDownloadUrl` | URL | HTTPS only |
| `sha256SumsUrl` | URL | Same release |
| `releaseNotesUrl` | URL | GitHub release page |
| `publishedAt` | ISO-8601 | For “how old is this” display |

### UpdateCheckResult

Ephemeral outcome of a check operation.

| Field | Type | Rules |
|-------|------|--------|
| `checkedAt` | timestamp | UTC |
| `currentVersion` | semver | From running binary |
| `latestVersion` | semver optional | When channel reachable |
| `status` | enum | `UpToDate`, `UpdateAvailable`, `Offline`, `ChannelError`, `ParseError` |
| `detail` | string optional | User-safe message |

### UpdateSession

Tracks one user-initiated apply flow.

| Field | Type | Rules |
|-------|------|--------|
| `targetVersion` | semver | |
| `phase` | enum | `Downloading`, `Verifying`, `Installing`, `Completed`, `Failed`, `Cancelled` |
| `downloadPath` | path | Under `%TEMP%\win2ap-updates\` |
| `bytesDownloaded` | u64 | Progress UI |
| `errorCode` | string optional | Support |

### AppSettings extension (persisted)

Stored in existing `%LOCALAPPDATA%\win2ap\settings.json` (camelCase).

| Field | Type | Default | Rules |
|-------|------|---------|--------|
| `updateCheckMode` | `"automatic"` \| `"manual"` | `"automatic"` | FR-008 |
| `updateLastCheckAt` | string optional | null | ISO-8601 |
| `updateLastStatus` | string optional | null | Last `UpdateCheckResult.status` |
| `updateOfferedVersion` | string optional | null | Cleared when on ≥ that version |
| `updateFailureStreak` | number | `0` | Drives backoff |

## State transitions

### UpdateSession

```text
(idle) → Downloading → Verifying → Installing → Completed
              ↓           ↓            ↓
          Cancelled    Failed       Failed
```

- **Downloading → Verifying**: setup exe fully written; sums file fetched.
- **Verifying → Installing**: SHA-256 matches manifest line for setup filename.
- **Installing → Completed**: installer process exit code success; temp artifacts deleted.

### Automatic check scheduler

```text
On tray ready: if automatic && !in_backoff → check
Every 24h while running: same
On manual "Check for updates": always check (no backoff skip for manual)
```

Backoff: after `updateFailureStreak >= 3`, skip automatic checks until `min(2^streak hours, 168 hours)` elapsed since `updateLastCheckAt`.

## Relationships

- **Installed product version** ← compiled into `win2ap.exe`; must match Windows Apps & Features **DisplayVersion** from Inno.
- **Per-user application data** ← unchanged location (`AppPaths::data_dir()`); updater must not delete on upgrade.
- **Update channel metadata** ← GitHub Release assets; one manifest per release tag.