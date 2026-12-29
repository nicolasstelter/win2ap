# Research: Multi-Room AirPlay Streaming

**Feature**: `008-multi-room-airplay`  
**Date**: 2025-12-29

## Decision 1: Shared capture with per-room queues

**Decision**: One `LoopbackCapture` producer feeds a hub that copies frames into **bounded per-room channels**; a room’s sender consumes only after that room’s AirPlay session is in the streaming state.

**Rationale**: Matches Zephon/Nyx pattern—slow RTSP/SETUP on one receiver must not overflow a shared queue and poison drift estimation for all rooms. Satisfies FR-002 and SC-003.

**Alternatives considered**:

- **One capture per room**: Rejected — VB-Cable default-device switching, 2×+ CPU, desynced source material.
- **Unbounded broadcast channel**: Rejected — memory growth and stale audio if one room stalls.

## Decision 2: Independent `AirPlaySender` / pairing per room

**Decision**: Each active room owns its own sender worker, credentials from existing `pairings/<host>.json`, and health episode stream tagged with **room id**.

**Rationale**: cidermill-airplay sessions are per-receiver; isolation is natural. FR-003/FR-008.

**Alternatives considered**:

- **Multiplex one RTP session**: Not supported by receivers; rejected.

## Decision 3: No cross-room clock sync in v1

**Decision**: Document and UI-disclose audible offset between rooms; do not implement multi-room PTP group.

**Rationale**: FR-007; Apple whole-home sync is proprietary and high cost; Zephon explicitly defers sync.

**Alternatives considered**:

- **Shared master clock**: Deferred — requires protocol research and QA Apple does not document for third-party senders.

## Decision 4: Per-room reconnect budget

**Decision**: After a room has played ≥ 60 s, allow up to **3** reconnects with **2 / 4 / 8 s** backoff; failed **first start** does not auto-retry; other rooms unaffected.

**Rationale**: Aligns with Zephon controller policy and FR-008; avoids infinite reconnect loops seen in early single-session designs.

**Alternatives considered**:

- **Global session restart on any disconnect**: Rejected — violates FR-003.

## Decision 5: Receiver identity

**Decision**: Primary key = **host:port** (or stable service instance from mDNS); display name is cosmetic; warn on duplicate names.

**Rationale**: FR-010; Home app allows duplicate labels.

## Decision 6: Stability calibration scope

**Decision**: Keep **global** `stabilityCalibration` for capture-path learning; add optional **per-room** `lastTier` / reconnect stats for diagnostics; per-room **playbackDelayMs override** only when user sets room-level latency intent.

**Rationale**: Capture is shared—machine-level jitter is one signal; receiver-side delay can differ per room (FR-005/006 spec per-room latency intent).

**Alternatives considered**:

- **Fully separate calibration per room**: Overfits shared capture; defer unless benchmark shows need.

## Decision 7: Firewall

**Decision**: Research during implement: prefer **single inbound allow rule for `win2ap.exe`** (all protocols) when multi-room timing ports vary; retain per-host rules as fallback for existing installs.

**Rationale**: Zephon documents random inbound ports from receivers; per-host UDP rules may be insufficient for multi-room; installer/troubleshooting should converge.

## Decision 8: UI surface

**Decision**: Tray submenu **Stream to…** becomes multi-select room toggles + **Play**; single-room left-click unchanged when one room marked primary/default.

**Rationale**: FR-006 regression; minimal new concepts.

## References

- Zephon [ARCHITECTURE.md](https://github.com/Martyrer/zephon/blob/main/docs/ARCHITECTURE.md) — CaptureHub, reconnect, loss stats, firewall.
- win2ap `006` — stability tiers, health log, calibration persistence.