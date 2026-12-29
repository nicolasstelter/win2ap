# Proposal: optional `iopp_hap` compatibility in cidermill-airplay

**Full MR checklist and scope:** [cidermill-mr-iopp-compat.md](./cidermill-mr-iopp-compat.md) (section **MR B**).

**Short GitLab issue body** for [cidermill-airplay](https://gitlab.com/timrs2998/cidermill-airplay):

## Summary

cidermill already exposes a full HAP trust surface: TLV8, pairing constants, credentials, session keys, pair-setup/verify/resume, encrypted control framing, receiver PIN/controller/resume stores, and legacy PIN pairing. Integrators that want a vendor-neutral contract currently re-declare those shapes.

[**`iopp_hap`**](https://github.com/iopp-kit/project/tree/main/packages/iopp_hap) defines an **Apache-2.0** HAP trust kit covering that surface as contracts and wire helpers. SRP, HKDF, signatures, ChaCha, and pairing state machines stay in cidermill.

We propose an **optional** `iopp-compat` Cargo feature with trait/`From` mappings—no change to default APIs.

## Full mapping & sample `impl` blocks

See the canonical doc in the iopp repo:

**`coding/iopp/packages/iopp_hap/docs/cidermill-integration.md`** (in your iopp checkout)

## Why adopt

A product can pair, verify, resume, and host a receiver against one HAP contract. cidermill remains the wire implementation.

## Licensing

`iopp_hap` is Apache-2.0. cidermill is GPL-3.0-or-later. An optional dependency is compatible.
