# Quickstart: 012 Integration stack work

For maintainers implementing constitution v1.0.2 in code.

## Read first

1. [`.specify/memory/constitution.md`](../../.specify/memory/constitution.md) — Integration stack table
2. [research.md](./research.md) — Current gaps
3. [plan.md](./plan.md) — Phases A–F

## Branch

```powershell
git checkout -b 012-integration-stack
```

## Verify baseline

```powershell
cargo test -p win2ap-core
rg "cidermill_airplay" crates/win2ap-core/src --glob "!adapters/**"
```

Second command should only hit orchestration violators (`session.rs`, `render_playback.rs`) until fixed.

## Implement order

1. Phase A — add failing boundary test
2. Phase B — send path (`classify_send_error`, sender credentials, `lib.rs`)
3. Phase C — receive facade + playout delay
4. Phases D–F — audit, tests, docs

## Validate

```powershell
cargo test -p win2ap-core
cargo build --release -p win2ap
cargo build -p ap2_spike
.\scripts\hw-smoke.ps1   # after Phase B
```

## Done when

All tasks in [tasks.md](./tasks.md) checked and SC-001–SC-007 in [spec.md](./spec.md) verified.