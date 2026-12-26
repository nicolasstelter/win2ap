# Contract: Node sender environment (`airplay-send.js`)

Variables set on the Node child process by `AirPlayStreamSession` after profile resolution.

## Required (existing)

| Variable | Type | Description |
|----------|------|-------------|
| `WIN2AP_LATENCY_MS` | integer | Target scheduling delay in ms (logging and packet buffer sizing). |
| `WIN2AP_LATENCY_FRAMES` | integer | RTP/audio latency in sample frames at 44100 Hz. |
| `WIN2AP_PREBUFFER_FRAMES` | integer | PCM frames to accumulate before starting playout (≥ 1). |
| `WIN2AP_PCM_PORT` | integer | TCP port for PCM from capture. |
| `WIN2AP_PIN_PORT` | integer | TCP port for PIN IPC. |
| `WIN2AP_PAIRING_DIR` | path | Pairing storage directory. |

## New

| Variable | Type | Description |
|----------|------|-------------|
| `WIN2AP_RTP_BUFFER_PACKETS` | integer | Minimum RTP packet ring size (352-sample frames). If unset, `airplay-send.js` keeps current formula from `WIN2AP_LATENCY_MS`. |

## Implementation note (for tasks phase)

`scripts/airplay-send.js` change:

```javascript
const PACKETS_IN_BUFFER = Math.max(
  Number(process.env.WIN2AP_RTP_BUFFER_PACKETS || 0),
  Math.ceil((LATENCY_MS / 1000) * 44100 / 352),
  4
);
```

Startup log line MUST include preset-unrelated technical summary (already logs latency/prebuffer; add RTP buffer packet count).

## Precedence

Values on the child process environment set by win2ap **after** resolution override any stale parent-process env for that session. Parent-level `WIN2AP_*` env vars used only during resolution, not forwarded blindly if superseded by settings/CLI.