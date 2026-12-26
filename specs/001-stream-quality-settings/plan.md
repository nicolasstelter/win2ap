# Implementation Plan: Streaming Quality and Delay Settings

**Branch**: `001-stream-quality-settings` | **Date**: 2025-12-26 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-stream-quality-settings/spec.md`

## Summary

Users configure **playback delay (ms)** and a **quality preset** (balanced / responsive / smooth) from the tray app and CLI. Preferences persist in existing `%LOCALAPPDATA%\win2ap\settings.json`. On each stream start, win2ap resolves an effective profile (CLI → environment → saved settings → defaults) and passes the existing Node AirPlay pipeline environment variables (`WIN2AP_LATENCY_*`, `WIN2AP_PREBUFFER_FRAMES`) plus a new optional `WIN2AP_RTP_BUFFER_PACKETS`. Changes apply on the **next** stream session; the UI warns when a stream is already active.

## Technical Context

**Language/Version**: C# / .NET 8 (WinForms tray + CLI), Node.js (AirPlay 2 sender script)

**Primary Dependencies**: `NAudio`, `TuneBladePi.Core` (discovery/legacy path only), `@lox-audioserver/node-airplay-sender` (patched via `scripts/patch-airplay-lib.js`)

**Storage**: JSON file `AppPaths.SettingsFile` (`%LOCALAPPDATA%\win2ap\settings.json`)

**Testing**: Manual quickstart ([quickstart.md](./quickstart.md)); optional unit tests for profile resolver (no WinForms test harness in repo today)

**Target Platform**: Windows 10 1809+ x64

**Project Type**: Desktop app (system tray) + CLI entry (`CliHost`)

**Performance Goals**: No regression vs current ~80 ms default latency path; preset `stable` may add tens of ms buffering by design

**Constraints**: AirPlay 2 ALAC 44.1k/16/stereo path fixed; presets tune buffers only. No mid-stream RTP reclock in v1.

**Scale/Scope**: Single-user local settings; three presets; one settings dialog + two CLI flags

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Project constitution (`.specify/memory/constitution.md`) is still a template — **not ratified**. Interim gates for this feature:

| Gate | Status |
|------|--------|
| Extend existing `AppSettings` / JSON persistence | Pass |
| Tray + CLI parity | Pass |
| No new external services | Pass |
| Minimal scope (no codec/bitrate UI) | Pass |
| Test-first constitution | **Waived** — repo has no mandatory TDD gate today; quickstart covers acceptance |

**Post-design re-check**: Same; no violations requiring [Complexity Tracking](#complexity-tracking).

## Project Structure

### Documentation (this feature)

```text
specs/001-stream-quality-settings/
├── plan.md              # This file
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   ├── settings-schema.json
│   ├── cli-stream.md
│   └── node-stream-env.md
└── tasks.md             # /speckit-tasks (not created here)
```

### Source Code (repository root)

```text
src/WinAirPlay/
├── AirPlayStreamSession.cs    # Apply resolved env to Node process; log profile
├── TrayApplicationContext.cs  # Menu item → open settings form
├── CliHost.cs                 # --delay-ms, --quality; pass overrides to session
├── AppSettings (in AirPlayStreamSession.cs or extracted)  # New persisted fields
├── StreamingProfileResolver.cs  # NEW — precedence + preset table
└── StreamingSettingsForm.cs     # NEW — WinForms dialog

scripts/
├── airplay-send.js            # Read WIN2AP_RTP_BUFFER_PACKETS
└── patch-airplay-lib.js       # Unchanged unless buffer defaults need doc comments

README.md                      # Document tray settings; env precedence
```

**Structure Decision**: Single WinAirPlay project plus Node scripts; no new projects.

## Complexity Tracking

> No constitution violations requiring justification.

## Phase 0 Output

See [research.md](./research.md) — all technical unknowns resolved (delay mapping, preset semantics, precedence, UI pattern, validation bounds).

## Phase 1 Output

| Artifact | Path |
|----------|------|
| Data model | [data-model.md](./data-model.md) |
| Settings JSON contract | [contracts/settings-schema.json](./contracts/settings-schema.json) |
| CLI contract | [contracts/cli-stream.md](./contracts/cli-stream.md) |
| Node env contract | [contracts/node-stream-env.md](./contracts/node-stream-env.md) |
| Validation guide | [quickstart.md](./quickstart.md) |

## Implementation sketch (for `/speckit-tasks`)

1. **Model & resolver** — Add `StreamingQualityPreset` + `PlaybackDelayMs` to `AppSettings`; implement `StreamingProfileResolver.Resolve(AppSettings, StreamOptions?)`.
2. **Session wiring** — Replace hard-coded latency env in `AirPlayStreamSession.StartAsync` with resolver output; log profile to `stream.log`.
3. **Node** — Honor `WIN2AP_RTP_BUFFER_PACKETS` in `airplay-send.js`.
4. **Tray** — `StreamingSettingsForm`; menu item; restart-required message when `_session.IsActive`.
5. **CLI** — Parse `--delay-ms` / `--quality` in `StreamFromArgs`; load settings for tray-less stream; update `Usage()`.
6. **Docs** — README section replacing env-var-only latency docs with settings-first narrative and precedence footnote.

**Next command**: `/speckit-tasks`