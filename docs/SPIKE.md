# AirPlay 2 spike (`ap2_spike`)

## Stack

| Layer | Crate / location | Role |
|-------|------------------|------|
| **Protocol (wire)** | **cidermill-airplay** 0.11.0 (crates.io) | HAP pairing, RTSP session, `RealtimeSender`, receiver host; GPL in release binary |
| **Integration contracts** | **`iopp_ap`** (path: `../../coding/iopp/packages/iopp_ap`) | WASAPI frame size, ALAC/HAP/RTSP/RTP/NTP/mDNS kit traits; win2ap **`adapters/`** implement traits and call cidermill where needed |
| **Product** | **win2ap-core** `sender.rs`, `StreamSession`, `CaptureFanout` | Capture, profiles, health, multi-speaker fanout gating |

**Decision: GO** for cidermill on the wire, with **iopp** as the stable integration surface for kits and tests (`adapters::cidermill`, `adapters::wasapi`, …). Re-pair once after legacy Node pairings (not byte-compatible with cidermill storage).

## Run

```powershell
cargo run -p ap2_spike -- <APPLE_TV_IP> --port 7000
# or with PIN already on TV:
$env:WIN2AP_PIN = "1234"
cargo run -p ap2_spike -- <APPLE_TV_IP> --port 7000 --pin $env:WIN2AP_PIN
```

Full smoke (discover → spike → 45 s stream): `./scripts/hw-smoke.ps1`

Pairing path: HAP `show_pin` / `pair_hap` (same as main app). Rust stores only:

```json
{ "credentials": "<HapCredentials::to_storage_string()>" }
```

`parse_stored_credentials` also accepts the same string through **`iopp_ap::hap::HapCredential`** (via `adapters::cidermill::parse_hap_credential`).

## Go / no-go checklist

| Step | Expected | 2026-12-28 (Heimkino @ 192.168.178.117) |
|------|----------|----------------------------------------|
| mDNS discover | Receiver listed | **Pass** — `Heimkino`, 13 TXT records |
| TCP :7000 | Connect | **Pass** |
| Pair with on-screen PIN | File written | **Pending** — legacy `pairings/*.json` from Node not importable; **re-pair once** |
| Second connect | No PIN | **Pass** (2026-12-28 after pair-verify fix) |
| Media session SETUP | 2xx | **Pass** after `authenticate(Stored)` post-PIN |
| 30 s audible stream | Hear audio | Run `hw-smoke.ps1` after re-pair |
| Stop/start 5× | No stuck TV session | Manual after re-pair |

### Environment

- Receiver: **Heimkino** (192.168.178.117:7000)
- PC: win2ap Rust `target/release/win2ap.exe` / `cargo run -p win2ap`
- **iopp** repo expected at `C:\Users\info\dev\coding\iopp` (path dependency in root `Cargo.toml`)
- Legacy pairing had Node fields (`pairing_id`, `seed`, `private_key`); migration strips label prefix but **cannot** map keys → use tray or `ap2_spike --pin`.

### Blockers

None for crate choice. Only blocker was **pairing format change** (documented in README).

### Notes

After re-pair, run [`specs/002-iphone-stream-stability/contracts/stability-benchmark.md`](../specs/002-iphone-stream-stability/contracts/stability-benchmark.md) Procedures A–D on the same LAN.