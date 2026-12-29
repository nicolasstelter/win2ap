# Feature Specification: Apple TV headphone route (MRP)

**Branch**: `013-atv-headphone-route`  
**Created**: 2026-12-29  
**Status**: Draft  

**Input**: Stream PC audio to Apple TV over AirPlay, then **automatically** switch the TV’s audio output to the user’s AirPods—**without using the Siri Remote** on each session.

**Related**: [011-stream-to-airpods](../011-stream-to-airpods/spec.md) (personal listening UX); outbound send unchanged.

## User Scenarios

### P1 — One-time TV control pairing, then hands-off streaming

The user pairs win2ap with their Apple TV **once** for **MRP** (and Companion when tvOS requires it), entering any PIN on the TV screen that single time. After that, starting a stream to **Heimkino** (or a configured Apple TV speaker) **routes output to saved AirPods device IDs** before audio flows.

**Acceptance**: Second and later stream starts do not require remote interaction; audio is audible in AirPods within the same time bounds as manual TV routing.

### P2 — Discover and save AirPods output IDs

While AirPods are connected to the TV (user may use remote **once** to connect buds), the user runs a CLI or settings action to **list `output_devices`** and pick the Bluetooth AirPods entry. IDs persist in `settings.json`.

### P3 — Honest failure

If MRP credentials are missing, output IDs empty, or tvOS rejects the command, win2ap **still streams to the TV** and logs a clear `[health] episode=atv_route_*` with recovery steps (re-pair, refresh output list).

## Functional requirements

- **FR-001**: Optional **`atvHeadphoneRoute.enabled`** applies only when the stream target matches configured Apple TV `speakerId` (`host:port`).
- **FR-002**: Before outbound AirPlay audio starts, when enabled, the product MUST send **MRP `set_output_devices`** (or equivalent) with the configured UID list.
- **FR-003**: MRP credentials MUST persist under `%LOCALAPPDATA%\\win2ap\\atv_mrp.json` (pyatv-compatible storage).
- **FR-004**: Pairing commands MUST support **MRP** and **Companion** for modern Apple TV 4K.
- **FR-005**: Failure to route MUST NOT block streaming to the TV unless the user enables **strict** mode (default: soft-fail).

## Non-goals

- Pairing AirPods to the TV over Bluetooth from Windows (user still connects buds to TV **once** via TV UI if never paired).
- Controlling non–Apple-TV receivers.
- cidermill-apple-ble.

## Success criteria

- **SC-001**: After one-time pairing and saved AirPods UID, 9/10 stream starts play in AirPods without remote use.
- **SC-002**: Soft-fail: if routing fails, TV stream still starts and user sees actionable log line.