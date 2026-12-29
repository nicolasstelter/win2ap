# Quickstart: Validate Windows user installer

End-to-end checks for [spec.md](./spec.md). Use a **clean Windows 10/11 x64 VM** without Rust installed when validating consumer flows.

## Prerequisites

- Built installer locally **or** downloaded `win2ap-{version}-x64-setup.exe` from a release (see [contracts/release-artifacts.md](./contracts/release-artifacts.md)).
- Apple TV / AirPlay receiver optional for US1 tray smoke (Settings + discover sufficient).
- Contracts: [install-layout.md](./contracts/install-layout.md), [uninstall-cleanup.md](./contracts/uninstall-cleanup.md).

### Build installer locally (maintainers)

```powershell
cd C:\path\to\win2ap
cargo build --release -p win2ap
# After implementing installer/win2ap.iss:
# ISCC /DMyAppVersion=0.2.0 installer\win2ap.iss
```

Staging dir before `ISCC` MUST match [install-layout.md](./contracts/install-layout.md) (exe + `scripts\setup-firewall.ps1` + LICENSE + NOTICE).

## US1 — Install and launch from Start

1. Run `win2ap-{version}-x64-setup.exe`; accept license/notice; keep default per-user location.
2. Finish wizard; optionally enable desktop shortcut.
3. Open **Start** → launch **win2ap**.
4. **Expected**: Tray icon appears; no terminal instructions required.
5. Right-click tray → **Settings…** → open firewall help.
6. **Expected**: Firewall action resolves `setup-firewall.ps1` under install dir (no repo `target\..\..\scripts` dependency).

## US2 — Uninstall cleanly

1. In Settings → **Start with Windows** ON (if implemented).
2. **Settings → Apps → Installed apps** → **win2ap** → **Uninstall**.
3. **Expected**: App removed from list; shortcuts gone; `%LOCALAPPDATA%\Programs\win2ap\` absent.
4. `reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Run /v win2ap`
5. **Expected**: Value not found (see [uninstall-cleanup.md](./contracts/uninstall-cleanup.md)).
6. Confirm `%LOCALAPPDATA%\win2ap\settings.json` still exists (default retain).

## US3 — Upgrade preserves settings

1. Install version **A**; change a visible setting (e.g. playback delay); pair a receiver if available.
2. Install version **B** over the top (same machine, same Windows user).
3. Launch from Start.
4. **Expected**: Settings and pairings unchanged; Apps list shows version **B**.

## US4 — First-run audio guidance

1. Fresh Windows user profile **or** delete `settings.json`.
2. Ensure VB-Cable **not** installed (or disable virtual output in settings after dismiss test).
3. Launch win2ap after install.
4. **Expected**: One-time dismissible guidance mentions virtual cable / loopback and vb-audio.com; after dismiss, `audioRoutingOnboardingDismissed` true in settings.

## US5 — Two Windows accounts

1. Sign in as User **A**; install and set a distinct setting.
2. Sign in as User **B**; install separately.
3. **Expected**: User **B** does not see User **A** settings (`%LOCALAPPDATA%` is per profile).

## CI / release smoke

1. Bump `version` in root `Cargo.toml`, commit, then `git tag v{version}` and `git push origin v{version}`.
2. **Expected**: `release.yml` runs on tag push only; GitHub Release for that tag contains setup exe + `SHA256SUMS.txt`.
3. Verify `SHA256SUMS.txt` matches setup exe.
4. **Expected**: Filename `win2ap-{version}-x64-setup.exe` per [release-artifacts.md](./contracts/release-artifacts.md); tag without `v` prefix must equal `Cargo.toml` version.

## FR-009 — Single instance (installed path)

1. Launch win2ap from Start (tray visible).
2. Launch again from Start.
3. **Expected**: Only one tray icon (existing `single_instance` mutex).