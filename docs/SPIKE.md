# AirPlay 2 spike (`ap2_spike`)

## Crate

**cidermill-airplay** (in-process HAP pairing + ALAC realtime send).

## Run

```powershell
cargo run -p ap2_spike -- <APPLE_TV_IP> --port 7000
```

Second run should reuse `%LOCALAPPDATA%\win2ap\pairings\<host>_<port>.json` with no PIN.

## Go / no-go checklist (manual, on hardware)

| Step | Expected |
|------|----------|
| Pair with on-screen PIN | PIN prompt on TV; pairing file written |
| Second connect | No PIN |
| 30 s tone | Audible sine on TV |
| Stop/start 5× | No stuck session on TV |

## Decision

- **Go** if pairing + ALAC realtime stream works on your Apple TV / HomePod.
- **No-go** if pairing fails: try fallback crate `airplay2-rs` and update `win2ap-core` sender dependency.

Record hardware model, tvOS version, and any blockers below.

### Notes

_(Fill in after hardware run.)_