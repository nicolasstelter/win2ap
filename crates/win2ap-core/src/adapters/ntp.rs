use iopp_ap::ntp::{Clock, Follow, NtpError, NtpTimestamp};
use std::time::{SystemTime, UNIX_EPOCH};

pub struct HostClock;

impl Clock for HostClock {
    fn now(&self) -> NtpTimestamp {
        let dur = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        NtpTimestamp::from_unix(dur.as_secs(), dur.subsec_nanos())
    }
}

pub struct LastStamp {
    last: Option<NtpTimestamp>,
}

impl LastStamp {
    pub fn new() -> Self {
        Self { last: None }
    }
}

impl Default for LastStamp {
    fn default() -> Self {
        Self::new()
    }
}

impl Follow for LastStamp {
    fn observe(&mut self, remote: NtpTimestamp) -> Result<(), NtpError> {
        self.last = Some(remote);
        Ok(())
    }
    fn estimate(&self) -> Option<NtpTimestamp> {
        self.last
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iopp_ap::ntp::NTP_UNIX_OFFSET;

    #[test]
    fn host_clock_now_returns_ntp_epoch_seconds() {
        assert!(HostClock.now().seconds > NTP_UNIX_OFFSET as u32);
    }
}
