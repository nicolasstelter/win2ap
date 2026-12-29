<!--
Sync Impact Report
- Version: 1.0.0 → 1.0.1
- Modified: Principle I–II — generic separation of concerns and dependency direction (details in docs/architecture.md)
-->

# win2ap Constitution

Governance for **win2ap**: a Windows desktop app that streams system audio to AirPlay 2
receivers (and, when complete, receives AirPlay audio on the PC). The workspace ships a
**shell** binary and a **core** library. Normative layout and module map:
[docs/architecture.md](../../docs/architecture.md), [docs/glossary.md](../../docs/glossary.md),
[docs/taxonomy.md](../../docs/taxonomy.md).

Spec Kit layout: `.specify/` (this file, feature specs under `specs/`).

## Core Principles

### I. Separation of concerns

The codebase MUST split work by **kind of decision**, not by convenience of a single module.

- **Orchestration** decides *when*, *to whom*, and *with what policy* (sessions, settings,
  fan-out, health policy). It MUST NOT encode wire-protocol details.
- **Contracts** define *portable shapes and traits* products and tests depend on (integration kits).
- **Adapters** translate contracts to and from **vendor libraries** at the boundary.
- **Wire and host I/O** perform network protocol and OS/device access; they live at the edge,
  behind adapters or dedicated ingress/egress modules.
- **Presentation** (tray, CLI, windows) routes user intent to the core; it MUST NOT own streaming
  logic.

Each concern MUST expose a **narrow surface** (types, traits, facades, channels). Crossing a
boundary with “just one more import” from a vendor or protocol crate into orchestration is a
constitution violation unless justified in the feature plan.

**Rationale:** Vendor and protocol changes should be localized. Users and contributors should
reason about behavior without reading packet-level code.

### II. Dependency direction

Dependencies MUST flow **inward**: presentation → orchestration → contracts; **adapters** connect
contracts to vendors. Orchestration and presentation MUST NOT depend directly on wire-protocol or
other vendor crates.

- Integration **kits** are the inward-facing contract surface for cross-cutting protocol rules.
- **Vendor** code (protocol stacks, OS bindings) is imported only in adapters, receive/send edge
  modules, maintainer spikes, and tests scoped to compatibility.

Persisted and API-facing domain types SHOULD use contract-layer types; conversion to vendor
representations MUST stay in adapters.

**Rationale:** Same pattern as IOPP layer inversion; win2ap is the product that owns adapters.
Concrete import rules and crate list: [docs/architecture.md](../../docs/architecture.md).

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

### V. Test the product boundary

Automated tests MUST exercise orchestration, persistence, policy math, and adapter/contract
bridges **without** requiring live LAN hardware in default CI. End-to-end pairing or device tests
are maintainer spikes or manual QA unless explicitly added as opt-in CI.

**Rationale:** Fast, stable CI; contracts prove correctness before field tests.

### VI. Observability and operability

User-visible instability MUST surface through structured health episodes and log lines with
stable, documented kinds. Presentation copy MUST filter through documented rules. Metrics cross
from vendors into orchestration only through **product-owned snapshots**, not vendor structs in
core modules.

**Rationale:** Support and tuning depend on consistent signals, not ad hoc logging in protocol loops.

### VII. Spec artifacts and feature boundaries

Every Spec Kit feature MUST state which **concern** it touches. Feature **`boundaries.md`** (when
present) MUST list allowed imports. Plans MUST NOT widen orchestration’s dependency on vendor
crates for short-term convenience.

**Rationale:** Specs stay aligned with the integration stack as it evolves.

## Stack and dependencies

Current crate roles, path dependencies, and module map are maintained in
[docs/architecture.md](../../docs/architecture.md) and root `Cargo.toml`—not duplicated here.
When the stack changes, update those artifacts in the same change set as code.

## Development workflow

- **Build/test:** `cargo test -p win2ap-core`; release build when changing the tray binary.
  Dependency pins: `scripts/check-dependency-releases.sh` and CI workflows.
- **Docs:** Update architecture docs when moving concerns across layers; update this constitution
  when **governance rules** change (not every refactor).

## Governance

This constitution supersedes ad hoc coupling between orchestration and vendor libraries.
Amendments update this file, bump **CONSTITUTION_VERSION** (semver), and set **Last Amended**.
PRs SHOULD verify principles I–II for new modules; violations need explicit justification in the
feature plan.

**Version**: 1.0.1 | **Ratified**: 2026-12-29 | **Last Amended**: 2026-12-29