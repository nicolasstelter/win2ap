# Contract: Installed application layout

## Root directory

| Scope | Path |
|-------|------|
| Default (per-user) | `%LOCALAPPDATA%\Programs\win2ap\` |

Inno Setup MUST install all application binaries and bundled files under this root (user may change folder in wizard; layout relative to root unchanged).

## Required files

| Relative path | Purpose |
|---------------|---------|
| `win2ap.exe` | Tray/CLI binary (`cargo build --release -p win2ap`) |
| `scripts\setup-firewall.ps1` | Firewall helper resolved by `AppPaths::firewall_script` |
| `LICENSE` | MIT license text |
| `NOTICE` | Third-party and GPL-family attribution |
| `SOURCE_OFFER.txt` | Version-tagged source URL for GPL corresponding source (generated at staging) |
| `GPL-3.0.txt` | GNU GPL v3 license text (from cidermill-airplay; staged at build) |

## Resolution rules (runtime)

`AppPaths::firewall_script(exe_dir)`:

1. If `{exe_dir}\scripts\setup-firewall.ps1` exists → use it.
2. Else fall back to dev-tree path (three levels up + `scripts\`) — **not relied on** in installed layout; step 1 MUST succeed for FR-008.

Tray default launch: **no CLI args** → tray mode (`main.rs`).

## Shortcuts

| Shortcut | Target | Working directory |
|----------|--------|-------------------|
| Start menu `win2ap` | `{install}\win2ap.exe` | `{install}` |
| Desktop (optional) | `{install}\win2ap.exe` | `{install}` |

Shortcuts MUST NOT pass `cargo` or relative paths into `target\release`.

## Excluded from install directory

- `%LOCALAPPDATA%\win2ap\` user data (settings, pairings, logs)
- Rust source, `Cargo.toml`, `target\` build tree

## Optional setup-time only (not copied under `{app}`)

| Staging path | Purpose |
|--------------|---------|
| `thirdparty\VBCABLE_Setup_x64.exe` | Embedded in the consumer setup exe; extracted to `{tmp}` and run only when the user selects the optional **VB-Audio Virtual Cable** task. Staged at build time from vb-audio.com (`installer/stage-dist.ps1`). |