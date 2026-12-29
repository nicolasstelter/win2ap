# Implementation Plan: AirPlay Receive on Windows

**Branch**: `010-airplay-receive` | **Date**: 2025-12-29 | **Spec**: [spec.md](./spec.md)

## Summary

Add **receive mode** to win2ap: while enabled, the PC advertises `_airplay._tcp` / `_raop._tcp`, accepts AirPlay 2 audio from iPhone/iPad (PIN pairing, persisted senders), and plays PCM through a **WASAPI render** device. Reuse **`cidermill-airplay` receiver** (already shipped for outbound GPL stack). **Mutually exclusive** with outbound `StreamSession`; tray + settings + `win2ap receive` CLI.

## Technical Context

**Language/Version**: Rust 2021, Windows x64, Rust 1.89+

**Primary Dependencies**: `cidermill-airplay` (`receiver::*`), `mdns-sd` (register), `wasapi` (render), existing `AppSettings` / `log_to_file`

**Storage**: `settings.json` → `receive` block; `%LOCALAPPDATA%\win2ap\receive_identity.json` (stable Ed25519 identity); `receive_controllers.json` (paired senders)

**Testing**: `cargo test -p win2ap-core`; manual iPhone smoke per [quickstart.md](./quickstart.md)

**Constraints**: Audio-only v1; one active receive stream; no concurrent send+receive; honest Apple-sender QA disclaimer in UI

## Constitution Check

| Gate | Status |
|------|--------|
| Extend Rust / single tray process | Pass |
| Outbound regression when receive off | Pass |
| GPL cidermill unchanged | Pass |

## Project Structure

```text
crates/win2ap-core/src/receive/     # ReceiveService, mDNS, host loop
crates/win2ap-core/src/audio/render_playback.rs
crates/win2ap/src/tray.rs             # toggle + mutex
crates/win2ap/src/ui/settings.rs    # receive section
crates/win2ap/src/cli.rs              # receive subcommand
specs/010-airplay-receive/contracts/
```