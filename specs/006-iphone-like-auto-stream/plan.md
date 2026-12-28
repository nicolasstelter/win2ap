# Implementation Plan: iPhone-Like Auto-Streaming

**Branch**: `006-iphone-like-auto-stream` | **Date**: 2025-12-29 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/006-iphone-like-auto-stream/spec.md`

## Summary

Deliver an **iPhone-like default experience**: continuous AirPlay audio, fast starts, self-recovery, and **invisible per-PC calibration**—without asking typical users to tune delay or buffers. Technical approach: single-process **Rust** stack (`win2ap-core` + `win2ap` tray/CLI) with **preset-based baselines** (`StreamingProfileResolver`), **in-session tier adaptation** (`StabilityController`), **cross-session learning** (`StabilityCalibration` in `%LOCALAPPDATA%\win2ap\settings.json`), structured **`[health]`** logging, and a **comparative benchmark** contract for QA. Optional **playback delay** and **quality intent** (balanced / fidelity / stable) remain the user-facing layer from specs 001–002.

Most pipeline behavior already exists; this feature’s plan **consolidates acceptance** and closes remaining gaps (settings contract, benchmark procedure for learning, tray copy, validation docs).

## Technical Context

**Language/Version**: Rust (edition 2021), Windows x64

**Primary Dependencies**: `cidermill-airplay` (AirPlay sender), WASAPI loopback capture (`cpal` / Windows audio), tray via `tray-icon` + Win32

**Storage**: JSON `settings.json` under `%LOCALAPPDATA%\win2ap\` — includes `streamingQualityPreset`, `playbackDelayMs`, and `stabilityCalibration` (per-machine learning); session log `stream.log`

**Testing**: `cargo test` in `win2ap-core` (calibration, profile, stability unit tests); manual acceptance via [quickstart.md](./quickstart.md) and [contracts/stability-benchmark.md](./contracts/stability-benchmark.md)

**Target Platform**: Windows 10 1809+ x64

**Project Type**: Desktop tray + CLI binary (`win2ap.exe`)

**Performance Goals**: Time-to-audible ≤ 10 s on reference LAN (≥ 95% cold starts); balanced default adds ~100–250 ms headroom vs minimal buffering while meeting dropout parity vs iPhone; capture path real-time on reference PC class

**Constraints**: No mid-stream RTP reclock; fidelity preset disables `stability_adapt` (less in-session tier movement per FR-004); parity defined by **user-observable** comparative tests, not Apple protocol cloning; receiver-side delay from `playbackDelayMs`

**Scale/Scope**: Tune defaults/learning bounds if benchmark fails; document contracts; minor tray/settings copy—no new services or child processes

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution is still a template — interim gates:

| Gate | Status |
|------|--------|
| Extend existing Rust streaming stack (no parallel sender) | Pass |
| Tray + CLI share `AppSettings` and profile resolution | Pass |
| User-facing presets + delay preserved (FR-007) | Pass |
| Calibration invisible in normal UI (FR-003/004) | Pass |
| Test-first constitution | **Waived** — benchmark + unit tests on calibration |

**Post-design re-check**: Pass; no [Complexity Tracking](#complexity-tracking) entries.

## Project Structure

### Documentation (this feature)

```text
specs/006-iphone-like-auto-stream/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── settings-schema.json
│   ├── stream-health-log.md
│   └── stability-benchmark.md
└── tasks.md                    # Phase 2 — /speckit-tasks
```

### Source Code (repository root)

```text
crates/win2ap-core/src/
├── settings.rs           # AppSettings + stabilityCalibration persistence
├── profile.rs            # Presets, delay, stability_adapt flag
├── calibration.rs        # Per-machine recommendedExtraPrebufferFrames
├── stability.rs          # In-session tier 0/1/2 adaptation
├── stream_metrics.rs     # Capture jitter, stash min, underrun counters
├── session.rs            # Stream lifecycle; apply_session_result on stop
├── sender.rs             # AirPlay + playout; health episodes
├── health.rs             # Tray-visible subset of episodes
└── capture/              # WASAPI loopback

crates/win2ap/src/
├── cli.rs                # --delay-ms, --quality overrides
├── tray.rs               # Stream start, settings UI
└── ...

target/release/win2ap.exe   # Ship artifact
```

**Structure Decision**: Rust workspace only (legacy C#/Node paths in specs 001–002 are historical). Contracts and quickstart target `win2ap-core` / `win2ap`.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Settings schema | [contracts/settings-schema.json](./contracts/settings-schema.json) |
| Health log contract | [contracts/stream-health-log.md](./contracts/stream-health-log.md) |
| Benchmark contract | [contracts/stability-benchmark.md](./contracts/stability-benchmark.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **Baseline audit** — Confirm balanced prebuffer/RTP and `stability_adapt=1` on defaults; fidelity/stable caps on `recommendedExtraPrebufferFrames`.
2. **Calibration loop** — Verify session end writes `stabilityCalibration`; next session logs `Stability calibration: extra_prebuffer_frames=N (persisted)`.
3. **Acceptance** — Run benchmark Procedures A–E; file gaps if SC-001–SC-004 fail.
4. **Optional controls** — Tray/settings labels match quality intents; restart-needed messaging on live settings change.
5. **Docs** — README pointer to `006` quickstart + benchmark; deprecate split 001/002 acceptance for new work.

**Next command**: `/speckit-tasks`