//! AirPlay TCP/UDP host loop (adapted from cidermill-airplay `examples/receiver.rs`).

use crate::adapters::cidermill_rtp::InboundStream;
use crate::audio::playout::QueueDelay;
use crate::audio::render_playback::WasapiPcmSink;
use crate::session::log_to_file;
use cidermill_airplay::receiver::{
    AudioStreamSetup, PortAllocator, PortKind, RealtimeStream, RealtimeStreamConfig,
    ReceiverConfig, ReceiverConnection, ReceiverEvent, SessionTiming, SinkDelay, StreamOutput,
};
use cidermill_airplay::timing::{ClockEstimate, NtpFollower};
use cidermill_airplay::{AirPlayError, NtpTimestamp, OsRng, Result};
use iopp_ap::rtp::{format_inbound_carriage_detail, InboundCarriageSampler, InboundCarriageSource};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LOG_PREFIX: &str = "[receive]";

fn sink_delay(queue: QueueDelay) -> SinkDelay {
    match queue {
        QueueDelay::Known(duration) => SinkDelay::Known(duration),
        QueueDelay::Unknown => SinkDelay::Unknown,
    }
}

pub struct HostOptions {
    pub output_device_id: Option<String>,
}

enum Command {
    Flush(Option<u16>, Option<cidermill_airplay::RtpTimestamp>),
    Stop,
}

struct Ports {
    ip: IpAddr,
    udp: HashMap<u16, UdpSocket>,
    audio: Option<Sender<Command>>,
}

impl PortAllocator for Ports {
    fn allocate_port(&mut self, kind: PortKind) -> Result<u16> {
        match kind {
            PortKind::Event => {
                let listener = TcpListener::bind((self.ip, 0))?;
                let port = listener.local_addr()?.port();
                std::thread::spawn(move || {
                    if let Ok((mut events, _)) = retry_interrupted(|| listener.accept()) {
                        let _ = events.read_to_end(&mut Vec::new());
                    }
                });
                Ok(port)
            }
            PortKind::AudioData | PortKind::AudioControl => {
                let socket = UdpSocket::bind((self.ip, 0))?;
                let port = socket.local_addr()?.port();
                self.udp.insert(port, socket);
                Ok(port)
            }
            other => Err(AirPlayError::Protocol(format!(
                "{other:?} is not served by win2ap receive"
            ))),
        }
    }
}

impl Ports {
    fn command(&self, command: Command) {
        if let Some(audio) = &self.audio {
            let _ = audio.send(command);
        }
    }

    fn play(
        &mut self,
        setup: &AudioStreamSetup,
        peer: IpAddr,
        clocks: Clocks,
        options: HostOptions,
        stop_listener: Arc<AtomicBool>,
    ) -> Result<()> {
        let take = |udp: &mut HashMap<u16, UdpSocket>, port| {
            udp.remove(&port)
                .ok_or_else(|| AirPlayError::InvalidState(format!("no socket for port {port}")))
        };
        let data = take(&mut self.udp, setup.data_port)?;
        let control = take(&mut self.udp, setup.control_port)?;
        data.set_read_timeout(Some(iopp_ap::rtp::RecvDeadline::default().deadline.budget))?;
        control.set_nonblocking(true)?;
        let sender_control = (setup.sender_control_port != 0)
            .then(|| SocketAddr::new(peer, setup.sender_control_port));
        let mut stream = RealtimeStream::from_setup(setup, RealtimeStreamConfig::default())?;
        log_to_file(&format!(
            "{LOG_PREFIX} audio stream: {} Hz, {} ch",
            setup.format.sample_rate, setup.format.channels
        ));
        let (commands, inbox) = channel();
        self.command(Command::Stop);
        self.audio = Some(commands);
        let open_opts = options.clone();
        let sr = setup.format.sample_rate;
        let ch = setup.format.channels;
        std::thread::spawn(move || {
            let mut device =
                match WasapiPcmSink::open(open_opts.output_device_id.as_deref(), sr, ch) {
                    Ok(d) => d,
                    Err(e) => {
                        log_to_file(&format!("{LOG_PREFIX} audio output failed: {e:#}"));
                        return;
                    }
                };
            let mut datagram = [0u8; 2048];
            let mut last_heard = Instant::now();
            let mut heard_any = false;
            let mut inbound = InboundCarriageSampler::default();
            'stream: while (!heard_any || last_heard.elapsed() < Duration::from_secs(3))
                && !clocks.closed.load(Ordering::Relaxed)
                && !stop_listener.load(Ordering::Relaxed)
            {
                let read = recv_datagram(&data, &mut datagram).map(|(read, _)| read);
                while let Ok(command) = inbox.try_recv() {
                    match command {
                        Command::Flush(sequence, rtp_time) => {
                            stream.flush(sequence, rtp_time);
                            device.flush();
                        }
                        Command::Stop => break 'stream,
                    }
                }
                if let Ok(read) = read {
                    heard_any = true;
                    last_heard = Instant::now();
                    let _ = stream.on_data(&datagram[..read]);
                }
                while let Ok(read) = control.recv(&mut datagram) {
                    let _ = stream.on_control(&datagram[..read]);
                }
                for request in stream.retransmit_requests(clocks.now()) {
                    if let Some(to) = sender_control {
                        let _ = control.send_to(&request, to);
                    }
                }
                if let Some(rates) =
                    inbound.maybe_sample(InboundStream(&stream).inbound_carriage_counters(), Instant::now())
                {
                    log_to_file(&format!(
                        "[health] episode=network_stats detail={}",
                        format_inbound_carriage_detail(&rates)
                    ));
                }
                loop {
                    let now = clocks.now();
                    let delay = sink_delay(device.delay(now));
                    let Some(out) = stream.poll(now, clocks.estimate(), delay) else {
                        break;
                    };
                    match out {
                        StreamOutput::Silence(frames) => {
                            device.silence(now, frames);
                        }
                        StreamOutput::Packet(packet) => {
                            device.write(now, packet.audible());
                        }
                        StreamOutput::Begin {
                            sample_rate,
                            channels,
                            ..
                        } => log_to_file(&format!(
                            "{LOG_PREFIX} first audio: {sample_rate} Hz, {channels} ch"
                        )),
                        _ => {}
                    }
                }
            }
            log_to_file(&format!("{LOG_PREFIX} audio ended"));
        });
        Ok(())
    }
}

#[derive(Clone)]
struct Clocks {
    started: Instant,
    epoch: NtpTimestamp,
    sender: Arc<Mutex<Option<ClockEstimate>>>,
    closed: Arc<AtomicBool>,
}

impl Clocks {
    fn now(&self) -> Duration {
        self.started.elapsed()
    }

    fn estimate(&self) -> Option<ClockEstimate> {
        *self.sender.lock().unwrap_or_else(|e| e.into_inner())
    }
}

struct Closed(Arc<AtomicBool>);

impl Drop for Closed {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

pub fn serve_forever(
    listener: TcpListener,
    config: Arc<ReceiverConfig>,
    options: HostOptions,
    stop: Arc<AtomicBool>,
) {
    let _ = listener.set_nonblocking(true);
    while !stop.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                let (config, options, stop_conn) =
                    (Arc::clone(&config), options.clone(), Arc::clone(&stop));
                std::thread::spawn(move || {
                    if let Err(e) = connection(stream, config, options, stop_conn) {
                        log_to_file(&format!("{LOG_PREFIX} connection closed: {e}"));
                    }
                });
            }
            Err(e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::Interrupted =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(_) => break,
        }
    }
}

fn connection(
    mut stream: TcpStream,
    config: Arc<ReceiverConfig>,
    options: HostOptions,
    stop_listener: Arc<AtomicBool>,
) -> Result<()> {
    let peer = stream.peer_addr()?;
    log_to_file(&format!("{LOG_PREFIX} sender connected from {}", peer.ip()));
    let local = stream.local_addr()?.ip();
    let mut receiver = ReceiverConnection::new(config, local, Box::new(OsRng));
    receiver.set_peer_ip(peer.ip());
    let mut ports = Ports {
        ip: local,
        udp: HashMap::new(),
        audio: None,
    };
    let clocks = Clocks {
        started: Instant::now(),
        epoch: NtpTimestamp::now(),
        sender: Arc::default(),
        closed: Arc::default(),
    };
    let _closed = Closed(Arc::clone(&clocks.closed));
    let mut buffer = [0u8; 64 * 1024];
    loop {
        if stop_listener.load(Ordering::Relaxed) {
            return Ok(());
        }
        let read = match stream.read(&mut buffer) {
            Ok(0) => {
                log_to_file(&format!("{LOG_PREFIX} sender disconnected"));
                return Ok(());
            }
            Ok(read) => read,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e.into()),
        };
        let reply = receiver.receive(&buffer[..read], &mut ports, clocks.now())?;
        while let Some(event) = receiver.poll_event() {
            match event {
                ReceiverEvent::ShowPin { pin } => {
                    log_to_file(&format!(
                        "{LOG_PREFIX} pairing PIN: {pin} — enter on iPhone"
                    ));
                }
                ReceiverEvent::SessionSetup {
                    timing: SessionTiming::Ntp { port },
                    ..
                } if port != 0 => {
                    follow(local, SocketAddr::new(peer.ip(), port), clocks.clone())?;
                }
                ReceiverEvent::AudioStream(setup) => {
                    ports.play(
                        &setup,
                        peer.ip(),
                        clocks.clone(),
                        options.clone(),
                        Arc::clone(&stop_listener),
                    )?;
                }
                ReceiverEvent::Flush { sequence, rtp_time } => {
                    ports.command(Command::Flush(sequence, rtp_time));
                }
                ReceiverEvent::Teardown { .. } => {
                    ports.command(Command::Stop);
                }
                ReceiverEvent::PlayUrl { .. } => {
                    log_to_file(&format!(
                        "{LOG_PREFIX} URL playback not supported in receive v1"
                    ));
                }
                _ => {}
            }
        }
        stream.write_all(&reply)?;
    }
}

fn follow(local: IpAddr, sender: SocketAddr, clocks: Clocks) -> Result<()> {
    let socket = UdpSocket::bind((local, 0))?;
    socket.set_read_timeout(Some(
        iopp_ap::ntp::FollowDeadline::default().deadline.budget,
    ))?;
    let mut follower = NtpFollower::new(clocks.epoch);
    std::thread::spawn(move || {
        let mut buffer = [0u8; 128];
        while !clocks.closed.load(Ordering::Relaxed) {
            if let Some(request) = follower.poll_request(clocks.now()) {
                let _ = socket.send_to(&request, sender);
            }
            let Ok((read, from)) = recv_datagram(&socket, &mut buffer) else {
                continue;
            };
            if from != sender {
                continue;
            }
            if follower.on_reply(&buffer[..read], clocks.now()).is_some() {
                let estimate = follower.estimate();
                *clocks.sender.lock().unwrap_or_else(|e| e.into_inner()) = estimate;
            }
        }
    });
    Ok(())
}

fn retry_interrupted<T>(mut op: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    loop {
        match op() {
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            other => return other,
        }
    }
}

fn recv_datagram(socket: &UdpSocket, buffer: &mut [u8]) -> std::io::Result<(usize, SocketAddr)> {
    match retry_interrupted(|| socket.peek_from(buffer)) {
        Err(e)
            if matches!(
                e.kind(),
                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
            ) =>
        {
            Err(e)
        }
        _ => retry_interrupted(|| socket.recv_from(buffer)),
    }
}

impl Clone for HostOptions {
    fn clone(&self) -> Self {
        Self {
            output_device_id: self.output_device_id.clone(),
        }
    }
}
