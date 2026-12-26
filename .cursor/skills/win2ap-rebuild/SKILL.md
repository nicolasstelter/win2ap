---
name: win2ap-rebuild
description: >-
  Rebuild win2ap release binaries (win2ap.exe, win2ap-capture.exe) and refresh
  Node scripts in release/scripts. Use when the user asks to rebuild, publish,
  refresh release, or after C#/JS changes to the streaming stack.
---

# win2ap rebuild

## When to use

- User says **rebuild**, **publish**, **update release**, or **refresh win2ap**
- After editing `src/WinAirPlay/`, `src/WinAirPlay.Capture/`, or `scripts/`

## Prerequisites

- Repo root: directory containing `package.json` and `src/WinAirPlay/`
- [.NET 8 SDK](https://dotnet.microsoft.com/download)
- [Node.js](https://nodejs.org/) on PATH

## Steps (run from repo root)

Run in order. Use the Shell tool; do not only tell the user to run commands.

0. **Stop running app** (publish overwrites `release\win2ap.exe`; a locked file fails the build):

   ```powershell
   Stop-Process -Name win2ap,win2ap-capture -Force -ErrorAction SilentlyContinue
   Start-Sleep -Seconds 1
   ```

   If publish still reports *Access denied* on `release\win2ap.exe`, ask the user to exit the tray icon, then retry.

1. **Node dependencies** (runs `postinstall` → `scripts/patch-airplay-lib.js`):

   ```powershell
   npm install
   ```

2. **Publish tray/CLI app** → `release\win2ap.exe`:

   ```powershell
   dotnet publish src/WinAirPlay/WinAirPlay.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release
   ```

3. **Publish capture helper** → `release\win2ap-capture.exe`:

   ```powershell
   dotnet publish src/WinAirPlay.Capture/WinAirPlay.Capture.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release
   ```

4. **Copy sender scripts** (includes `airplay-send.js`):

   ```powershell
   New-Item -ItemType Directory -Force -Path release\scripts | Out-Null
   Copy-Item scripts\* release\scripts\ -Force
   ```

5. **Verify** (optional but recommended):

   ```powershell
   Test-Path release\win2ap.exe; Test-Path release\win2ap-capture.exe; Test-Path release\scripts\airplay-send.js
   ```

## Failure notes

| Issue | Action |
|-------|--------|
| Publish fails with file locked | Ask user to exit tray `win2ap.exe` and stop any `stream` session, then retry publish |
| Missing `node_modules` | Re-run `npm install` |
| AirPlay pairing issues after update | Unrelated to build; pairings live in `%LOCALAPPDATA%\win2ap\pairings\` |

## One-liner (same steps)

```powershell
npm install; dotnet publish src/WinAirPlay/WinAirPlay.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release; dotnet publish src/WinAirPlay.Capture/WinAirPlay.Capture.csproj -c Release -r win-x64 --self-contained true -p:PublishSingleFile=true -o release; New-Item -ItemType Directory -Force -Path release\scripts | Out-Null; Copy-Item scripts\* release\scripts\ -Force
```

## Report to user

- Confirm all three artifacts exist under `release\`
- Note they should restart the tray app from `release\win2ap.exe` to pick up changes