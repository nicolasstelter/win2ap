# Quickstart: Validate installable app updater

Prerequisites: Windows 10/11 x64 VM; two published **git tag** releases `vA` and `vB` (`B > A`) with setup exe + `SHA256SUMS.txt` + `update-manifest.json` (after workflow change); or local mock HTTP server serving fixture manifest and files.

## 1. Install baseline

1. Install `win2ap-A-x64-setup.exe` from release A.
2. Launch from Start; confirm Settings shows **Version A**.
3. Pair a test receiver and change a visible setting (e.g. stability profile).

## 2. Automatic detection

1. Ensure Settings → Updates → **Automatic** checks enabled.
2. Publish or point `WIN2AP_UPDATE_MANIFEST_URL` (dev override) at manifest for version B.
3. Restart win2ap.
4. Within one session, expect tray notification **Update available** with version B.

## 3. Manual check (up to date)

1. Upgrade to B via updater or installer.
2. Choose **Check for updates**.
3. Expect **You're up to date** with version B.

## 4. Apply update in-app

1. From baseline A, when B is offered, choose **Install update**.
2. Confirm dialog; wait for download + install (progress visible).
3. App restarts; Settings shows **Version B**.
4. Confirm prior setting and pairing still present.

## 5. Stream deferral

1. Start streaming to a receiver.
2. Trigger **Install update**.
3. Expect warning; confirm update does not start until stream stopped.

## 6. Integrity failure

1. Serve manifest pointing to setup exe but provide `SHA256SUMS.txt` with wrong hash (test harness).
2. Attempt update; expect failure message and unchanged Version A in Installed apps.

## 7. Offline

1. Disconnect network.
2. **Check for updates** → offline message; app remains usable.

## 8. Manual-only mode

1. Set update check mode to **Manual**; restart.
2. With B published, run 30 minutes — no automatic notification.
3. **Check for updates** → update available.

## CI / maintainer smoke

1. On tag push, verify release assets include `update-manifest.json` schema-valid per [update-manifest.json](./contracts/update-manifest.json).
2. Verify manifest `version` equals `Cargo.toml` and setup filename.

## References

- [updater-flow.md](./contracts/updater-flow.md)
- [data-model.md](./data-model.md)
- [005 release artifacts](../005-windows-user-installer/contracts/release-artifacts.md)