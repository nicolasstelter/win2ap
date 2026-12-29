# Research: Apple TV headphone route

## Decision: Use **MRP** via **`pyatv-rs`** (MIT) in an adapter

**Rationale**:

- Switching Apple TV output to Bluetooth AirPods is **`Audio.set_output_devices`** on **MRP** (`ModifyOutputContextRequestMessage`), not RAOP send. cidermill-airplay only models a subset of MediaRemote commands on the **sender** session.
- [pyatv](https://pyatv.dev/) documents `output_devices` / `set_output_devices`; [pyatv-rs](https://github.com/SkrOYC/pyatv-rs) reimplements this in Rust (MIT), compiles on Windows, and shares pyatv’s `~/.pyatv.conf` JSON schema.
- tvOS 15+ tunnels MRP inside AirPlay; pyatv-rs `connect()` handles **AirPlay tunnel + MRP** when `_mediaremotetv._tcp` is absent.

**Alternatives rejected**:

| Alt | Why not |
|-----|---------|
| Extend cidermill `MrCommand` only | No output-device command modeled; still need full MRP client + pairing |
| cidermill-apple-ble | BLE status only; cannot route TV audio |
| Shell out to Python pyatv | Extra runtime dependency; harder to ship in installer |
| Vendor MRP from scratch | Large protobuf + pairing surface; pyatv-rs already proven |

## Decision: Optional Cargo feature `atv-mrp-route`

**Rationale**: pyatv-rs pulls protobuf/audio codecs; default release builds stay lean; installer can enable feature when ready.

## Decision: Soft-fail routing (default)

**Rationale**: FR-005 — users still hear TV speakers if MRP fails; log health episode for support.

## One-time user actions (cannot eliminate entirely)

- **MRP/Companion pair**: PIN may appear **on TV** once (same as Home Assistant / pyatv first setup).
- **AirPods on TV**: If buds were never paired to the TV, user must connect them **once** via TV (remote or auto-prompt) so they appear in `output_devices`.