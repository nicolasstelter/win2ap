use iopp_ap::rtp::{RecvDeadline, RecvPacket, RtpError, RtpPacket, SendPacket};
use std::net::{SocketAddr, UdpSocket};

pub struct UdpCarriage {
    socket: UdpSocket,
    peer: SocketAddr,
    ssrc: u32,
}

impl UdpCarriage {
    pub fn bind(local: SocketAddr, peer: SocketAddr) -> Result<Self, String> {
        Self::bind_with(local, peer, RecvDeadline::default())
    }

    pub fn bind_with(
        local: SocketAddr,
        peer: SocketAddr,
        deadline: RecvDeadline,
    ) -> Result<Self, String> {
        let socket = UdpSocket::bind(local).map_err(|e| e.to_string())?;
        let mut carriage = Self {
            socket,
            peer,
            ssrc: 0x5732_4150,
        };
        carriage
            .set_recv_deadline(deadline)
            .map_err(|e| e.to_string())?;
        Ok(carriage)
    }
}

impl SendPacket for UdpCarriage {
    fn send(&mut self, packet: &RtpPacket) -> Result<(), RtpError> {
        let mut outbound = packet.clone();
        if outbound.ssrc == 0 {
            outbound.ssrc = self.ssrc;
        }
        self.socket
            .send_to(&outbound.encode(), self.peer)
            .map_err(|e| RtpError::transient(e.to_string()))?;
        Ok(())
    }
}

impl RecvPacket for UdpCarriage {
    fn set_recv_deadline(&mut self, deadline: RecvDeadline) -> Result<(), RtpError> {
        self.socket
            .set_read_timeout(Some(deadline.deadline.budget))
            .map_err(|e| RtpError::transient(e.to_string()))
    }

    fn recv(&mut self) -> Result<RtpPacket, RtpError> {
        let mut buf = [0u8; 2048];
        let (n, _) = self.socket.recv_from(&mut buf).map_err(|e| {
            if matches!(
                e.kind(),
                std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
            ) {
                RtpError::timeout(e.to_string())
            } else {
                RtpError::transient(e.to_string())
            }
        })?;
        RtpPacket::decode(&buf[..n])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use iopp_ap::rtp::RtpTimestamp;
    use std::net::{IpAddr, Ipv4Addr};

    #[test]
    fn udp_send_then_recv_roundtrip_preserves_sequence() {
        let a = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 0);
        let mut left = UdpCarriage::bind(a, a).unwrap();
        let left_addr = left.socket.local_addr().unwrap();
        let mut right = UdpCarriage::bind(a, left_addr).unwrap();
        let right_addr = right.socket.local_addr().unwrap();
        left.peer = right_addr;
        let packet = RtpPacket {
            sequence: 9,
            timestamp: RtpTimestamp::new(10),
            payload_type: 96,
            ssrc: 0,
            marker: false,
            payload: vec![4, 5],
        };
        left.send(&packet).unwrap();
        let got = right.recv().unwrap();
        assert_eq!(got.sequence, 9);
        assert_eq!(got.payload, vec![4, 5]);
        assert_eq!(got.ssrc, 0x5732_4150);
    }
}
