<!--
Sync Impact Report
- Version: 1.0.1 → 1.0.2
- Added: Integration stack — layer ownership, placement rules, correctness-first goal
- Modified: Principles I, II, V, VI — align with stack split; II rationale de-specificed
- Unchanged: III–IV, VII; stack pointer still defers crate list to docs/architecture.md
-->

# win2ap Constitution

Governance for **win2ap**: a Windows desktop app that streams system audio to AirPlay 2
receivers (and, when complete, receives AirPlay audio on the PC). The workspace ships a
**shell** binary and a **core** library. Normative layout and module map:
[docs/architecture.md](../../docs/architecture.md), [docs/glossary.md](../../docs/glossary.md),
[docs/taxonomy.md](../../docs/taxonomy.md).

Spec Kit layout: `.specify/` (this file, feature specs under `specs/`).

## Product goal

The product MUST be **correct by layer**: normal streaming should succeed without developer
attach or ad hoc printf in protocol hot paths. Logs and health episodes exist for **users and
support**, not as a substitute for typed errors, testable contracts, and deterministic recovery
policy in orchestration.

## Integration stack (layer ownership)

Work is owned by **role**, not by whichever module is convenient. Dependency names and crate
lists live only in [docs/architecture.md](../../docs/architecture.md); this section defines
**what each role may decide**.

```text
Presentation (shell)
        │ user intent only
Orchestration (core: session, quality policy, health/tray policy, platform prefs)
        │ contract types and facades only — no wire or OS binding types
Contracts (integration kits: portable traits, invariants, error vocabulary, recovery semantics)
        │ implemented by adapters; tested without live hardware in default CI
Adapters (core edge: faithful map + threading/timeouts at the boundary)
        │ no product presets, tray copy, or adaptive quality policy
Wire stack (protocol implementation) and host I/O
        │ behind adapters; not imported from orchestration or presentation
```

| Role | Owns | MUST NOT own |
|------|------|----------------|
| **Contracts** | Protocol layer identity; frame and timing constants shared across integrators; typed errors and finite failure kinds; recovery **hints** and sans-I/O recovery **sequencing** (budgets, caps, next action); traits for encode, trust, discovery browse/advertise, session control, carriage, clock observation; portable credential encoding (not paths); carriage rate/stress math and shared detail formatting; contract-level tests | Session lifecycle; user presets; calibration persistence; tray rules; file layout; when to stop one output but keep another |
| **Adapters** | Implement contract traits on wire and host libraries; map foreign errors to classified contract errors; I/O loops and deadlines using contract budgets; write trust material using contract encodings | Quality presets; stability tiers; health episode names; balloon timing; business policy on reconnect |
| **Orchestration** | When and to whom to stream; single capture and fan-out gating; per-target workers and isolation; profiles, delay, calibration, adaptive buffering policy; executing recovery actions from contract machines with **product** policy bounds; health episode vocabulary; tray filter rules; product-owned metric snapshots; settings and paths | Packet formats; pairing cryptography; RTSP dialog; direct imports of wire or OS protocol crates |
| **Presentation** | Tray, CLI, windows; routing intent to core APIs; copy and filtering per documented rules | Streaming logic; contract or wire imports |
| **Wire stack** | On-LAN protocol state machines and media carriage as implemented by the linked vendor library | Windows capture routing; multi-speaker policy; user-visible strings |

### Placement rules

When adding or moving code, apply these tests:

1. **Second integrator test:** Would another AirPlay-shaped client need the same rule without
   copying win2ap? → **Contracts** (or wire if purely on-network).
2. **Product policy test:** Is it how long, how hard, for which target, or what we tell the
   user? → **Orchestration** or **presentation**.
3. **Translation test:** Is it only calling an edge API with contract types? → **Adapters**.
4. **Orchestration purity test:** Does orchestration need a vendor or wire type? → Stop; expose
   a snapshot or facade at the adapter boundary instead.

Common blur lines (keep the split):

- Carriage stress **thresholds** and counter definitions → contracts; **when** to surface a
  user hint → orchestration.
- Backoff **primitives** → contracts; speaker reconnect **budgets** and give-up → orchestration.
- Credential **encoding** → contracts; **where** files live and when to clear → orchestration
  and adapters at write time only.
- Receiver **classification** for UI → orchestration until a second product shares the rule.

## Core Principles

### I. Separation of concerns

The codebase MUST split work by **kind of decision**, as in the integration stack table above.

Each concern MUST expose a **narrow surface** (types, traits, facades, channels). Crossing a
boundary with “just one more import” from wire or host bindings into orchestration or
presentation is a constitution violation unless justified in the feature plan.

**Rationale:** Vendor and protocol changes stay localized; contributors reason about product
behavior without reading packet-level code.

### II. Dependency direction

Dependencies MUST flow **inward**: presentation → orchestration → contracts; **adapters**
connect contracts to wire and host vendors. Orchestration and presentation MUST NOT depend
directly on wire-protocol or other vendor crates.

- Integration **kits** are the inward-facing contract surface for cross-cutting protocol rules.
- **Vendor** code is imported only in adapters, dedicated send/receive edge modules, maintainer
  spikes, and tests scoped to compatibility.

Persisted and API-facing domain types SHOULD use contract-layer types; conversion to vendor
representations MUST stay in adapters.

**Rationale:** The product owns adapters; contracts stay stable when wire or OS bindings change.
Concrete import rules: [docs/architecture.md](../../docs/architecture.md).

### III. Core-first, thin shell

Streaming behavior, discovery helpers, firewall paths, pairing files, and updater logic belong in
the **core** library. The shell wires user actions to session/receive APIs and settings I/O. New
streaming features MUST land in core unless they are purely presentational.

**Rationale:** One testable engine; one binary UX surface.

### IV. GPL wire stack isolation

The release binary incorporates **GPL** protocol code (see [NOTICE](../../NOTICE)). MIT application
sources MUST NOT embed or copy vendor protocol sources; linking through the adapter boundary is
the supported model. Installer license staging and source-offer text MUST stay accurate.

**Rationale:** License compliance and a clear line between application and protocol code.

### V. Correctness at the boundary

Automated tests MUST prove behavior **before** field hardware:

- Contract and adapter-bridge tests (error mapping, trait fakes) without live LAN in default CI.
- Orchestration tests for persistence, policy math, recovery execution, and health rules.
- End-to-end pairing or device tests are maintainer spikes or manual QA unless explicitly
  opt-in CI.

Fixes for user-visible instability SHOULD land in the owning layer (wrong mapping → adapter;
wrong policy → orchestration; wrong on-wire behavior → wire stack), not as additional logging in
hot paths.

**Rationale:** Reliable product; fast CI; failures have a single accountable layer.

### VI. Observability and operability

User-visible instability MUST surface through structured health episodes and log lines with
stable, documented kinds. Presentation copy MUST filter through documented rules. Metrics cross
from vendors into orchestration only through **product-owned snapshots**, not vendor structs in
core modules.

Protocol loops MUST NOT rely on verbose debug output for normal correctness. Health output
**confirms** state users already get from stable behavior; it does not replace typed errors and
recovery policy.

**Rationale:** Support and reassurance without turning the engine into a trace buffer.

### VII. Spec artifacts and feature boundaries

Every Spec Kit feature MUST state which **stack role** it touches. Feature **`boundaries.md`**
(when present) MUST list allowed imports by concern. Plans MUST NOT widen orchestration’s
dependency on vendor crates for short-term convenience.

**Rationale:** Specs stay aligned with the integration stack as it evolves.

## Stack and dependencies

Crate roles and module map are maintained in
[docs/architecture.md](../../docs/architecture.md) and the workspace manifest—not duplicated
here. When the stack changes, update those artifacts in the same change set as code.

## Development workflow

- **Build/test:** `cargo test -p win2ap-core`; release build when changing the tray binary.
  Release checks and CI workflows per repository scripts.
- **Docs:** Update architecture docs when moving concerns across layers; update this constitution
  when **governance rules** change (not every refactor).

## Governance

This constitution supersedes ad hoc coupling between orchestration and vendor libraries.
Amendments update this file, bump **CONSTITUTION_VERSION** (semver), and set **Last Amended**.
PRs SHOULD verify principles I–II and the integration stack table for new modules; violations
need explicit justification in the feature plan.

**Version**: 1.0.2 | **Ratified**: 2026-12-29 | **Last Amended**: 2026-12-29