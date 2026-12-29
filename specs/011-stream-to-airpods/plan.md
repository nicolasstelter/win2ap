# Implementation Plan: Stream to AirPods (Personal Listening)

**Branch**: `011-stream-to-airpods` | **Date**: 2026-12-29 (rev. 2) | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/011-stream-to-airpods/spec.md`  
**Dependency question**: [cidermill-apple-ble](https://gitlab.com/timrs2998/cidermill-apple-ble)? **No** — [research.md](./research.md).

## Summary

Ship “stream to my AirPods” **on the existing AirPlay send path** (`cidermill-airplay` + `StreamSession` / `capture_hub`). When a personal target appears on the LAN as RAOP, win2ap classifies it, badges it in **Stream to…**, persists metadata on `speakers[]`, and applies a **personal listening default** (responsive **fidelity** when the speaker row has no per-target quality override). When AirPods are **Bluetooth-only** on the PC, show contract copy—no BLE crate, no second transport.

This is **mostly UX + settings + profile resolution**; sender pairing and RTP are unchanged.

## Current baseline (repo)

Already landed from **008** / multi-speaker refactor (011 builds on this):

| Area | Location | Relevance to 011 |
|------|----------|------------------|
| Per-target prefs | `SpeakerPrefs` in `crates/win2ap-core/src/speaker.rs` | Add `receiverClass` / `userReceiverClass` |
| Settings blob | `AppSettings.speakers` (`alias = "rooms"` for old JSON) | Guidance flags on `AppSettings` |
| Per-target profile | `AppSettings::profile_for_speaker` | Inject personal → fidelity default |
| Discovery merge | `merge_discovered_receivers` | Run classifier on new/updated names |
| Multi-target stream | `capture_hub`, `session.rs`, tray **Play selected speakers** | FR-008 confirm before multi-target start |
| Tray menu | `build_menu` in `tray.rs` | Badges, help entry, empty-state guidance |
| CLI | `stream` resolves profile via `speakers[]` or global | Same confirm skip flag for automation |

**Not present yet**: `classify_receiver`, `ReceiverClass`, guidance UI, personal+room confirm gate, `profile_for_speaker` personal bias.

## Technical Context

**Language/Version**: Rust (edition 2021), Windows x64  

**Primary Dependencies**: `cidermill-airplay`, `mdns-sd`, WASAPI capture (`win2ap-core`), tray/CLI (`win2ap`)  

**Explicitly excluded**: `cidermill-apple-ble` (no Windows L2CAP, no audio path — see research)

**Storage**: `%LOCALAPPDATA%\win2ap\settings.json`

- `speakers[]`: `receiverClass`, optional `userReceiverClass` (camelCase; legacy `rooms[]` still deserializes)
- `listeningGuidanceDismissed`, optional `listeningGuidanceShownAt`

**Testing**: `cargo test -p win2ap-core` (classifier, `profile_for_speaker` matrix, merge + class freeze); tray/CLI manual [quickstart.md](./quickstart.md)

**Target Platform**: Windows 10 1809+ x64

**Performance / reliability**: Same bar as 006 on personal targets; no extra capture or sessions

**Constraints**: Receive mode remains mutually exclusive with outbound stream; calibration stays **per PC**; max concurrent speakers unchanged

## Constitution Check

| Gate | Status |
|------|--------|
| Single AirPlay stack | Pass |
| No new GPL dep without streaming value | Pass |
| `speakers[]` / single-target regression | Pass |
| FR-009 honest BT vs AirPlay | Pass |
| Automated tests | Classifier + profile unit tests; manual quickstart |

## Implementation phases

Ordered work packages for `/speckit-tasks` (not exhaustive line items).

### Phase A — Core types & classifier (`win2ap-core`)

1. Add `ReceiverClass` enum (`personal` | `room` | `unknown`) + `classify_receiver(display_name, txt: &[String])` in `discovery.rs` (or `speaker.rs` if preferred to keep discovery pure).
2. Document name patterns in code and [contracts/personal-listening-limits.md](./contracts/personal-listening-limits.md) appendix (AirPods, Beats*, Powerbeats*, etc.).
3. Extend `SpeakerPrefs` with `receiver_class` + `user_receiver_class: Option<ReceiverClass>`; serde camelCase; defaults `unknown` / `None`.
4. Unit tests: known names → class; user override blocks reclassification.

### Phase B — Settings merge & profile (`win2ap-core`)

1. In `merge_discovered_receivers`: after name update, set `receiver_class` from classifier **unless** `user_receiver_class` is `Some`.
2. On `SpeakerPrefs::new` from discovery, set initial class from classifier.
3. Extend `profile_for_speaker`:
   - If `quality_preset` / `playback_delay_ms` set on speaker → **unchanged** (user wins).
   - Else if effective class is `personal` → resolve with quality preset **fidelity** (temporary settings view, same pattern as existing per-speaker override).
   - Else → current global resolver behavior.
4. Add helper `effective_receiver_class(speaker) -> ReceiverClass` (user override > stored class > unknown).
5. Unit tests: personal + no override → fidelity; personal + stable override → stable; room → global balanced.

### Phase C — Multi-speaker safety gate (`win2ap` + `win2ap-core`)

1. `selected_stream_targets` or caller computes set of classes among **selected** speakers.
2. If both `personal` and `room` present and `personalMixedSpeakerWarningAcknowledged` not set for this start:
   - Tray: modal per [personal-listening-limits.md](./contracts/personal-listening-limits.md).
   - CLI: require `--accept-personal-room-desync` (name TBD in tasks) for scripted runs; else exit with message pointing at contract.
3. Do **not** show dialog when only personal or only room/unknown selected.
4. Reuse existing log line spirit from `session.rs` multi-speaker start; optionally tag when personal included.

### Phase D — Tray & settings UI (`win2ap`)

1. **Stream to…**: prefix/badge `[Personal]` / `[Room]` when class ≠ `unknown`; sort personal entries earlier optional P3.
2. Empty receiver list or first-run: show [listening-guidance.md](./contracts/listening-guidance.md) unless `listeningGuidanceDismissed`; link **Why don’t I see my AirPods?** always in Settings.
3. Settings → Multi-speaker list: optional class override dropdown; short personal listening blurb.
4. FR-010: map common sender errors to strings in [personal-listening-limits.md](./contracts/personal-listening-limits.md) (tray balloon / status).
5. `win2ap discover`: optional `--verbose` or always print inferred class for QA (implementation choice in tasks).

### Phase E — Docs & schema

1. Keep [contracts/settings-schema-extension.json](./contracts/settings-schema-extension.json) in sync with `SpeakerPrefs` fields.
2. Update [data-model.md](./data-model.md) if field names drift.
3. [quickstart.md](./quickstart.md) paths use `speakers` in settings file examples.

**Out of scope for 011**: Bluetooth render routing, BLE scan, changes to `cidermill-airplay`, receive mode behavior.

## Project Structure

### Documentation

```text
specs/011-stream-to-airpods/
├── plan.md                 # this file
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
└── tasks.md                # /speckit-tasks
```

### Source touch map

```text
crates/win2ap-core/src/
├── discovery.rs            # classify_receiver (new)
├── speaker.rs                # ReceiverClass, SpeakerPrefs fields
├── settings.rs               # merge_discovered_receivers, profile_for_speaker, guidance fields
├── session.rs                # optional log copy when personal in multi-target
└── sender.rs                 # no protocol changes expected

crates/win2ap/src/
├── tray.rs                   # badges, guidance, confirm dialog, merge on refresh
├── cli.rs                    # accept flag for mixed personal+room
└── ui/settings.rs            # class override, help panel
```

**Structure decision**: No new crates; no `cidermill-apple-ble` in `Cargo.toml`.

## Complexity Tracking

None — metadata and UX on existing multi-speaker engine.

## Phase 0 / Phase 1 artifacts

| Artifact | Path |
|----------|------|
| Research (incl. apple-ble) | [research.md](./research.md) |
| Data model | [data-model.md](./data-model.md) |
| Settings extension | [contracts/settings-schema-extension.json](./contracts/settings-schema-extension.json) |
| Copy | [contracts/listening-guidance.md](./contracts/listening-guidance.md), [contracts/personal-listening-limits.md](./contracts/personal-listening-limits.md) |
| QA | [quickstart.md](./quickstart.md) |

## Phase 2

Run `/speckit-tasks` to generate [tasks.md](./tasks.md).