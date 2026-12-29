# Implementation Plan: User-Visible Network Quality

**Branch**: `009-network-quality-surface` | **Date**: 2025-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

Sample **cidermill `RealtimeSender::stats()`** deltas every **60s** during RTP playout; log `[health] episode=network_stats` with per-minute rates; map to **stress** tiers for **tray hints** (5-minute cooldown). Reuse existing `stream_pulse` loop timing in `sender.rs`. Extend health contract and tray parser.

## Technical Context

**Language/Version**: Rust, Windows x64  
**Primary Dependencies**: `cidermill-airplay` `RealtimeStats` / `RealtimeSender::stats()`  
**Storage**: None (in-session cooldown state only)  
**Testing**: Unit tests for delta math and threshold classification  
**Interval**: 60s sample; tray cooldown 300s per stress class  

## Phase 1 Artifacts

| File | Purpose |
|------|---------|
| [research.md](./research.md) | Field mapping, thresholds |
| [data-model.md](./data-model.md) | Sample + stress tiers |
| [contracts/network-stats-log.md](./contracts/network-stats-log.md) | Log format |
| [tasks.md](./tasks.md) | Implementation checklist |

## Source touchpoints

- `crates/win2ap-core/src/network_stats.rs` (new)
- `crates/win2ap-core/src/sender.rs` — call tracker when `streaming` active
- `crates/win2ap-core/src/health.rs` — tray messages + optional counter
- `crates/win2ap-core/src/lib.rs` — mod export