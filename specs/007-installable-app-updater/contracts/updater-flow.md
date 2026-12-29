# Contract: In-app updater flow

## Tray entry points

| Action | Behavior |
|--------|----------|
| **Check for updates…** | Run check immediately; show result dialog (up to date / available / offline / error) |
| **Update available** badge/menu | Shown when `updateOfferedVersion` > running version and user has not dismissed for this version |
| Settings → **Updates** section | Shows current version, check mode toggle, last check time, **Check now**, link to release notes when update pending |

## Check algorithm

1. Load running `currentVersion` from `CARGO_PKG_VERSION`.
2. Fetch `UpdateManifest` via GitHub Releases API **or** `manifestUrl` override.
3. If fetch fails → `Offline` or `ChannelError`; increment `updateFailureStreak` on automatic checks only.
4. Parse `latest.version`; ignore if release is `draft` or `prerelease` unless `allowPrerelease`.
5. If `latest.version` <= `currentVersion` → `UpToDate`; clear `updateOfferedVersion` if <= current.
6. Else → `UpdateAvailable`; set `updateOfferedVersion`; show notification once per version until applied or dismissed.

## Apply algorithm (user confirmed)

1. If audio streaming active → show blocking message; offer **Cancel** or **Stop streaming and continue** (stops session, then proceeds).
2. Create `%TEMP%\win2ap-updates\{version}\`.
3. Download `SHA256SUMS.txt` then `setupFileName` with progress.
4. Parse sums file; verify lowercase hex SHA-256 of setup exe matches the line for `setupFileName`.
5. On mismatch → abort, delete partial exe, show verification failure message.
6. Spawn setup: `{setup} /VERYSILENT /SUPPRESSMSGBOXES /NORESTART` (adjust after QA if restart hook needed).
7. Request main app exit (release single-instance lock); wait for installer process exit code 0.
8. Start `{localappdata}\Programs\win2ap\win2ap.exe` (or `UsePreviousAppDir` resolved path from registry) if installer did not relaunch.
9. Delete temp directory on success.

## Installer requirements (Inno)

Existing `installer/win2ap.iss` MUST keep:

- Stable `AppId` for upgrade chain
- `CloseApplications=force` + filter `win2ap.exe`
- `UsePreviousAppDir=yes`

Optional Inno tweaks for updater-driven installs:

- Accept `/VERYSILENT` without showing license wizard on upgrade (detect `IsUpgrade`)

## Logging

Write INFO/WARN lines to existing `stream.log` (or dedicated `update.log` in data dir) for: check start/end, download path, verification result, installer exit code—no PII.

## Security

- Only **HTTPS** URLs from manifest.
- Do not execute downloaded file until checksum passes.
- Do not follow redirects to non-GitHub hosts unless `manifestUrl` override explicitly configured (dev/test).