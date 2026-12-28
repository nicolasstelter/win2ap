# Quickstart: Validate streaming quality & delay settings

Prerequisites: `cargo build --release -p win2ap` per [README](../../../README.md), AirPlay receiver on LAN. Commands below are from the **repo root**.

## 1. Defaults unchanged

```powershell
.\target\release\win2ap.exe stream --pick
```

**Expect**: Stream starts; `stream.log` contains a line with `delay=80ms` and `quality=balanced` (or equivalent wording).

## 2. CLI override

```powershell
.\target\release\win2ap.exe stream 192.168.1.10 --delay-ms 200 --quality stable
```

**Expect**: Log shows 200 ms and stable preset; audio noticeably later than 80 ms (clap or UI sound test).

## 3. Persist via tray

1. Run `.\target\release\win2ap.exe` (tray).
2. Right-click tray → **Streaming quality…**
3. Set **Smooth**, delay **150 ms**, Save.
4. Exit tray, reopen, open dialog again — values retained.
5. Stream to receiver.

**Expect**: `settings.json` under `%LOCALAPPDATA%\win2ap\` contains `streamingQualityPreset` and `playbackDelayMs`.

## 4. Settings used by CLI

After step 3, without flags:

```powershell
.\target\release\win2ap.exe stream --pick
```

**Expect**: Same profile as saved (150 ms, stable); log `source=settings`.

## 5. Change while streaming

1. Start stream from tray.
2. Open **Streaming quality…**, change delay, Save.

**Expect**: Notice that restart is required; stream does not crash; after Stop → Stream again, new delay applies.

## 6. Environment precedence (power users)

```powershell
$env:WIN2AP_LATENCY_MS = "120"
.\target\release\win2ap.exe stream --pick --delay-ms 60
```

**Expect**: Effective delay **60** (CLI wins); log indicates `source=cli`.

## 7. Invalid delay

```powershell
.\target\release\win2ap.exe stream 192.168.1.10 --delay-ms 10
```

**Expect**: Error before stream starts; no partial session.

## Artifacts

- Data fields: [data-model.md](../data-model.md)
- JSON shape: [settings-schema.json](./settings-schema.json)
- CLI flags: [cli-stream.md](./cli-stream.md)