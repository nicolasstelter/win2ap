# Data Model: AirPlay Receive

## ReceiveSettings (in `settings.json`)

| Field | Type | Notes |
|-------|------|-------|
| `displayName` | string? | mDNS friendly name; default COMPUTERNAME |
| `outputDeviceId` | string? | WASAPI render id; default system default |
| `listenPort` | u16 | default 7000 |

Runtime: `ReceiveService` tracks listening, connected sender summary, last error.

## receive_identity.json

Stable `deviceId`, `pairingId`, `signingKeyHex`; display name applied from settings at listen time.

## receive_controllers.json

List of paired sender HAP ids + Ed25519 public keys (`ControllerStore`).

## Log tags

`[receive]` enable/disable, pair PIN, connect, disconnect, errors.