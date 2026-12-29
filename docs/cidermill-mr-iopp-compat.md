# cidermill-airplay: GitLab MR kit (optional IOPP compat)

Prepare merge requests against [cidermill-airplay](https://gitlab.com/timrs2998/cidermill-airplay).

**Suggested order:** MR **A** (RTP stats only) → MR **B** (HAP credentials + errors). Each is optional-feature, default-off, API-neutral.

---

## MR A — RTP carriage (`iopp_rtp`)

### Title

`feat: optional iopp-compat-rtp mappings (PushReplaySource / inbound counters)`

### Branch

`feat/iopp-compat-rtp`

### Summary (paste into GitLab description)

Integrators (including [win2ap](https://github.com/nicolasstelter/win2ap)) duplicate the same mapping from cidermill `RealtimeStats` / stream stats into portable carriage counters for health logs and Wi‑Fi stress UX.

This MR adds an **optional** feature that implements [`iopp_rtp`](https://github.com/iopp-kit/project/tree/main/packages/iopp_rtp) traits and `From` helpers. **Default builds unchanged.** No crypto, socket, or RTP wire logic moves out of cidermill.

**Contract doc (field-by-field):**  
https://github.com/iopp-kit/project/blob/main/packages/iopp_rtp/docs/cidermill-integration.md

**Reference mapping today (product-side, to delete after this lands):**  
https://github.com/nicolasstelter/win2ap/blob/main/crates/win2ap-core/src/adapters/cidermill_rtp.rs

### Licensing note (for maintainers)

`iopp_rtp` and `iopp_core` are **Apache-2.0**. cidermill remains **GPL-3.0-or-later**. Optional linking behind a feature does not relicence the library.

### `Cargo.toml` changes

`iopp_rtp` is not on crates.io yet; pin the monorepo git revision (bump `rev` when IOPP cuts a release).

```toml
[features]
default = []
iopp-compat-rtp = ["dep:iopp_rtp"]

[dependencies]
iopp_rtp = { git = "https://github.com/iopp-kit/project.git", rev = "2fccb198ddcf7390ec18a871ef99d1c7ccb43426", optional = true }
```

When `iopp_rtp` is published to crates.io, switch to `version = "0.1", optional = true` and keep the same feature name.

Optional meta-feature for consumers who want both RTP and HAP later:

```toml
iopp-compat = ["iopp-compat-rtp", "iopp-compat-hap"]
```

### New module (suggested path: `src/compat/iopp_rtp.rs`)

Wire in `lib.rs`:

```rust
#[cfg(feature = "iopp-compat-rtp")]
mod compat_iopp_rtp;
```

Implementation sketch (native `impl` — no orphan rules inside cidermill):

```rust
//! Optional mappings to iopp_rtp carriage contracts (feature `iopp-compat-rtp`).

use crate::audio::{RealtimeSender, RealtimeStats};
use crate::receiver::{
    BufferedStats, BufferedStreamStats, PlayoutStats, RealtimeStats as InboundRealtimeStats,
    RealtimeStream, RealtimeStreamStats,
};

pub fn push_replay_counters_from_stats(s: RealtimeStats) -> iopp_rtp::ReplayCounters {
    iopp_rtp::ReplayCounters {
        packets_built: s.packets_built,
        sync_packets: s.sync_packets,
        retransmit_requests: s.retransmit_requests,
        packets_requested: s.packets_requested,
        packets_retransmitted: s.packets_retransmitted,
        replies_displaced: s.replies_displaced,
        replies_over_budget: s.replies_over_budget,
        replies_unavailable: s.replies_unavailable,
        replies_queued: s.replies_queued,
        control_other: s.control_other,
        control_foreign: s.control_foreign,
        skipped: s.skipped,
    }
}

impl iopp_rtp::PushReplaySource for RealtimeSender {
    fn push_replay_counters(&self) -> iopp_rtp::ReplayCounters {
        push_replay_counters_from_stats(self.stats())
    }
}

pub fn inbound_carriage_counters_from_stats(s: InboundRealtimeStats) -> iopp_rtp::InboundCarriageCounters {
    iopp_rtp::InboundCarriageCounters {
        packets_opened: s.packets_opened,
        packets_rejected: s.packets_rejected,
        packets_late: s.packets_late,
        gaps_detected: s.gaps_detected,
        retransmit_requests: s.retransmit_requests,
        packets_retransmitted: s.packets_retransmitted,
        packets_concealed: s.packets_concealed,
        packets_played: s.packets_played,
        sync_packets: s.sync_packets,
        resyncs: s.resyncs,
        packets_unplaced: s.packets_unplaced,
    }
}

impl iopp_rtp::InboundCarriageSource for RealtimeStream {
    fn inbound_carriage_counters(&self) -> iopp_rtp::InboundCarriageCounters {
        inbound_carriage_counters_from_stats(self.stats().receive)
    }
}

// Optional: inherent From impls for logging tools
impl From<RealtimeStats> for iopp_rtp::ReplayCounters {
    fn from(s: RealtimeStats) -> Self {
        push_replay_counters_from_stats(s)
    }
}

impl From<InboundRealtimeStats> for iopp_rtp::InboundCarriageCounters {
    fn from(s: InboundRealtimeStats) -> Self {
        inbound_carriage_counters_from_stats(s)
    }
}

// Buffered / stream bags — same field-for-field mapping as win2ap cidermill_rtp.rs
```

Add `From` for `BufferedStats`, `BufferedStreamStats`, `PlayoutStats`, and `RealtimeStreamStats` if you want parity with the integration doc (copy remaining fields from win2ap reference file).

### Tests

```bash
cargo test --features iopp-compat-rtp
```

- Default stats → zero counters (push + inbound).
- One push stats sample → `ReplayCounters` field equality on non-zero fields.

CI: add one matrix job `cargo test --all-features` or a dedicated `iopp-compat-rtp` job.

### Integrator usage after merge

```toml
cidermill-airplay = { version = "0.11", features = ["iopp-compat-rtp"] }
```

```rust
use cidermill_airplay::audio::RealtimeSender;
use iopp_rtp::{PushCarriageSampler, PushReplaySource};

let counters = sender.push_replay_counters();
```

Products keep **sampling interval**, tray UX, and log prefixes; they call `PushCarriageSampler::maybe_sample` with wall-clock instants (see integration doc).

### win2ap follow-up (separate repo, not this MR)

Drop `PushSender` newtype when cidermill ships native `PushReplaySource`; keep `iopp_ap::rtp` in orchestration.

---

## MR B — HAP trust (`iopp_hap`)

### Title

`feat: optional iopp-compat-hap mappings (HapCredential From, errors)`

### Branch

`feat/iopp-compat-hap`

### Summary (paste into GitLab description)

Optional feature implementing credential and error mappings to [`iopp_hap`](https://github.com/iopp-kit/project/tree/main/packages/iopp_hap). **SRP, ChaCha, pairing state machines stay in cidermill.**

**Contract doc:**  
https://github.com/iopp-kit/project/blob/main/packages/iopp_hap/docs/cidermill-integration.md

### `Cargo.toml`

```toml
[features]
iopp-compat-hap = ["dep:iopp_hap"]

[dependencies]
iopp_hap = { git = "https://github.com/iopp-kit/project.git", rev = "2fccb198ddcf7390ec18a871ef99d1c7ccb43426", optional = true }
```

### Minimal surface for MR B (phase 1)

Phase 1 keeps scope small; port traits (`Pair`, `Verify`, store ports) can follow in a later MR.

```rust
#[cfg(feature = "iopp-compat-hap")]
impl From<&crate::pairing::HapCredentials> for iopp_hap::HapCredential {
    fn from(c: &crate::pairing::HapCredentials) -> Self {
        iopp_hap::HapCredential::parse(&c.to_storage_string())
            .expect("cidermill HAP storage is four colon-separated hex fields")
    }
}
```

Map `PairingError` / pairing step errors onto `iopp_hap::HapError` + `iopp_core::ErrorKind` where codes already align (see integration doc). **Follow-up:** surface TLV `retryDelay` on pairing errors so integrators do not re-wrap `PairSetup` loops.

### Tests

Round-trip: `HapCredentials` → `HapCredential` → parse storage string; malformed storage returns `HapError::malformed`.

---

## Alternative if upstream declines in-tree deps

Publish **`cidermill-iopp-rtp`** / **`cidermill-iopp-hap`** crates with the same `impl`s; IOPP docs remain the contract. win2ap would depend on the bridge crate instead of duplicating mappings.

---

## Spike results (fork `nicolasstelter/cidermill-airplay`, branch local)

Implemented **MR A** in `cidermill-airplay-upstream`: feature `iopp-compat-rtp`, `src/compat/iopp_rtp.rs`, git-pinned `iopp_rtp`. `cargo test --features iopp-compat-rtp` passes (full crate suite + 4 compat unit tests).

**No field mismatches** between cidermill stats bags and `iopp_rtp` counter structs for push, inbound, playout, buffered, and stream aggregates.

**Findings to fix outside cidermill:**

| Issue | Where | Fix |
| --- | --- | --- |
| `PushCarriageSampler` ignored `replies_queued` on counter reset | `iopp_rtp` `ReplayCounters::any_decreased` | Include `replies_queued` (fixed in iopp monorepo) |
| Product orphan rules | win2ap only | Upstream native `impl PushReplaySource for RealtimeSender` removes `PushSender` newtype |
| `#[non_exhaustive]` stats | cidermill tests | Assign fields on `default()`; do not use struct literals with `..` in integrator tests |

**Dependency note:** `path = "../../coding/iopp/packages/iopp_rtp"` from cidermill **does not work** (`iopp_core = { workspace = true }`); use **git** `rev` on `iopp-kit/project` until crates.io publish.

---

## Checklist before opening GitLab MR A

- [ ] Fork / branch `feat/iopp-compat-rtp` from cidermill default branch
- [ ] Add `src/compat/iopp_rtp.rs` + `lib.rs` module gate
- [ ] `Cargo.toml` feature + git `iopp_rtp` dep (rev matches IOPP release you test against)
- [ ] Unit tests behind `cfg(feature = "iopp-compat-rtp")`
- [ ] `cargo test` default + `cargo test --features iopp-compat-rtp`
- [ ] MR description: link integration doc + win2ap reference adapter
- [ ] Note in MR: win2ap maintainer will remove product-side duplicate after release

## Issue-only option

If maintainers prefer discussion first, open a GitLab **issue** with the **Summary** and **Licensing note** sections from MR A and link the integration doc. Title: `Proposal: optional iopp_rtp carriage mappings (feature flag)`.

---

## Related files in this repo

| File | Use |
| --- | --- |
| [cidermill-iopp-rtp-proposal.md](./cidermill-iopp-rtp-proposal.md) | Short issue blurb (RTP) |
| [cidermill-iopp-hap-proposal.md](./cidermill-iopp-hap-proposal.md) | Short issue blurb (HAP) |
| `crates/win2ap-core/src/adapters/cidermill_rtp.rs` | Field-accurate reference impl |