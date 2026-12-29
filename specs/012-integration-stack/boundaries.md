# Feature boundaries: 012 Integration stack

Governance: constitution v1.0.2 **Integration stack** and principles I–II, V.

## Stack roles touched

| Role | 012 changes |
|------|-------------|
| **Contracts** | No new kit APIs required for MVP; optional follow-up in external kit repo |
| **Adapters** | New facades: send error classification, inbound receive runtime, playout delay mapping |
| **Orchestration** | `session`, `sender`, `receive/service`, `audio/render_playback`, `lib.rs` exports |
| **Presentation** | None |
| **Wire** | None (behavior unchanged) |

## Allowed imports

### Orchestration modules (`session`, `sender`, `receive`, `discovery`, `profile`, …)

May import:

- Contract integration package (errors, credentials, recovery, mdns peer types, frame constants)
- Sibling orchestration modules
- `crate::adapters::<facade>` **only** as named entry points listed in [plan.md](./plan.md) Phase B–C
- `anyhow` for product errors **provided** errors crossing worker boundaries are already contract-classified or wrapped at adapter return

Must **not** import:

- Wire-stack crate
- Host protocol bindings except via `crate::audio` / `crate::adapters` facades
- Deep adapter submodules (`adapters::cidermill_inbound::host`, etc.) from orchestration

### `adapters/*`

May import wire stack, host bindings, and full contract surface.

Must **not** import:

- `crate::profile`, `crate::stability`, `crate::health`, tray/shell crates
- Product-specific preset strings except where required to read `EffectiveStreamProfile` fields passed **in** from orchestration (outbound config)

### `win2ap` shell

Unchanged: core public API only.

## Tests

- New `integration_stack_boundary` test module: file-level allowlist/denylist for wire imports
- Existing credential parse tests stay on `parse_stored_credentials` / contract types
- No new LAN CI requirement

## Explicit non-goals

- Renaming adapter files or vendor library version bumps unless required by compile fixes
- Moving stability tier logic into contract kits