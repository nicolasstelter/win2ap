# Boundaries: 013 Apple TV headphone route

| Layer | Role |
|-------|------|
| **Orchestration** | `atv_route.rs`, `session` hook before send, `settings` |
| **Adapter** | `adapters/pyatv_mrp.rs` — only module that imports `pyatv` |
| **Outbound AirPlay** | Unchanged (`adapters/cidermill_outbound`) |

**Forbidden**: `pyatv` / `pyatv_*` imports outside `adapters/pyatv_mrp.rs` (feature-gated).

**Storage**: `%LOCALAPPDATA%\\win2ap\\atv_mrp.json` via `pyatv_core::FileStorage`.