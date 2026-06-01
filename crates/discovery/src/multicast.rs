use neuralink_shared::{NeuralinkError, NodeInfo, Result, MULTICAST_ADDR, MULTICAST_PORT};
use serde::{Deserialize, Serialize};
use socket2::{Domain, Protocol, Socket, Type};
use std::net::{Ipv4Addr, SocketAddrV4, UdpSocket as StdUdpSocket};
use std::sync::Arc;
use tokio::net::UdpSocket;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BeaconPacket {
    pub node: NodeInfo,
    pub beacon_type: String,
}

pub struct MulticastBeacon {
    socket: Arc<UdpSocket>,
}

impl MulticastBeacon {
    /// Share the socket for concurrent send (heartbeat task) and recv loops.
    pub fn clone_for_send(&self) -> Self {
        Self { socket: Arc::clone(&self.socket) }
    }
    pub async fn bind() -> Result<Self> {
        let group = MULTICAST_ADDR.parse::<Ipv4Addr>().unwrap_or(Ipv4Addr::new(239, 255, 77, 88));

        let sock = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))
            .map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        sock.set_reuse_address(true).map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        #[cfg(unix)]
        sock.set_reuse_port(true).ok();
        let bind_addr: std::net::SocketAddr = format!("0.0.0.0:{}", MULTICAST_PORT)
            .parse()
            .map_err(|e: std::net::AddrParseError| NeuralinkError::Discovery(e.to_string()))?;
        sock.bind(&bind_addr.into()).map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        sock.join_multicast_v4(&group, &Ipv4Addr::UNSPECIFIED)
            .map_err(|e| NeuralinkError::Discovery(e.to_string()))?;

        let std_sock: StdUdpSocket = sock.into();
        std_sock.set_nonblocking(true).map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        let socket =
            UdpSocket::from_std(std_sock).map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        socket.set_broadcast(true).map_err(|e| NeuralinkError::Discovery(e.to_string()))?;

        Ok(Self { socket: Arc::new(socket) })
    }

    pub async fn send(&self, node: &NodeInfo) -> Result<()> {
        let packet = BeaconPacket { node: node.clone(), beacon_type: "heartbeat".into() };
        let data = serde_json::to_vec(&packet)?;
        let addr = SocketAddrV4::new(
            MULTICAST_ADDR.parse::<Ipv4Addr>().unwrap_or(Ipv4Addr::new(239, 255, 77, 88)),
            MULTICAST_PORT,
        );
        self.socket
            .send_to(&data, addr)
            .await
            .map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        Ok(())
    }

    pub async fn recv(&self, buf: &mut [u8]) -> Result<(BeaconPacket, std::net::SocketAddr)> {
        let (n, addr) = self
            .socket
            .recv_from(buf)
            .await
            .map_err(|e| NeuralinkError::Discovery(e.to_string()))?;
        let packet: BeaconPacket = serde_json::from_slice(&buf[..n])?;
        Ok((packet, addr))
    }
}
