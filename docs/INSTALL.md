# Install win2ap (Windows)

Stream Windows system audio over **AirPlay 2** to Apple TV, HomePod, and other speakers on your network.

## Requirements

- Windows 10 version 1809 or later, or Windows 11 (**64-bit**)
- PC and AirPlay speakers (TV, HomePod, etc.) on the same network
- **[VB-Audio Virtual Cable](https://vb-audio.com/Cable/)** recommended for best audio routing (optional during win2ap setup, or install later; loopback mode works without it — see Settings)

No Rust, Git, or developer tools are required to **install** the app.

## Download

1. Open the project **[Releases](https://github.com/nicolasstelter/win2ap/releases)** page on GitHub.
2. Download **`win2ap-{version}-x64-setup.exe`** for the release you want.
3. Optional: verify `SHA256SUMS.txt` from the same release (compare hash of the setup file).

Official builds are published when maintainers push a version tag (e.g. `v0.2.0`). Download only from this repository’s Releases to avoid tampered copies.

### SmartScreen / “Unknown publisher”

The installer may show a Windows SmartScreen warning if the build is not code-signed. Use **More info → Run anyway** only when you downloaded from the official Releases page above.

## Install

1. Run the setup exe.
2. Accept the MIT license; read the corresponding-source notice on the last wizard page (GPL).
3. Keep the default install location (`%LOCALAPPDATA%\Programs\win2ap`) unless you have a reason to change it — this is a **per-user** install and does not require administrator rights on most PCs.
4. Optionally create a desktop shortcut.
5. Optionally install **VB-Audio Virtual Cable** (checked by default). This runs VB-Audio’s driver setup and may prompt for Administrator approval; a reboot may be required afterward.
6. Finish the wizard and launch **win2ap** from the Start menu.

The notification-area (tray) icon appears. **Left-click** to start streaming; **right-click** for menu and **Settings…**.

If VB-Cable is not installed, win2ap shows a short note about audio routing on first launch. You can install it from the win2ap setup wizard, from [vb-audio.com](https://vb-audio.com/Cable/), or use loopback mode in Settings.

## Your data

Settings, paired receivers, and logs are stored per Windows user:

| Item | Location |
|------|----------|
| Settings | `%LOCALAPPDATA%\win2ap\settings.json` |
| Pairings | `%LOCALAPPDATA%\win2ap\pairings\` |
| Log | `%LOCALAPPDATA%\win2ap\stream.log` |

These files are **not** inside the install folder.

## Upgrade

**Recommended:** After installing from the official setup exe, use **Check for updates** or **Install update** from the tray menu or **Settings → Updates**. win2ap downloads the new setup from GitHub, verifies the checksum, and upgrades in place. Your settings and pairings in `%LOCALAPPDATA%\win2ap\` are kept unless release notes say otherwise.

You can turn off automatic checks under **Settings → Updates** (manual checks only).

**Fallback:** Download and run the **newer** setup exe from [Releases](https://github.com/nicolasstelter/win2ap/releases) yourself—the same data folder is preserved.

## Uninstall

1. **Settings → Apps → Installed apps**
2. Select **win2ap** → **Uninstall**

This removes the program from `%LOCALAPPDATA%\Programs\win2ap\`, Start menu shortcuts, and sign-in auto-start entries for win2ap. It does **not** delete `%LOCALAPPDATA%\win2ap\` (settings and pairings remain if you reinstall later).

Close win2ap from the tray (Exit) if the uninstaller asks you to close the app first.

## Multiple people on one PC

Each Windows user account installs and runs their own copy. Settings and pairings are separate per account.

## Firewall

The first time you stream to a TV, win2ap may ask to **allow inbound UDP** from that receiver (Administrator approval). Say **Yes** if Windows prompts you.

If you hear no sound on the TV later, right-click the tray icon and choose **No sound on TV? Allow in Windows Firewall…**, or open **Settings… → Troubleshooting**.

## Licenses and source code

- **win2ap application sources** in this repository are under the [MIT License](../LICENSE).
- The distributed `win2ap.exe` includes **cidermill-airplay** (GPL-3.0-or-later) for AirPlay streaming.

The installer shows the MIT license during setup and a **corresponding source** notice when you finish. After install, open the install folder (default `%LOCALAPPDATA%\Programs\win2ap\`) and read:

| File | Contents |
|------|----------|
| `NOTICE` | Third-party components and trademark notice |
| `SOURCE_OFFER.txt` | Link to the GitHub tag matching this release version |
| `GPL-3.0.txt` | GNU GPL v3 text (AirPlay sender library) |

In the app, **Settings → About** shows the version and links to these files when installed.

For a given release `0.2.0`, source is at `https://github.com/nicolasstelter/win2ap/releases/tag/v0.2.0` (or the archive zip for that tag).

**Trademarks:** AirPlay, Apple TV, HomePod, and other Apple names are trademarks of Apple Inc. win2ap is an independent project and is not affiliated with Apple.

## Building from source

Developers can still build from the repository — see the **Build** section in [README](../README.md).