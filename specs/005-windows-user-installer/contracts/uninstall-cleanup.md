# Contract: Uninstall cleanup

## Windows Apps registration

Inno Setup per-user install creates standard uninstall registry entries under:

`HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Uninstall\{InnoAppId}_is1`

Uninstall via **Settings → Apps → Installed apps → win2ap → Uninstall** MUST invoke the generated uninstaller and remove the Apps entry on success.

## Files removed

On successful uninstall:

- Entire install root (`%LOCALAPPDATA%\Programs\win2ap\` or user-chosen path), including `win2ap.exe`, `scripts\`, `LICENSE`, `NOTICE`, `SOURCE_OFFER.txt`, `GPL-3.0.txt`, and uninstaller stubs
- Start menu shortcuts created by installer
- Desktop shortcut if user opted in at install time

## Files retained (default)

| Path | Reason |
|------|--------|
| `%LOCALAPPDATA%\win2ap\settings.json` | User preferences |
| `%LOCALAPPDATA%\win2ap\pairings\` | Paired receivers |
| `%LOCALAPPDATA%\win2ap\stream.log` | Diagnostic history |

User-facing install guide MUST state that uninstall removes the app but keeps settings/pairings unless a future "remove all data" option is added.

## Registry cleanup (required)

During uninstall, remove sign-in launch registration:

| Hive | Key | Value name | Action |
|------|-----|------------|--------|
| `HKCU` | `Software\Microsoft\Windows\CurrentVersion\Run` | `win2ap` | **Delete** if present |

Matches [003 windows-run-registration](../../003-windows-autostart/contracts/windows-run-registration.md).

## Process handling

If `win2ap.exe` is running during uninstall:

- Installer SHOULD prompt to close the app or use Inno `CloseApplications` filter for `win2ap.exe`
- If user declines, uninstall aborts with clear message (no half-removed install without user acknowledgment)

## Reinstall

After uninstall, running a new setup exe performs a **fresh install** to default location; retained `%LOCALAPPDATA%\win2ap\` data is picked up automatically on first launch.