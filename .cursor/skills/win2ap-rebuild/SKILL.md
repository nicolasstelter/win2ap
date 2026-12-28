---
name: win2ap-rebuild
description: >-
  Rebuild win2ap release binary (win2ap.exe) under target/release. Use after
  Rust changes to win2ap-core or the win2ap crate.
---

# win2ap rebuild (Rust)

## When to use

- User says **rebuild**, **refresh win2ap**, or after editing `crates/win2ap-core/` or `crates/win2ap/`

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

2. **Verify**:

   ```powershell
   Test-Path target\release\win2ap.exe
   .\target\release\win2ap.exe help
   ```

## One-liner

```powershell
cargo build --release -p win2ap; .\target\release\win2ap.exe help
```

## Report to user

Path to `target\release\win2ap.exe` and remind them pairing lives in `%LOCALAPPDATA%\win2ap\pairings\`.