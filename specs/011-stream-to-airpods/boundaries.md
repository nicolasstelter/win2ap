# Feature boundaries: 011 Stream to AirPods

Governance: [.specify/memory/constitution.md](../../.specify/memory/constitution.md) principles **I–II**. Structural reference: [docs/architecture.md](../../docs/architecture.md).

## Concerns touched

| Concern | 011 changes |
|---------|-------------|
| **Orchestration** | `speaker`, `settings`, `profile`, `discovery` (classifier), `session` (log/confirm hooks only) |
| **Presentation** | `tray`, `ui/settings`, `cli` (badges, guidance, confirm, flags) |
| **Contracts** | None (no new `iopp_*` kit APIs required) |
| **Adapters** | **No changes** — personal listening reuses outbound send unchanged |
| **Wire / vendor** | **No changes** — no new `cidermill-airplay` or BLE dependencies |

## Allowed imports (new or modified code)

### `win2ap-core` orchestration modules

May import:

- `iopp_ap` **contract** items already used (`mdns::PeerRecord`, `ErrorKind`, `ProtocolError`, `wasapi` frame constants via existing `audio` types)
- Sibling orchestration: `speaker`, `settings`, `profile`, `discovery`, `session`
- `anyhow` for product errors

Must **not** import:

- `cidermill_airplay` or `cidermill-airplay` (use existing `adapters::cidermill*` call sites only — do not add new ones in 011)
- `mdns_sd` directly (use `adapters::mdns` / kit browse like `discovery.rs` today)
- `cidermill-apple-ble` or any BLE stack

### `win2ap` shell

May import:

- `win2ap_core::{settings, speaker, discovery, session, …}` public API

Must **not** import:

- `cidermill_airplay`, `iopp_ap`, or `adapters::*` (shell stays thin per constitution **III**)

## Persistence

- Domain types in `settings.json` are **product** structs (`SpeakerPrefs`, `AppSettings`); no vendor credential shape changes.
- Pairing files remain adapter-written; 011 does not alter HAP storage layout.

## Tests

- Unit tests for `classify_receiver`, `profile_for_speaker`, merge policy: **no LAN**, no cidermill session.
- Optional: construct `iopp_ap::mdns::PeerRecord` in tests via `RaopReceiver::to_peer_record()` for kit-shaped fixtures.

## Explicit non-goals

- Proposing new `iopp_mdns::ReceiverClass` in the upstream iopp repo (product heuristic until a second consumer exists).
- Optional cidermill ↔ iopp upstream compat features ([cidermill-iopp-hap-proposal.md](../../docs/cidermill-iopp-hap-proposal.md)) — unrelated to 011.