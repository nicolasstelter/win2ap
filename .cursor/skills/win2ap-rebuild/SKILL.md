---
name: win2ap-rebuild
description: >-
  Quit/stop the running win2ap tray app and rebuild win2ap.exe under
  target/release. Use when the user says quit, stop, rebuild, refresh win2ap,
  or after Rust changes to win2ap-core or the win2ap crate.
---

# win2ap quit & rebuild (Rust)

## When to use

- User says **quit**, **stop**, **exit**, or **close** win2ap (tray app)
- User says **rebuild**, **refresh win2ap**, or **quit and rebuild**
- After editing `crates/win2ap-core/` or `crates/win2ap/`

There is no CLI to quit the tray: use PowerShell below (or tray **Stop streaming** then **Exit** manually).

## Prerequisites

- Repo root (contains root `Cargo.toml`)
- Rust 1.89+ (`rust-toolchain.toml`)

## Quit win2ap only

Run from any shell. Stops every `win2ap` process (tray and any `win2ap settings` child).

```powershell
Get-Process win2ap -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1
```

Verify nothing is left (optional):

```powershell
Get-Process win2ap -ErrorAction SilentlyContinue
```

If a row still appears, wait a second and run `Stop-Process` again. A locked `target\release\win2ap.exe` during build means quit did not finish.

## Rebuild (always quit first)

**Agents must run the quit commands before `cargo build`** when replacing `target\release\win2ap.exe`.

```powershell
Get-Process win2ap -ErrorAction SilentlyContinue | Stop-Process -Force
Start-Sleep -Seconds 1
cargo build --release -p win2ap
```

## Verify build

```powershell
Test-Path target\release\win2ap.exe
.\target\release\win2ap.exe help
```

## One-liner (quit + rebuild + help)

```powershell
Get-Process win2ap -ErrorAction SilentlyContinue | Stop-Process -Force; Start-Sleep -Seconds 1; cargo build --release -p win2ap; .\target\release\win2ap.exe help
```

## Report to user

- Whether win2ap was running and was stopped
- Path to `target\release\win2ap.exe`
- Pairings remain in `%LOCALAPPDATA%\win2ap\pairings\`