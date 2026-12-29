# Tasks: 012 Integration stack alignment

Dependency order: complete phases in sequence unless noted.

## Phase A — Enforcement

- [x] **T-A1** Add orchestration path denylist contract: [contracts/orchestration-import-denylist.md](./contracts/orchestration-import-denylist.md)
- [x] **T-A2** Implement boundary test reading denylist + scanning sources
- [x] **T-A3** Optional: `scripts/check-integration-boundaries.sh` for local/CI
- [x] **T-A4** Update [boundaries.md](./boundaries.md) with canonical orchestration module list

## Phase B — Send path purity

- [x] **T-B1** Add `adapters::cidermill::classify_send_error(&anyhow::Error) -> ClassifiedError`
- [x] **T-B2** Switch `session::classify_send_error` to facade (delete wire downcast in session)
- [x] **T-B3** Outbound `run` takes `Option<HapCredential>`; convert inside outbound adapter
- [x] **T-B4** Remove `to_cidermill_credentials` from `sender.rs`
- [x] **T-B5** Narrow `lib.rs` exports (drop public wire adapter types from crate root)
- [x] **T-B6** Unit tests for error facade (HAP, RTSP, RTP, WASAPI, wire-wrapped)
- [ ] **T-B7** Manual smoke: pair + stream

## Phase C — Receive + playout

- [x] **T-C1** Introduce product `QueueDelay` / playout delay type in `audio` or `receive`
- [x] **T-C2** `WasapiPcmSink::delay` returns product type; remove wire sink delay from orchestration file
- [x] **T-C3** Map product delay → wire sink in inbound host only
- [x] **T-C4** Define `InboundReceiveRuntime` (or equivalent) facade in inbound adapter root
- [x] **T-C5** Refactor `receive/service.rs` to use facade only
- [x] **T-C6** Boundary test green for receive + render_playback

## Phase D — Adapter audit

- [x] **T-D1** Review outbound loop for tier/preset policy leaks; move any stragglers to orchestration
- [x] **T-D2** Align adapter health episode strings with `health::HealthEpisode` where duplicated
- [x] **T-D3** Record audit exceptions in [research.md](./research.md)

## Phase E — Tests

- [x] **T-E1** Verify `ap2_spike` builds against narrowed public API
- [x] **T-E2** Credential persistence tests still pass (`parse_stored_credentials`, legacy label strip)
- [x] **T-E3** Full `cargo test -p win2ap-core` in CI

## Phase F — Docs

- [x] **T-F1** Update [docs/architecture.md](../../docs/architecture.md) stack + facade list
- [x] **T-F2** Link 012 from [specs/README.md](../README.md)
- [x] **T-F3** Mark spec SC-001–SC-007 in [spec.md](./spec.md) when verified

## Phase G — Kit follow-ups (parallel, optional)

- [ ] **T-G1** Open kit issue: playout delay contract type
- [ ] **T-G2** Open kit/vendor issue: optional compat mappings (existing proposals in `docs/`)
- [ ] **T-G3** Adopt kit releases in adapters when available