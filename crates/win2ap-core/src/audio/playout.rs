//! Product playout queue delay (orchestration / audio). Wire sink types map in inbound adapter.

use std::time::Duration;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueDelay {
    Known(Duration),
    Unknown,
}

impl QueueDelay {
    pub fn known_queued_plus_device_latency(queued: Duration, device_latency: Duration) -> Self {
        Self::Known(queued.saturating_add(device_latency))
    }
}
