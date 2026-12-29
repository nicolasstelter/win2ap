# Research: Stream to AirPods

## Decision: Do not use `cidermill-apple-ble` for this feature

**Rationale**:

1. **Spec scope** ([spec.md](./spec.md)) is **AirPlay send on the LAN** via the existing stack: discover RAOP targets, pair, stream captured PCM. Bluetooth-only AirPods on Windows are handled with **in-product guidance** (FR-009), not a second transport.
2. **[cidermill-apple-ble](https://gitlab.com/timrs2998/cidermill-apple-ble)** is a **codec/parser library**, not a streaming stack. It decodes BLE manufacturer advertisements (battery, in-ear, lid) and implements **AAP** messages on a classic-Bluetooth L2CAP channel (head tracking, fine battery, listening mode). It explicitly ships **no Bluetooth stack**.
3. **Windows blocker**: the upstream README states that opening the AAP L2CAP channel on Windows requires a **kernel driver**; there is no supported user-mode API. win2ap is a user-mode tray app. Even “nice to have” features like live battery in the tray cannot rely on AAP on Windows today.
4. **No audio path**: nothing in `cidermill-apple-ble` encodes or delivers PCM to AirPods. PC audio to Bluetooth-paired AirPods is already the job of **Windows WASAPI → Bluetooth render**; win2ap’s VB-Cable / loopback capture model does not need Apple BLE parsing for that path.
5. **Dependency cost**: another **GPL-3.0-or-later** crate would expand installer source-offer and NOTICE surface for capabilities that do not satisfy FR-001–FR-002.
6. **Correlation problem**: BLE addresses rotate; advertisements do not uniquely identify “your” buds. Using BLE scan only to improve empty-state copy would be fragile and is not required for SC-003 (static guidance suffices).

**Alternatives considered**:

| Alternative | Outcome |
|-------------|---------|
| **Keep `cidermill-airplay` only** (current) | **Chosen.** Any AirPods (or relay) that advertises `_raop._tcp` on the LAN uses the same sender/session path as HomePod/TV; this feature adds **classification, defaults, UX, and guidance**. |
| Add `cidermill-apple-ble` for tray battery / “AirPods nearby” hints | **Rejected for v1.** Does not enable streaming; Windows AAP blocked; scope creep vs FR-009. Revisit only if product adds a dedicated “BLE status” feature with WinRT scan + accepted GPL coupling. |
| Native Windows Bluetooth streaming in win2ap | **Rejected.** Out of spec assumption (“native Bluetooth … out of scope”). Would duplicate OS routing and break single-capture AirPlay model. |
| Stream via iPhone/Mac relay only | **Documented, not coded.** Spec already assumes AirPods may appear only when Apple relays advertise on LAN; no new protocol. |

## Decision: Personal listening uses existing outbound stack (IOPP + adapters)

**Rationale**: FR-001/FR-002 require the same RAOP send path as HomePod/TV. win2ap already routes outbound audio through **orchestration** → **`iopp_ap` contracts** → **`adapters::cidermill_outbound`** → cidermill ([architecture.md](../../docs/architecture.md)). 011 must not add vendor imports or adapter branches; only **profile resolution** and **discovery metadata** change.

**Rationale (timing)**: FR-003 needs headphone-friendly timing without a second protocol. `StreamingProfileResolver` maps **fidelity** → responsive. Personal-class speakers default to **fidelity** when the speaker row has no per-target override (see [glossary](../../docs/glossary.md)).

**Alternatives considered**:

- New fourth global preset **“personal”**: rejected; duplicates fidelity and splits calibration buckets.
- Fixed lower `playbackDelayMs` for all personal devices: rejected as default; user/room override and calibration from 006 must still apply.

## Decision: Classify receivers heuristically from discovery metadata

**Rationale**: FR-007 needs badges in Stream to… Discovery already materializes **`RaopReceiver`** from **`iopp_ap::mdns`** browse via `adapters::mdns` (`discovery.rs`). Classifier is **product orchestration** (not a new kit type in iopp v1). v1 heuristic:

- **Personal** if display name matches case-insensitive patterns: `AirPods`, `Beats`, `Powerbeats`, `Beats Fit`, `Beats Studio` (extend list in code + contract).
- **Room** if name matches `Apple TV`, `HomePod`, or common TV vendor tokens (optional, for sorting only).
- **Unknown** otherwise; user can set `userReceiverClass` on the `speakers[]` entry in settings.

No new network traffic; no BLE.

**Alternatives considered**:

- Parse proprietary `txt` feature flags only: insufficient documentation for all firmware; name heuristic is good enough for UX with manual override.
- Require user to tag every device: fails SC-001 time-to-first-audio.

## Decision: Listening guidance persisted in `settings.json`

**Rationale**: FR-009 and User Story 3 need dismissible help without nagging. Fields: `listeningGuidanceDismissed`, optional `listeningGuidanceShownAt`. Copy lives in contracts, not localized strings in this phase.

## Decision: Multi-speaker + personal warning hooks `StreamSession` start

**Rationale**: FR-008 matches [008-multi-room-airplay](../008-multi-room-airplay/spec.md) honesty pattern (implemented as `speakers[]` / multi-speaker in code). When starting playback to **multiple selected speakers** that mix `personal` and `room` class, confirm before `StreamSession` starts (tray modal; CLI non-interactive flag for automation).