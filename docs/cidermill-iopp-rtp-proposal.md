# Proposal: optional `iopp_rtp` compatibility in cidermill-airplay

**Full MR checklist, `Cargo.toml`, and module sketch:** [cidermill-mr-iopp-compat.md](./cidermill-mr-iopp-compat.md) (section **MR A**).

**Short GitLab issue body** for [cidermill-airplay](https://gitlab.com/timrs2998/cidermill-airplay):

## Summary

cidermill exposes rich `RealtimeStats` on **send** and **receive** paths (same name, different shapes). Integrators still duplicate thresholds, per-minute rates, and log field names.

[**`iopp_rtp`**](https://github.com/iopp-kit/project/tree/main/packages/iopp_rtp) defines an **Apache-2.0** RTP carriage kit covering the cidermill packet, control, buffered, seal-port, policy, and full send/receive/playout/stream stats surface, plus stress tiers and optional source traits.

We propose an **optional** `iopp-compat` Cargo feature with trait/`From` mappings—no change to default APIs.

## Full mapping & sample `impl` blocks

See the canonical doc in the iopp repo:

**`coding/iopp/packages/iopp_rtp/docs/cidermill-integration.md`** (in your iopp checkout)

## Why adopt

1. **Two `RealtimeStats` types** → one portable push shape + one inbound shape for products and tools, with every cidermill field retained.
2. **Replay UX** (Wi‑Fi busy / lossy hints) can share tier constants across Rust AirPlay clients.
3. **win2ap** implements `PushReplaySource` / `InboundCarriageSource` in `adapters/cidermill_rtp.rs` (newtype wrappers until cidermill ships native `impl`s); products consume carriage via **`iopp_ap::rtp`** only.

## CLA / license

`iopp_rtp` is Apache-2.0; optional linking does not change cidermill’s GPL license on the combined work.