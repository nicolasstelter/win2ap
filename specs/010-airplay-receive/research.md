# Research: AirPlay Receive

## Decision: cidermill-airplay receiver host loop

**Rationale**: Same crate as outbound sender (0.11); `examples/receiver.rs` is the reference for TCP + UDP + `RealtimeStream` + NTP follower.

**Alternatives**: Third-party commercial receiver DLL (rejected — license and duplication).

## Decision: Persist `ReceiverIdentity` + `ControllerStore` on disk

**Rationale**: FR-003 / FR-004; iPhones pair under stable `pi` / `pk`.

## Decision: mDNS via existing `mdns-sd`

**Rationale**: Already used for browse; `ReceiverConfig::advertisement()` supplies TXT.

## Decision: Mutual exclusion via `receive::is_active()` guard

**Rationale**: FR-005 v1; avoids capture/render feedback without new audio graph.

## Risk: Apple sender interoperability

**Mitigation**: QA quickstart; log `[receive]` lines; document in settings copy.