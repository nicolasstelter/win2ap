# CLI Contract: `win2ap stream`

## Commands (extended)

```text
win2ap stream <host> [options]
win2ap stream --pick [options]
```

### New options

| Flag | Argument | Description |
|------|----------|-------------|
| `--delay-ms` | integer | Playback delay in milliseconds (30–500). Overrides saved settings for this run only. |
| `--quality` | `balanced` \| `fidelity` \| `stable` | Quality preset for this run only. |

Existing flags (`--port`, `--pin`, `--name`) unchanged.

## Behavior

1. Load `AppSettings` from `%LOCALAPPDATA%\win2ap\settings.json`.
2. Merge CLI flags into effective profile (see `research.md` precedence).
3. Pass resolved values to `AirPlayStreamSession.StartAsync` (new optional parameter or internal resolver).
4. Print effective preset and delay when streaming starts (stdout).
5. Write human-readable lines to `%LOCALAPPDATA%\win2ap\stream.log` on session start, e.g.  
   `stream profile: quality=balanced delay=80ms (source=settings)`.

## Help text

`win2ap help` / usage block MUST document new flags and point to tray **Streaming quality…** for persistent changes.

## Exit codes

Unchanged; invalid `--delay-ms` or `--quality` → argument error, exit `1`, message on stderr.