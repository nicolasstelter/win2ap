# Implementation Plan: iPhone-Parity Streaming Stability

**Branch**: `002-iphone-stream-stability` | **Date**: 2026-12-26 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-iphone-stream-stability/spec.md`

## Summary

Raise **default** streaming stability so win2ap matches iPhone AirPlay behavior on typical home Wi‑Fi: fewer dropouts, faster recovery from backpressure, and clear stream-health signals in the tray and `stream.log`. Technical approach: deepen **balanced** preset buffering (PCM prebuffer + RTP ring), enlarge the capture→sender PCM queue, batch PCM TCP writes, add **health episode** logging in Node and C#, and document a comparative **stability benchmark** for QA. Existing delay/quality UI from `001-stream-quality-settings` remains; fidelity stays low-latency, smooth stays maximum cushion.

## Technical Context

**Language/Version**: C# / .NET 8 (WinForms tray + CLI), Node.js (`scripts/airplay-send.js`), C# capture (`win2ap-capture.exe`)

**Primary Dependencies**: `NAudio`, `WasapiLoopbackSource` (TuneBladePi.Core), `@lox-audioserver/node-airplay-sender` (patched)

**Storage**: No new persistence; uses existing `settings.json` and `stream.log`

**Testing**: Manual [quickstart.md](./quickstart.md) + [contracts/stability-benchmark.md](./contracts/stability-benchmark.md); optional resolver unit tests (none required in repo today)

**Target Platform**: Windows 10 1809+ x64

**Project Type**: Desktop tray + CLI + child processes (Node sender, capture)

**Performance Goals**: Default balanced adds ~100–200 ms PCM/RTP headroom vs old balanced; time-to-audible still under 10 s on reference LAN; no capture CPU regression

**Constraints**: No mid-stream RTP reclock; ALAC 44.1k path unchanged; parity defined by comparative listening tests, not Apple protocol cloning

**Scale/Scope**: Tune defaults + observability + benchmark docs; no new user settings screens

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution is still a template — interim gates:

| Gate | Status |
|------|--------|
| Extend existing streaming stack (no new services) | Pass |
| Tray + CLI parity for logging | Pass |
| User-facing presets preserved | Pass |
| Test-first constitution | **Waived** — benchmark quickstart is acceptance |

**Post-design re-check**: Pass; no [Complexity Tracking](#complexity-tracking) entries.

## Project Structure

### Documentation (this feature)

```text
specs/002-iphone-stream-stability/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── stream-health-log.md
│   └── stability-benchmark.md
└── tasks.md
```

### Source Code (repository root)

```text
src/WinAirPlay/
├── StreamingProfileResolver.cs   # Balanced/stable prebuffer + RTP tables
├── AirPlayStreamSession.cs       # Deeper PCM queue, batched pump, health parsing
├── TrayApplicationContext.cs     # Error-phase user guidance
└── StreamingSettingsForm.cs      # Copy tweak for balanced preset

scripts/
└── airplay-send.js               # Health episodes, stash/RTP backpressure logs

README.md                         # Stability benchmark pointer
```

**Structure Decision**: Same WinAirPlay + scripts layout as `001-stream-quality-settings`; no new projects.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Health log contract | [contracts/stream-health-log.md](./contracts/stream-health-log.md) |
| Benchmark contract | [contracts/stability-benchmark.md](./contracts/stability-benchmark.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **Resolver** — iPhone-like balanced buffers; slightly deeper stable; keep fidelity tight.
2. **Session** — PCM channel depth ~256 frames; batched TCP writes; parse `[health]` lines; log session health summary on stop.
3. **Node** — Emit `[health]` on PCM/RTP backpressure and recovery; tighten drain loop.
4. **Tray** — Balloon on `StreamPhase.Error` with retry hint.
5. **Docs** — Benchmark + README link.

**Next command**: `/speckit-tasks`