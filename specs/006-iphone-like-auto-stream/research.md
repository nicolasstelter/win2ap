# Research: iPhone-Like Auto-Streaming

**Feature**: `006-iphone-like-auto-stream`  
**Date**: 2025-12-29

## R1 — Product reference model (iPhone)

**Decision**: Treat iPhone AirPlay audio as a **behavioral reference**—continuous playback, quick start after pairing, opaque internal buffering, per-device adaptation—not as a protocol clone.

**Rationale**: FR-001–FR-005 and SC-001–SC-005 are verified by comparative listening and timed procedures, matching spec assumptions.

**Alternatives considered**:

| Alternative | Why rejected |
|-------------|--------------|
| Fixed global buffer constants only | Fails FR-003 (per-PC calibration) and FR-004 (in-session stress). |
| Expose buffer sliders in UI | Violates spec (“invisible calibration”). |
| Require “stable” preset for parity | Violates FR-007 (defaults must suffice on reference LAN). |

## R2 — Unified Rust pipeline (post-rewrite)

**Decision**: All capture, encode, AirPlay, adaptation, and calibration run in **`win2ap-core`** inside one `win2ap.exe`. No Node/capture child processes.

**Rationale**: Eliminates IPC as a stability variable cited in legacy 002 research; simplifies session lifecycle (FR-010) and logging.

**Alternatives considered**: Maintain dual-stack acceptance — rejected; [specs/README.md](../README.md) directs validation at Rust artifacts.

## R3 — Two-layer buffering model

**Decision**:

| Layer | Mechanism | Lifetime |
|-------|-----------|----------|
| **Baseline** | `StreamingProfileResolver` — prebuffer, RTP ring, `playbackDelayMs`, `stability_adapt` per preset | Per session start |
| **Cross-session calibration** | `StabilityCalibration.recommendedExtraPrebufferFrames` + `captureIntervalP95Ms` | Persisted in `settings.json` |
| **In-session adaptation** | `StabilityController` tiers 0→1→2 (+2/+4 effective stash), tier down after calm window | Current stream only |

**Rationale**: Maps spec entities *Calibration profile*, *Session adaptation state*, and *Quality intent* to existing types. Fidelity sets `stability_adapt = false` (FR-004 exception).

**Current balanced defaults** (Rust): prebuffer **7**, RTP ≥ **120**, delay **80 ms**, adapt **on**.

## R4 — Learning rules (calibration)

**Decision**: On session stop, `apply_session_result`:

- If session **healthy** (low underruns, stash near effective target, tier 0): decay `recommendedExtraPrebufferFrames` by 1 (min 0).
- If **stressed** (tier ≥ 1, full underruns, chronic low stash, capture idle): increment by 1, clamped by preset max (balanced 4, fidelity 2, stable 6).

**Rationale**: Satisfies FR-003 and SC-004 without user input; jitter margin from measured `capture_p95_ms` feeds effective target at session end.

**Alternatives considered**: Persist tier across sessions — rejected; tier is volatile network state; extra prebuffer is the stable machine hint.

## R5 — Observability and user-visible status

**Decision**: Continue `[health] episode=…` contract ([stream-health-log.md](./contracts/stream-health-log.md)); tray shows reconnect, disconnect, tier changes, TV pause/resume—not raw buffer counts.

**Rationale**: FR-009 and FR-008 (benchmark scoring) without exposing expert metrics in normal UI.

## R6 — Optional user controls

**Decision**: Reuse `streamingQualityPreset` + `playbackDelayMs` with CLI `--quality` / `--delay-ms`. Precedence: **CLI override > saved settings > defaults**. Invalid values normalized on load (`settings.normalize()`).

**Rationale**: Consolidates spec 001 into 006; auto-calibration clamps and learns within preset caps.

**Gap**: Tray help text should state fidelity trades adaptation for responsiveness (FR-004 documentation).

## R7 — Acceptance measurement

**Decision**: Extend legacy benchmark with **Procedure E (calibration learning)** for SC-004; Procedures A–D unchanged for SC-001–SC-003 and FR-010.

**Rationale**: Single contract under `006` supersedes split 002 benchmark for new QA runs.

## R8 — Known risks / open validation

**Decision**: Validate on **direct loopback** and **VB-Cable** paths; log `episode=calibration` for device rate and `capture_p95_ms`.

| Risk | Mitigation |
|------|------------|
| Virtual cable adds capture jitter | WARNING in log; benchmark both paths |
| Congested Wi‑Fi | Tier up + persist extra; Procedure C |
| Receiver sleep | Reconnect episodes + tray messaging (FR-005/009) |

**Alternatives considered**: Auto-switch capture device — out of scope; user routing remains manual.