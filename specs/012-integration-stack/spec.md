# Feature specification: Integration stack alignment

**Status**: Active governance implementation  
**Constitution**: [`.specify/memory/constitution.md`](../../.specify/memory/constitution.md) v1.0.2  
**Architecture**: [docs/architecture.md](../../docs/architecture.md)

## Problem

The constitution defines a five-role integration stack (contracts, adapters, orchestration,
presentation, wire) and a **correctness-first** product goal: streaming should not depend on
developer attach or ad hoc debug in protocol loops. The Rust workspace largely follows this
model, but several modules still leak wire types, adapter conversion, or vendor error downcasts
into orchestration and public API surfaces.

## Goals

1. **Orchestration purity**: Session, sender, receive orchestration, audio playout, and
   discovery depend only on contract types and narrow adapter **facades**—never on wire-stack
   crates or vendor error types.
2. **Adapter discipline**: All wire/host translation and error mapping live in `adapters/*`;
   outbound/inbound loops do not embed product presets, tray copy, or stability tier policy.
3. **Public API**: `win2ap-core` exports product and contract surfaces; wire-specific adapter
   types are not part of the stable crate API unless explicitly scoped to maintainer tests.
4. **Enforcement**: Automated checks in default CI catch new violations; feature `boundaries.md`
   files reference stack roles.
5. **Proof**: Tests at contract bridges and orchestration policy without LAN hardware (constitution V).

## Non-goals

- Replacing the wire-stack vendor library or reimplementing protocols in contract kits.
- Large observability projects (full distributed tracing); only remove reliance on debug prints
  for correctness.
- Rewriting stable behavior for unrelated features (011 AirPods UX, etc.)—those consume this stack,
  not vice versa.

## Success criteria

| ID | Criterion |
|----|-----------|
| SC-001 | Zero `use` of wire-stack crates under `win2ap-core/src` outside `adapters/`, `examples/`, and explicitly allowlisted test modules. |
| SC-002 | `session` error classification calls a single adapter facade; no wire error `downcast_ref` in orchestration. |
| SC-003 | `sender::AirPlaySender::run` accepts only contract credentials; wire credential conversion occurs inside outbound adapter. |
| SC-004 | Receive orchestration depends on one inbound **facade** type, not a bundle of inbound submodule symbols. |
| SC-005 | `audio::render_playback` exposes a product playout delay type; wire sink delay types appear only in inbound adapter. |
| SC-006 | `cargo test -p win2ap-core` passes; new boundary test fails if a wire import is added to `session.rs`. |
| SC-007 | [docs/architecture.md](../../docs/architecture.md) integration section matches constitution stack table (roles, not crate shopping list). |

## User-visible outcome

No intentional UX change. Fewer pairing/stream failures caused by mis-layered fixes; support
reads the same `[health]` episodes; engineers know which layer owns a bug.

## Implementation status (2026-12-29)

Phases **A–F** implemented in tree. **SC-001–SC-007** verified via `cargo test -p win2ap-core`
(including `integration_stack_boundary`) and release builds of `win2ap` / `ap2_spike`.
**T-B7** manual LAN smoke remains operator-owned. Phase **G** kit follow-ups not started.