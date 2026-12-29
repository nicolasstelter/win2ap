use iopp_ap::rtp::{RecvPacket, RtpPacket, SendPacket};
use std::net::{SocketAddr, UdpSocket};

pub struct UdpCarriage {
    socket: UdpSocket,
    peer: SocketAddr,
    ssrc: u32,
}

impl UdpCarriage {
    pub fn bind(local: SocketAddr, peer: SocketAddr) -> Result<Self, String> {
        let socket = UdpSocket::bind(local).map_err(|e| e.to_string())?;
        socket
            .set_read_timeout(Some(std::time::Duration::from_millis(200)))
            .map_err(|e| e.to_string())?;
        Ok(Self {
            socket,
            peer,
            ssrc: 0x5732_4150,
        })
    }
}

impl SendPacket for UdpCarriage {
    fn send(&mut self, packet: &RtpPacket) -> Result<(), String> {
        self.socket
            .send_to(&packet.encode(self.ssrc, false), self.peer)
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}

impl RecvPacket for UdpCarriage {
    fn recv(&mut self) -> Result<RtpPacket, String> {
        let mut buf = [0u8; 2048];
        let (n, _) = self.socket.recv_from(&mut buf).map_err(|e| e.to_string())?;
        let (packet, _, _) = RtpPacket::decode(&buf[..n])?;
        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
            timestamp: 10,
            payload_type: 96,
            payload: vec![4, 5],
        };
        left.send(&packet).unwrap();
        let got = right.recv().unwrap();
        assert_eq!(got.sequence, 9);
        assert_eq!(got.payload, vec![4, 5]);
    }
}
