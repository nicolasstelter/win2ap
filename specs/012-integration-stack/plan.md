# Implementation Plan: 012 Integration stack alignment

**Branch**: `012-integration-stack` (suggested) | **Date**: 2026-12-29  
**Spec**: [spec.md](./spec.md) | **Gaps**: [research.md](./research.md) | **Imports**: [boundaries.md](./boundaries.md)

## Summary

Fully enforce constitution v1.0.2 layer ownership inside the win2ap workspace: orchestration
and public API stop leaking wire types and adapter conversions; adapters expose **facades**;
CI proves the boundary. Contract kit extensions are a **parallel** track in the integration-kit
repo, not required to close SC-001–SC-006.

## Technical Context

| Item | Value |
|------|--------|
| Language | Rust 2021 (workspace `rust-version` 1.89) |
| Workspace | `win2ap-core` (engine), `win2ap` (shell), `ap2_spike` (maintainer) |
| Testing | `cargo test -p win2ap-core`; manual `scripts/hw-smoke.ps1` after send/receive refactors |
| Constraints | No GPL sources in MIT orchestration; minimal behavioral diff |
| Scale | ~6 orchestration touch files, ~3 adapter facades, 1 CI/boundary test |

## Constitution Check

*GATE: Pass before implementation phases.*

| Principle / stack rule | Plan compliance |
|------------------------|-----------------|
| I Separation of concerns | Each phase moves one class of violation to the correct role |
| II Dependency direction | Phases B–C remove wire imports from orchestration |
| III Core-first | All code changes in `win2ap-core`; shell unchanged |
| IV GPL isolation | Wire crate references only in adapters + spike |
| V Correctness at boundary | Phase A + E add tests; Phase B error facade |
| VI Observability | Phase D adapter audit: health strings OK; no new hot-path debug |
| Integration stack table | Phase F docs; facades match “translation test” |
| Product goal | No new logging-first features; tighten types at boundaries |

**Post-design re-check**: After Phase C, re-run boundary test and constitution table review.

## Architecture target

```mermaid
flowchart TB
    subgraph Orch["Orchestration"]
        SES[session]
        SND[sender]
        REC[receive/service]
        AUD[audio/render_playback]
    end
    subgraph Fac["Adapter facades"]
        ERR[classify_send_error]
        OUT[outbound::run]
        INB[InboundReceiveRuntime]
        PLA[map_playout_delay]
    end
    subgraph Adp["adapters/*"]
        CM[cidermill*]
        WA[wasapi / mdns / rtp / ntp]
    end
    subgraph Wire["Wire stack"]
        W[protocol implementation]
    end
    SES --> ERR
    SND --> OUT
    REC --> INB
    AUD --> PLA
    ERR --> CM
    OUT --> CM
    INB --> CM
    PLA --> CM
    CM --> W
    WA --> W
```

## Phases

### Phase A — Enforcement scaffold (1–2 days)

**Outcome**: CI fails on regressions; contributors know the rule.

1. Add `win2ap-core` test module `tests/integration_stack_boundary.rs` (or inline `#[cfg(test)]` in `lib.rs`):
   - Scan fixed list of orchestration paths (`session.rs`, `sender.rs`, `receive/service.rs`, `audio/render_playback.rs`, `discovery.rs`, …).
   - Assert file contents do not contain wire-stack crate identifier (same string CI uses for denylist).
2. Document allowlist: `adapters/**`, `examples/ap2_spike/**`, optional `adapters/**/tests`.
3. Extend [boundaries.md](./boundaries.md) with the canonical orchestration path list.
4. Optional: `scripts/check-integration-boundaries.sh` wrapping the same logic for pre-commit.

**Exit**: SC-001, SC-006 mechanism in place (may fail until Phase B).

---

### Phase B — Orchestration purity: send path (2–3 days)

**Outcome**: Session and sender satisfy SC-002, SC-003.

1. **`adapters` facade**  
   - Add `adapters::cidermill::classify_send_error(err: &anyhow::Error) -> ClassifiedError`  
     Consolidates wire downcast + existing kit downcasts + `classify_airplay_ref`.
2. **`session.rs`**  
   - Replace private `classify_send_error` body with one call to the facade.
3. **`sender.rs`**  
   - Change `OutboundConfig` / `cidermill_outbound::run` to take `Option<HapCredential>` (contract type).  
   - Remove `to_cidermill_credentials` from `sender.rs`; perform conversion inside outbound adapter only.
4. **`lib.rs`**  
   - Remove public `CidermillAlac` and `CidermillSession` re-exports (or `#[doc(hidden)]` if spike needs them via `adapters::` path).  
   - Keep contract re-exports (`FramePcm`, `Direction`, `ErrorKind`) and product types.

**Tests**: Existing credential parse tests unchanged; add unit test for facade classifying a wrapped contract error.

**Exit**: Boundary test passes for `session.rs`, `sender.rs`; `cargo test -p win2ap-core`.

**Manual**: `hw-smoke.ps1` or short stream to one receiver.

---

### Phase C — Orchestration purity: receive + playout (2–3 days)

**Outcome**: SC-004, SC-005.

1. **Playout delay type**  
   - Add `audio::playout::QueueDelay` (or `receive::PlayoutDelay`) with `Known(Duration)` / `Unknown`.  
   - `WasapiPcmSink::delay` returns that type.  
   - Inbound host maps contract/product delay → wire sink delay at the single call site.
2. **Inbound facade**  
   - In `adapters/cidermill_inbound/mod.rs`, define `InboundReceiveRuntime` (name TBD) with methods matching what `ReceiveService` needs:  
     `load_identity`, `register_mdns`, `spawn_host(listener, options, stop, log)`, controller store access.  
   - Move `HostOptions` construction defaults that are product-derived (display name, port) to parameters from `ReceiveService`.
3. **`receive/service.rs`**  
   - Import only the facade + `AppSettings` / logging; no `host`, `controller_store` submodule paths.

**Tests**: Receive unit tests if present stay; add small test for `QueueDelay` mapping helper in adapter.

**Exit**: Boundary test clean for `receive/service.rs`, `audio/render_playback.rs`.

---

### Phase D — Adapter discipline audit (1–2 days)

**Outcome**: No product policy hiding in hot loops (constitution stack “adapters MUST NOT own presets/tiers”).

1. Review `cidermill_outbound.rs` for:
   - Stability tier or preset decisions → should only **read** `EffectiveStreamProfile` fields passed in; tier **changes** belong in orchestration/`stability` (already mostly true—document exceptions).
   - Tray-specific strings → OK if passed via `on_log`; no direct tray coupling.
2. Review inbound `host.rs` health lines: use contract formatters; product episode prefix `[health]` may stay as log convention (orchestration filter owns taxonomy—align episode names with `health.rs` if mismatched).
3. Remove any stray `dbg!` / speculative logging in adapter hot paths (keep user-meaningful health lines).

**Exit**: Short audit note appended to [research.md](./research.md) “Phase D closed” with any intentional exceptions.

---

### Phase E — Test matrix (1–2 days)

**Outcome**: Constitution V satisfied beyond import lint.

| Layer | Test |
|-------|------|
| Contract bridge | Existing `adapters::cidermill` unit tests + `classify_send_error` cases |
| Orchestration | `RecoveryMachine` + speaker give-up policy (existing); add classifier facade test from session if missing |
| Adapter fake | Optional: outbound config accepts credentials without conversion in sender test (mock by testing conversion function in adapter only) |
| Spike | `ap2_spike` still compiles using `adapters` or public credential APIs |

**Exit**: SC-006 green; coverage of error mapping table (HAP, RTSP, RTP, WASAPI, wire).

---

### Phase F — Documentation sync (0.5 day)

1. Update [docs/architecture.md](../../docs/architecture.md):
   - Mirror constitution integration stack diagram (roles).
   - Add “Facade entry points” subsection listing classify, outbound run, inbound runtime.
2. Add one line to [specs/README.md](../README.md) pointing maintainers to 012 for stack governance.
3. Ensure new features copy stack-role wording from constitution VII into `boundaries.md` template usage.

**Exit**: SC-007.

---

### Phase G — Contract kit follow-ups (parallel, external)

Not required to mark 012 done; schedule when a second product needs the same port.

| Item | Owner | Deliverable |
|------|--------|-------------|
| Playout delay contract type | Integration kit repo | Shared enum + inbound integration doc |
| Optional wire-library compat | Vendor fork / upstream MR | HAP/RTP `From` impls per existing proposals in `docs/` |
| Outbound stream trait | Kit repo | Lets spike test without full adapter module |

Track as kit issues; win2ap adapters adopt when published.

## Project structure (this feature)

```text
specs/012-integration-stack/
├── spec.md
├── plan.md          # this file
├── research.md
├── boundaries.md
├── tasks.md
└── contracts/
    └── orchestration-import-denylist.md   # Phase A

crates/win2ap-core/
├── src/adapters/
│   ├── cidermill.rs          # + classify_send_error
│   ├── cidermill_outbound.rs # credential conversion inward
│   └── cidermill_inbound/mod.rs  # + facade
├── src/session.rs            # thinner errors
├── src/sender.rs               # HapCredential only
├── src/receive/service.rs    # facade only
├── src/audio/render_playback.rs
├── src/lib.rs                  # narrower exports
└── tests/integration_stack_boundary.rs
```

## Dependencies between phases

```text
A ──► B ──► C ──► D
         ╲     ╱
          ╲   ╱
           ▼ ▼
            E ──► F

G (parallel, anytime after B)
```

## Rollout strategy

1. Land Phase A on `main` quickly (test may fail—use `#[ignore]` only if strictly necessary; prefer failing until B merges in same PR series).
2. Phases B + C in one PR or two back-to-back PRs to minimize red CI.
3. D–F as cleanup PR.
4. No user-facing release notes except “internal architecture” unless a regression is fixed.

## Validation checklist

- [ ] `cargo test -p win2ap-core`
- [ ] `cargo build --release -p win2ap`
- [ ] `cargo build -p ap2_spike`
- [ ] Boundary denylist test green
- [ ] Manual: pair + 60 s stream + stop
- [ ] Manual (if receive enabled): start receive, verify no regression in playout delay

## Completion Report

When all phases A–F are done:

- Spec SC-001–SC-007 satisfied
- Constitution check table in this plan re-validated
- [tasks.md](./tasks.md) items checked off