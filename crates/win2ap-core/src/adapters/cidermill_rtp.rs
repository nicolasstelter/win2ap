//! Map cidermill RTP carriage stats onto `iopp_ap::rtp` contracts.

use cidermill_airplay::audio::{RealtimeSender, RealtimeStats};
use cidermill_airplay::receiver::{
    BufferedStats, BufferedStreamStats, PlayoutStats, RealtimeStats as InboundRealtimeStats,
    RealtimeStream, RealtimeStreamStats,
};
use iopp_ap::rtp::{
    BufferedCarriageCounters, BufferedStreamCounters, InboundCarriageCounters,
    InboundCarriageSource, PlayoutCounters, PushReplaySource, RealtimeStreamCounters,
    ReplayCounters,
};

pub fn replay_counters_from_stats(s: RealtimeStats) -> ReplayCounters {
    ReplayCounters {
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

/// Local newtype so win2ap can implement the kit trait without orphan-rule conflicts.
#[derive(Copy, Clone)]
pub struct PushSender<'a>(pub &'a RealtimeSender);

impl PushReplaySource for PushSender<'_> {
    fn push_replay_counters(&self) -> ReplayCounters {
        replay_counters_from_stats(self.0.stats())
    }
}

pub fn inbound_counters_from_stats(s: InboundRealtimeStats) -> InboundCarriageCounters {
    InboundCarriageCounters {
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

#[derive(Copy, Clone)]
pub struct InboundStream<'a>(pub &'a RealtimeStream);

impl InboundCarriageSource for InboundStream<'_> {
    fn inbound_carriage_counters(&self) -> InboundCarriageCounters {
        inbound_counters_from_stats(self.0.stats().receive)
    }
}

pub fn playout_counters_from_stats(s: PlayoutStats) -> PlayoutCounters {
    PlayoutCounters {
        scheduled: s.scheduled,
        unscheduled: s.unscheduled,
        resyncs: s.resyncs,
        ignored_outliers: s.ignored_outliers,
        silence_frames: s.silence_frames,
        skipped_frames: s.skipped_frames,
        dropped_packets: s.dropped_packets,
        error: s.error,
        correction_ppm: s.correction_ppm,
        latency: s.latency,
        latency_capped: s.latency_capped,
        latency_raised: s.latency_raised,
    }
}

pub fn realtime_stream_counters_from_stats(s: RealtimeStreamStats) -> RealtimeStreamCounters {
    RealtimeStreamCounters {
        receive: inbound_counters_from_stats(s.receive),
        playout: playout_counters_from_stats(s.playout),
        held: s.held,
    }
}

pub fn buffered_counters_from_stats(s: BufferedStats) -> BufferedCarriageCounters {
    BufferedCarriageCounters {
        packets_opened: s.packets_opened,
        packets_rejected: s.packets_rejected,
        packets_flushed: s.packets_flushed,
    }
}

pub fn buffered_stream_counters_from_stats(s: BufferedStreamStats) -> BufferedStreamCounters {
    BufferedStreamCounters {
        packets_opened: s.packets_opened,
        packets_rejected: s.packets_rejected,
        packets_undecodable: s.packets_undecodable,
        units_given_up: s.units_given_up,
        packets_decoded: s.packets_decoded,
        packets_dropped: s.packets_dropped,
        packets_placed: s.packets_placed,
        resyncs: s.resyncs,
        ignored_outliers: s.ignored_outliers,
        silence_frames: s.silence_frames,
        skipped_frames: s.skipped_frames,
        packets_played: s.packets_played,
        error_nanos: s.error_nanos,
        offset_nanos: s.offset_nanos,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_receive_stats_map_to_zero_counters() {
        let mapped = inbound_counters_from_stats(InboundRealtimeStats::default());
        assert_eq!(mapped, InboundCarriageCounters::default());
        let stream = realtime_stream_counters_from_stats(RealtimeStreamStats::default());
        assert_eq!(stream.held, 0);
        assert_eq!(
            buffered_counters_from_stats(BufferedStats::default()),
            BufferedCarriageCounters::default()
        );
        assert_eq!(
            buffered_stream_counters_from_stats(BufferedStreamStats::default()).packets_played,
            0
        );
        assert_eq!(
            playout_counters_from_stats(PlayoutStats::default()).scheduled,
            0
        );
    }

    #[test]
    fn push_stats_map_all_replay_fields() {
        let mut s = RealtimeStats::default();
        s.retransmit_requests = 3;
        s.replies_unavailable = 1;
        s.packets_built = 100;
        let c = replay_counters_from_stats(s);
        assert_eq!(c.retransmit_requests, 3);
        assert_eq!(c.replies_unavailable, 1);
        assert_eq!(c.packets_built, 100);
    }
}