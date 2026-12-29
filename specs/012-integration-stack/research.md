# Research: Integration stack gap analysis

**Date**: 2026-12-29  
**Constitution**: v1.0.2

## Method

Static review of `crates/win2ap-core` and `crates/win2ap` against constitution integration
stack table and placement rules. Wire-stack crate name omitted here; grep target is the GPL
protocol dependency used in adapters today.

## Current alignment (good)

| Area | Verdict |
|------|---------|
| Shell (`crates/win2ap`) | No wire or contract imports in streaming paths (constitution III). |
| `discovery` | Contract peer records + adapter browse; classifier is orchestration. |
| `profile`, `calibration`, `stability`, `health` | Product policy; uses contract backoff primitive only where appropriate. |
| `network_stats` | Product tray cooldown; rates/stress from contract formatters. |
| `session` + `RecoveryMachine` | Orchestration executes contract recovery actions with product policy. |
| Adapter modules | Primary home for wire types and trait impls. |

## Violations and blur (fix in 012)

| Location | Issue | Target role |
|----------|--------|-------------|
| `session.rs` | Downcasts wire `AirPlayError` in `classify_send_error` | Move to adapter facade `classify_any_send_error(&anyhow::Error) -> ClassifiedError` |
| `sender.rs` | Calls `to_cidermill_credentials` before outbound | Outbound adapter accepts `Option<HapCredential>` |
| `lib.rs` | Public re-export of `CidermillAlac`, `CidermillSession` | Remove from public API or `#[doc(hidden)]` + tests only |
| `audio/render_playback.rs` | Returns wire `SinkDelay` | Product `PlayoutQueueDelay` (or contract playout type); map in inbound host |
| `receive/service.rs` | Imports many inbound adapter symbols (`serve_forever`, `HostOptions`, stores) | Single `InboundReceiveFacade` (or similar) in adapter module |
| `sender.rs` | Re-exports credential I/O from `adapters::cidermill` | Re-export from thin `sender` or `session` via functions that hide adapter path |
| `cidermill_outbound.rs` | Large module mixing wire loop + health line strings | Acceptable at adapter edge; audit for **policy** (tier/preset) that should move up |

## Contract kit gaps (parallel track, external repo)

These are not blockers for SC-001–SC-006 but reduce adapter-only glue long term:

| Gap | Suggestion |
|-----|------------|
| Inbound playout delay | Contract enum/trait for “known queued duration” vs unknown; wire sink implements at boundary |
| Outbound send port | Optional trait `OutboundStream::run(...)` implemented only in product adapter (keeps orchestration on `AirPlaySender` facade) |
| Wire error always classified before `anyhow` crosses boundary | Outbound/inbound return `anyhow` wrapping **only** contract errors in orchestration-facing APIs |

Optional upstream wire-library compat features (HAP/RTP mapping) stay adapter-adjacent in vendor tree; win2ap plan does not require them for 012.

## Enforcement gap

No CI check today forbids wire imports in orchestration modules. A small test or script is required for SC-001/SC-006.

## Risk

| Risk | Mitigation |
|------|------------|
| Refactor breaks pairing/send | Run `hw-smoke.ps1` after Phase B; keep behavior tests on credential parse |
| Receive WIP churn | Facade first; minimal signature change to `ReceiveService` |
| Public API consumers of `CidermillSession` | Grep shows only `lib.rs` export—safe to narrow |

## Decision

Implement in **phases**: enforcement scaffold → orchestration purity → receive/render facades → docs/tests → optional contract upstream. Do not batch with feature 011.

## Phase D audit (closed 2026-12-29)

| Item | Result |
|------|--------|
| `cidermill_outbound` imports `stability`, `health`, `profile` | **Documented exception.** Realtime send loop still runs `StabilityController` in-process; tier policy reads `EffectiveStreamProfile` from orchestration but mutation lives in the adapter thread. Future split: orchestration owns stability ticks via channel/config atomics (see `live_machine_extra` partial pattern). |
| Inbound `[health] episode=network_stats` | Uses contract `format_inbound_carriage_detail`; aligns with product health taxonomy. |
| Hot-path `dbg!` in adapters | None found in outbound/inbound loops. |
| Orchestration wire imports | Removed from `session`, `render_playback`; boundary test guards regression. |