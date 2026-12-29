# Quickstart: Receive from iPhone

1. Build: `cargo build --release -p win2ap`
2. Tray → **Receive from iPhone** (or `win2ap receive`)
3. iPhone: same Wi‑Fi, Control Center → AirPlay → pick PC name
4. Enter PIN shown in `%LOCALAPPDATA%\win2ap\stream.log` if prompted
5. Play music; audio on PC speakers
6. Stop: toggle receive off or disconnect AirPlay on phone

**Cannot** stream to TV while receive is on (stop one first).

If the iPhone does not connect, run **Settings → Allow receive mode in Windows Firewall** or:

```powershell
win2ap firewall receive
```

Your PC’s Wi‑Fi profile should be **Private**, not Public.