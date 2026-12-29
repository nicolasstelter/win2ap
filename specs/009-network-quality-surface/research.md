# Research: Network Quality Surface

**Feature**: `009-network-quality-surface`  
**Date**: 2025-12-29

## Decision: Use cidermill `RealtimeStats`

**Source**: `RealtimeSender::stats()` → `RealtimeStats` (v0.11).

| Field | Log / UX use |
|-------|----------------|
| `retransmit_requests` | Delta → `rt_req_per_min` |
| `packets_retransmitted` | Delta → `retransmitted_per_min` |
| `replies_unavailable` | Delta → `unavailable_per_min` (audible-risk proxy) |
| `replies_over_budget` | Include in log as `over_budget_per_min`; optional bump to stress |

**Not for v1 tray**: `packets_built`, `sync_packets`, `control_foreign` (diagnostics only if logged).

## Thresholds (home LAN tuning)

| Stress | Rule |
|--------|------|
| `normal` | `unavailable_per_min == 0` and `rt_req_per_min < 8` |
| `busy` | `rt_req_per_min >= 8` and `unavailable_per_min == 0` |
| `lossy` | `unavailable_per_min > 0` OR `rt_req_per_min >= 20` |

Tray: notify on transition into `busy` or `lossy` with **300s** cooldown per tier (lossy can notify again after cooldown even if busy already shown).

## Sampling

- Interval **60s** wall clock from first RTP packet sent.
- On reconnect, **reset** baseline snapshot (delta window restarts).

## Honest copy

Tray `busy`: “Wi‑Fi looks busy — if audio glitches, try Settings → Stable or a wired connection.”  
Tray `lossy`: “Your speaker asked for audio the stream couldn’t recover — you may have heard a glitch.”