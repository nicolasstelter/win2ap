# Implementation Plan: Stream to AirPods (Personal Listening)

**Branch**: `011-stream-to-airpods` | **Date**: 2026-12-29 (rev. 3 — IOPP-aligned) | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/011-stream-to-airpods/spec.md`  
**Boundaries**: [boundaries.md](./boundaries.md)  
**BLE dependency**: [cidermill-apple-ble](https://gitlab.com/timrs2998/cidermill-apple-ble)? **No** — [research.md](./research.md).

## Summary

Ship “stream to my AirPods” **without touching the wire stack**: personal targets that already appear as RAOP peers use the same **outbound path** (capture → `CaptureFanout` → per-speaker worker → `adapters::cidermill_outbound` → LAN). **IOPP** supplies contracts (`iopp_ap::mdns` browse, `wasapi` frame sizing, `hap` credential shapes, `ErrorKind` classification); **011 only adds product orchestration and shell UX**—receiver class heuristics, `speakers[]` metadata, fidelity-biased `profile_for_speaker`, guidance copy, and multi-speaker confirm when mixing personal + room classes.

No new adapter modules, no new vendor crates, no protocol changes.

## IOPP / architecture alignment

```text
Presentation (win2ap tray/cli/settings)
    → orchestration (settings, speaker, profile, discovery classify, session logs)
        → iopp_ap contracts (existing: mDNS PeerRecord, profile math inputs, error kinds)
            → adapters/* (unchanged for 011)
                → cidermill-airplay (unchanged)
```

| Layer | 011 role |
|-------|----------|
| **`iopp_ap`** (path: `../../coding/iopp/packages/iopp_ap`) | Discovery already browses via kit `Browse` + `adapters::mdns`; tests may use `PeerRecord`. Profile/stash still keyed to kit frame constants (via `audio::PCM_FRAME_SAMPLES`). |
| **Orchestration** | **All new logic** lives here: `ReceiverClass`, `classify_receiver`, `profile_for_speaker` personal default, `merge_discovered_receivers` class refresh, mixed-class gate inputs. |
| **Adapters / cidermill** | **Out of scope** — personal vs room does not change HAP, RTSP, or RTP. |
| **Shell** | Badges, modals, settings help; calls core APIs only ([boundaries.md](./boundaries.md)). |

Build prerequisite: iopp checkout beside `win2airplay` per [README.md](../../README.md) and CI (`coding/iopp`).

## Current baseline (repo)

| Area | Location | Relevance to 011 |
|------|----------|------------------|
| mDNS discover | `discovery.rs` + `adapters::mdns` + `iopp_ap::mdns` | Classifier reads `RaopReceiver` / `PeerRecord` name + txt |
| Per-target prefs | `speaker::SpeakerPrefs` | Add `receiverClass` / `userReceiverClass` |
| Settings | `AppSettings.speakers` (`alias = "rooms"`) | Guidance flags on `AppSettings` |
| Profile | `profile.rs` + `settings::profile_for_speaker` | Personal → fidelity when no per-speaker override |
| Send path | `session` → `sender` → `adapters::cidermill_outbound` | Unchanged; credentials via `iopp_ap::hap::HapCredential` |
| Multi-speaker | `capture_hub`, tray **Play selected speakers** | FR-008 confirm before mixed-class start |
| Errors | `session` / adapters map to `iopp_ap::ErrorKind` | FR-010 user strings in shell from classified kinds + product copy |

**Not present yet**: `classify_receiver`, guidance UI, mixed-class confirm gate, personal bias in `profile_for_speaker`.

## Technical Context

**Language/Version**: Rust (edition 2021), Windows x64  

**Integration stack**: **`iopp_ap`** (path workspace dep) + **win2ap-core `adapters/`** + **cidermill-airplay** 0.11 (GPL, adapter-only import from orchestration)

**Explicitly excluded**: `cidermill-apple-ble`; new direct `cidermill_airplay` / `mdns_sd` imports in orchestration or shell

**Storage**: `%LOCALAPPDATA%\win2ap\settings.json` — `speakers[]` class fields; `listeningGuidanceDismissed` (+ optional `listeningGuidanceShownAt`)

**Testing**: `cargo test -p win2ap-core` (classifier, profile matrix, merge); no live LAN in default CI ([constitution](../../.specify/memory/constitution.md) **V**); manual [quickstart.md](./quickstart.md)

**Constraints**: Receive mutex unchanged; calibration per PC; max concurrent speakers unchanged

## Constitution Check

| Gate | Status |
|------|--------|
| **I. Separation** — orchestration free of wire/vendor details | Pass (011 is settings/profile/discovery + shell) |
| **II. Dependency direction** — no new vendor imports in orchestration/shell | Pass ([boundaries.md](./boundaries.md)) |
| **III. Core-first** — logic in `win2ap-core` | Pass |
| **IV. GPL isolation** — no vendor source in MIT tree | Pass |
| **VI. Observability** — FR-010 via existing health/error classification, not new vendor logging | Pass |
| **VII. Feature boundaries** document | Pass (`boundaries.md`) |
| FR-009 honest BT vs AirPlay | Pass |

## Implementation phases

### Phase A — Orchestration types & classifier (`win2ap-core`)

1. Add `ReceiverClass` + `classify_receiver(name, txt)` in **`speaker.rs`** or **`discovery.rs`** (product heuristic; **not** upstream `iopp_mdns` unless later extracted).
2. Extend `SpeakerPrefs` (`receiver_class`, `user_receiver_class`); serde camelCase.
3. Tests: name patterns; `user_receiver_class` freezes auto-updates; optional fixture via `RaopReceiver::to_peer_record()`.

### Phase B — Settings merge & profile (`win2ap-core`)

1. `merge_discovered_receivers`: refresh class when `user_receiver_class` is null.
2. `effective_receiver_class` helper; `profile_for_speaker` applies **fidelity** for `personal` without per-speaker preset overrides.
3. Tests only — no adapter mocks required.

### Phase C — Mixed-class gate

1. Core: helper `selected_speaker_classes(settings) -> …` for tray/CLI.
2. Shell: confirm dialog + CLI `--accept-personal-room-desync` (final name in tasks).
3. `session` may log one line when personal included in multi-speaker start (product log, not vendor).

### Phase D — Shell UX (`win2ap` only)

1. Tray menu badges; guidance per [listening-guidance.md](./contracts/listening-guidance.md).
2. Settings class override + help.
3. FR-010: map `ErrorKind` / status strings already surfaced by session to [personal-listening-limits.md](./contracts/personal-listening-limits.md) copy in tray/settings.
4. `discover` output may print inferred class (core helper, CLI prints).

### Phase E — Artifacts

Sync contracts, [data-model.md](./data-model.md), [quickstart.md](./quickstart.md) (include iopp path prerequisite).

**Out of scope**: adapter changes, iopp kit API additions, cidermill-iopp compat proposals, BLE.

## Project Structure

### Documentation

```text
specs/011-stream-to-airpods/
├── plan.md
├── boundaries.md           # allowed imports (constitution VII)
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
└── tasks.md
```

### Source touch map

```text
crates/win2ap-core/src/
├── discovery.rs            # classify may live here or speaker.rs
├── speaker.rs
├── settings.rs
├── profile.rs              # if resolver tweak needed beyond profile_for_speaker
├── session.rs              # optional log line only
└── adapters/               # NO 011 edits

crates/win2ap/src/
├── tray.rs
├── cli.rs
└── ui/settings.rs
```

## Complexity Tracking

None.

## Phase 0 / Phase 1 artifacts

| Artifact | Path |
|----------|------|
| Boundaries | [boundaries.md](./boundaries.md) |
| Research | [research.md](./research.md) |
| Data model | [data-model.md](./data-model.md) |
| Contracts | `contracts/*` |
| QA | [quickstart.md](./quickstart.md) |

## Phase 2

`/speckit-tasks` → [tasks.md](./tasks.md).