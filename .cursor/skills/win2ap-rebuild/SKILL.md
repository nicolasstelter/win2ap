---
name: win2ap-rebuild
description: >-
  Rebuild win2ap release binary (win2ap.exe) and copy setup-firewall.ps1 into
  release/scripts. Use after Rust changes to win2ap-core or the win2ap crate.
---

# win2ap rebuild (Rust)

## When to use

- User says **rebuild**, **publish**, **update release**, or **refresh win2ap**
- After editing `crates/win2ap-core/` or `crates/win2ap/`

## Prerequisites

- Repo root (contains root `Cargo.toml`)
- Rust 1.89+ (`rust-toolchain.toml`)

## Steps (from repo root)

0. **Stop running app** (optional but avoids file locks):

   ```powershell
   Stop-Process -Name win2ap -Force -ErrorAction SilentlyContinue
   Start-Sleep -Seconds 1
   ```

1. **Release build**:

   ```powershell
   cargo build --release -p win2ap
   ```

2. **Stage release folder**:

   ```powershell
   New-Item -ItemType Directory -Force -Path release\scripts | Out-Null
   Copy-Item target\release\win2ap.exe release\ -Force
   Copy-Item scripts\setup-firewall.ps1 release\scripts\ -Force
   ```

3. **Verify**:

   ```powershell
   Test-Path release\win2ap.exe; Test-Path release\scripts\setup-firewall.ps1
   .\release\win2ap.exe help
   ```

## One-liner

```powershell
cargo build --release -p win2ap; New-Item -ItemType Directory -Force -Path release\scripts | Out-Null; Copy-Item target\release\win2ap.exe release\ -Force; Copy-Item scripts\setup-firewall.ps1 release\scripts\ -Force
```

## Report to user

Paths to `release\win2ap.exe` and remind them pairing lives in `%LOCALAPPDATA%\win2ap\pairings\`.