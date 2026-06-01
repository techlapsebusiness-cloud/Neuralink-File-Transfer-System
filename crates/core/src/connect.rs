use crate::state::SharedStateHandle;
use neuralink_network::{build_hello, QuicClient};
use neuralink_security::TlsConfig;
use neuralink_shared::{NeuralinkError, NodeInfo, Result, APP_VERSION};
use quinn::Connection;
use rustls::ClientConfig;
use std::net::SocketAddr;
use std::sync::Arc;

/// Resolve best QUIC socket address for a discovered peer.
pub fn peer_socket_addr(peer: &NodeInfo) -> Result<SocketAddr> {
    let ip = peer
        .addresses
        .iter()
        .find(|a| !a.starts_with("127.") && a.as_str() != "0.0.0.0")
        .ok_or_else(|| {
            NeuralinkError::Network(format!(
                "no LAN address for peer {} — ensure both devices are on the same network",
                peer.display_name()
            ))
        })?;
    format!("{}:{}", ip, peer.quic_port)
        .parse::<SocketAddr>()
        .map_err(|e: std::net::AddrParseError| NeuralinkError::Network(e.to_string()))
}

pub fn build_hello_from_state(state: &SharedStateHandle) -> neuralink_protocol::HelloPayload {
    let s = state.read();
    build_hello(&s.device_id.to_string(), &s.hostname, APP_VERSION, &s.tls.fingerprint)
}

pub fn client_config(
    tls: &TlsConfig,
    trusted_fingerprints: &[String],
    allow_unknown: bool,
) -> Result<Arc<ClientConfig>> {
    tls.build_client(trusted_fingerprints, allow_unknown)
}

pub async fn connect_to_peer(
    client: &QuicClient,
    tls: &TlsConfig,
    trusted_fingerprints: &[String],
    peer: &NodeInfo,
    allow_unknown: bool,
) -> Result<Connection> {
    let addr = peer_socket_addr(peer)?;
    let rustls = client_config(tls, trusted_fingerprints, allow_unknown)?;
    client.connect(addr, rustls).await
}
