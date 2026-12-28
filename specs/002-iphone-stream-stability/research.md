# Research: iPhone-Parity Streaming Stability

**Feature**: `002-iphone-stream-stability`  
**Date**: 2026-12-26

## R1 — Where win2ap loses to iPhone today

**Decision**: Treat gaps as **three coupled buffers**: (1) WASAPI→capture pace (already real-time), (2) C# PCM queue + TCP to Node, (3) Node stash + RTP `packets_in_buffer` in patched sender.

**Rationale**: iPhone integrates capture, encode, and AirPlay scheduling in one stack with generous jitter buffers. win2ap splits capture (.NET), IPC (TCP), and AirPlay (Node). The **balanced** preset still used `PrebufferFrames = 1` and modest RTP (`msPackets + 16`), while the audio queue held only **64 frames** (~0.5 s). Brief Wi‑Fi or scheduling stalls become audible gaps.

**Alternatives considered**:

| Alternative | Why rejected |
|-------------|--------------|
| Rewrite sender in C# | Huge scope; Node path is production-tested. |
| Mid-stream dynamic RTP reclock | Spec and `001` defer; high risk. |
| Only document “use Smooth preset” | Fails FR-006/FR-007 (defaults must suffice). |

## R2 — Default balanced tuning (iPhone-like)

**Decision**:

| Preset | `PrebufferFrames` | `RtpBufferPackets` (min) |
|--------|-------------------|--------------------------|
| `balanced` (default) | 4 | `max(48, msPackets + 24)` |
| `fidelity` | 1 | `msPackets` (unchanged) |
| `stable` | 6 | `max(64, msPackets × 4)` (prebuffer raised from 1→6) |

**Rationale**: Aligns balanced with the buffering intent in `001` research (moderate prebuffer + larger RTP ring) without forcing every user to pick Smooth. Fidelity remains expert/low-latency; stable adds more for weak Wi‑Fi.

## R3 — PCM IPC headroom

**Decision**: Increase bounded channel capacity from **64** to **256** frames (~2 s at 44.1 kHz / 352 samples). Batch up to **8 frames** per `NetworkStream.WriteAsync` in the pump loop.

**Rationale**: Decouples capture pacing from Node `write()` backpressure; reduces syscall overhead. Fair comparison to iPhone does not require identical latency if dropouts are eliminated.

## R4 — Stream health observability

**Decision**: Standardize log lines `[health] episode=<kind> detail=<text>` from Node; C# forwards to tray (subset) and always appends to `stream.log`. Kinds: `pcm_backpressure`, `rtp_backpressure`, `recovered`, `disconnect`.

**Rationale**: Meets FR-008 and SC-005 without exposing internal RTP counters in the UI.

## R5 — Session lifecycle / reconnect UX

**Decision**: On `StreamPhase.Error`, tray shows a balloon: stop and start again; try **Smooth** if Wi‑Fi is busy. Ensure `StopAsync` kills child processes and clears queue (existing behavior, verify no orphaned Node after 20 cycles).

**Rationale**: iPhone auto-recovers inside Apple stack; win2ap cannot fully auto-heal without scope creep—clear recovery path satisfies FR-002/FR-004 for user-facing parity.

## R6 — Acceptance measurement

**Decision**: Document [stability-benchmark.md](./contracts/stability-benchmark.md): same receiver, same LAN, 30 min A/B vs iPhone, optional mild congestion (parallel download), log `[health]` episode counts.

**Rationale**: Spec SC-001–SC-003 require repeatable comparative procedure without source access.

## R7 — Protocol baseline vs adaptive optimizer (not Apple’s stack)

**Decision**: Rust `win2ap-core` uses **cidermill-airplay** with sender RTP playout latency pinned to **0** (receiver applies user delay). **Stability baseline**: preset prebuffer + RTP ring from `StreamingProfileResolver` (balanced prebuffer 7, RTP ≥120). **Adaptive** (on except fidelity): classified stress in 60 s windows — playout-local (`capture_starvation`, `pcm_drop`), full `pcm_underrun`, network (`rtp_backpressure`, `disconnect`, `reconnecting`). Tier 1/2 raises PCM prebuffer (+2/+4) and stash margin from measured `capture_p95_ms`; tier down after 3 min calm metrics (no full underruns, stash at target). **Per-machine** `stabilityCalibration` in settings learns `recommendedExtraPrebufferFrames` across sessions. WASAPI format logged at `episode=calibration`. AirPlay reconnect flush + `resync()`.

**Rationale**: iPhone uses a closed integrated jitter buffer; we approximate with measured capture jitter + PCM depth tuning without cloning Apple protocol internals. Legacy Node env `WIN2AP_STABILITY_ADAPT` is superseded by preset `stability_adapt` in Rust settings.