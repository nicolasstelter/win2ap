use crate::audio::FramePcm;
use crossbeam_channel::{bounded, Receiver, Sender};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};

const PER_ROOM_QUEUE: usize = 128;

pub struct CaptureFanout {
    stop: Arc<AtomicBool>,
    subscribers: Arc<Mutex<HashMap<String, Sender<FramePcm>>>>,
    pump: Mutex<Option<JoinHandle<()>>>,
}

impl CaptureFanout {
    pub fn start(source_rx: Receiver<FramePcm>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let subscribers: Arc<Mutex<HashMap<String, Sender<FramePcm>>>> =
            Arc::new(Mutex::new(HashMap::new()));
        let stop_pump = Arc::clone(&stop);
        let subs_pump = Arc::clone(&subscribers);
        let pump = thread::spawn(move || {
            while !stop_pump.load(Ordering::SeqCst) {
                match source_rx.recv_timeout(std::time::Duration::from_millis(200)) {
                    Ok(frame) => {
                        let map = subs_pump.lock();
                        for tx in map.values() {
                            let _ = tx.try_send(frame);
                        }
                    }
                    Err(crossbeam_channel::RecvTimeoutError::Disconnected) => break,
                    Err(crossbeam_channel::RecvTimeoutError::Timeout) => {}
                }
            }
        });
        Self {
            stop,
            subscribers,
            pump: Mutex::new(Some(pump)),
        }
    }

    pub fn subscribe(&self, room_id: &str) -> Receiver<FramePcm> {
        let (tx, rx) = bounded(PER_ROOM_QUEUE);
        self.subscribers
            .lock()
            .insert(room_id.to_string(), tx);
        rx
    }

    pub fn unsubscribe(&self, room_id: &str) {
        self.subscribers.lock().remove(room_id);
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
    fn fanout_delivers_to_two_rooms() {
        let (tx, rx) = unbounded();
        let hub = CaptureFanout::start(rx);
        let a = hub.subscribe("a");
        let b = hub.subscribe("b");
        let frame = [0i16; crate::audio::PCM_FRAME_SAMPLES];
        tx.send(frame).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(50));
        assert!(a.try_recv().is_ok());
        assert!(b.try_recv().is_ok());
    }
}