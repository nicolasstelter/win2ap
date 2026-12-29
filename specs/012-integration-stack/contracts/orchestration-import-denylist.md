# Contract: orchestration wire-import denylist

**Feature**: 012-integration-stack  
**Enforces**: Constitution v1.0.2 principles I–II, SC-001

## Rule

Sources under **orchestration paths** MUST NOT contain a `use` statement (or `extern crate`)
referencing the wire-stack crate identifier.

The wire-stack crate is the GPL AirPlay protocol implementation linked in adapters today.
CI and the boundary test refer to it by the exact Rust crate name configured in the workspace
manifest (single string; not repeated here to keep this contract stable across doc edits).

## Orchestration paths (relative to `crates/win2ap-core/src/`)

| Path | Role |
|------|------|
| `session.rs` | Session lifecycle |
| `sender.rs` | Send orchestration facade |
| `receive/service.rs` | Receive orchestration |
| `receive/mod.rs` | Receive module surface |
| `discovery.rs` | mDNS discovery orchestration |
| `profile.rs` | Stream profiles |
| `calibration.rs` | Persisted calibration |
| `stability.rs` | Adaptive buffering policy |
| `health.rs` | Health episode vocabulary |
| `health_supervisor.rs` | Tray filter supervisor |
| `network_stats.rs` | Product network snapshot |
| `stream_metrics.rs` | Session metrics |
| `speaker.rs` | Speaker identity |
| `settings.rs` | Settings I/O |
| `capture_hub.rs` | Fan-out |
| `firewall.rs` | Windows firewall helpers |
| `updater.rs` | Update checks |
| `paths.rs` | Data dir paths |
| `audio/**/*.rs` | Audio orchestration (capture, devices, render playout) |

## Allowlist (MAY import wire stack)

| Path | Reason |
|------|--------|
| `adapters/**/*.rs` | Adapter role |
| `../examples/ap2_spike/**` | Maintainer spike (separate crate) |

## Allowed in orchestration without violation

- Contract integration package imports
- `crate::adapters::…` facades documented in [plan.md](../plan.md)
- `anyhow`, `serde`, `std`, workspace platform crates used for product I/O (not wire protocol)

## Test implementation

The boundary test MUST:

1. Read this file’s orchestration path table (or a generated copy embedded at build time).
2. For each `.rs` file under those paths, fail if the denylisted crate identifier appears after `use ` or as `extern crate`.

Updates to this contract require the same PR as changes to the path table or denylist logic.