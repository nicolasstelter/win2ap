use crate::audio::FramePcm;
use crossbeam_channel::{bounded, Receiver, Sender};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

const PER_SPEAKER_QUEUE: usize = 128;

struct SpeakerFeed {
    tx: Sender<FramePcm>,
    active: AtomicBool,
}

pub struct CaptureFanout {
    stop: Arc<AtomicBool>,
    speakers: Arc<Mutex<HashMap<String, Arc<SpeakerFeed>>>>,
    pump: Mutex<Option<JoinHandle<()>>>,
}

impl CaptureFanout {
    pub fn start(source_rx: Receiver<FramePcm>) -> Arc<Self> {
        let stop = Arc::new(AtomicBool::new(false));
        let speakers: Arc<Mutex<HashMap<String, Arc<SpeakerFeed>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let stop_pump = Arc::clone(&stop);
        let speakers_pump = Arc::clone(&speakers);
        let pump = thread::spawn(move || {
            while !stop_pump.load(Ordering::SeqCst) {
                match source_rx.recv_timeout(std::time::Duration::from_millis(200)) {
                    Ok(frame) => {
                        let map = speakers_pump.lock();
                        for feed in map.values() {
                            if feed.active.load(Ordering::SeqCst) {
                                let _ = feed.tx.try_send(frame);
                            }
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                }
            }
        });
        Arc::new(Self {
            stop,
            speakers,
            pump: Mutex::new(Some(pump)),
        })
    }

    /// Reserve a per-speaker queue. Frames are not copied until [`Self::begin_stream`].
    pub fn register(&self, speaker_id: &str) -> Receiver<FramePcm> {
        let (tx, rx) = bounded(PER_SPEAKER_QUEUE);
        self.speakers.lock().insert(
            speaker_id.to_string(),
            Arc::new(SpeakerFeed {
                tx,
                active: AtomicBool::new(false),
            }),
        );
        rx
    }

    /// Attach this speaker to the shared capture pump once AirPlay audio is streaming.
    pub fn begin_stream(&self, speaker_id: &str) {
        if let Some(feed) = self.speakers.lock().get(speaker_id) {
            feed.active.store(true, Ordering::SeqCst);
        }
    }

    /// Detach on session end or before reconnect; idempotent.
    pub fn end_stream(&self, speaker_id: &str) {
        if let Some(feed) = self.speakers.lock().get(speaker_id) {
            feed.active.store(false, Ordering::SeqCst);
        }
    }

    pub fn unregister(&self, speaker_id: &str) {
        self.end_stream(speaker_id);
        self.speakers.lock().remove(speaker_id);
    }
}

impl Drop for CaptureFanout {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(h) = self.pump.lock().take() {
            let _ = h.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossbeam_channel::unbounded;

    #[test]
    fn waiting_speaker_gets_no_frames_until_begin_stream() {
        let (tx, rx) = unbounded();
        let hub = CaptureFanout::start(rx);
        let speaker = hub.register("a");
        let frame = [1i16; crate::audio::PCM_FRAME_SAMPLES];
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(speaker.try_recv().is_err());

        hub.begin_stream("a");
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(speaker.try_recv().ok(), Some(frame));
    }

    #[test]
    fn fanout_delivers_to_two_active_speakers() {
        let (tx, rx) = unbounded();
        let hub = CaptureFanout::start(rx);
        let a = hub.register("a");
        let b = hub.register("b");
        hub.begin_stream("a");
        hub.begin_stream("b");
        let frame = [0i16; crate::audio::PCM_FRAME_SAMPLES];
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(a.try_recv().is_ok());
        assert!(b.try_recv().is_ok());
    }

    #[test]
    fn end_stream_pauses_until_begin_stream_again() {
        let (tx, rx) = unbounded();
        let hub = CaptureFanout::start(rx);
        let speaker = hub.register("a");
        hub.begin_stream("a");
        hub.end_stream("a");
        let frame = [2i16; crate::audio::PCM_FRAME_SAMPLES];
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(speaker.try_recv().is_err());
        hub.begin_stream("a");
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert_eq!(speaker.try_recv().ok(), Some(frame));
    }
}
