use neuralink_security::TlsConfig;
use neuralink_shared::{NeuralinkError, Result};
use quinn::{Endpoint, ServerConfig};
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

pub struct QuicServer {
    endpoint: Endpoint,
    pub addr: SocketAddr,
}

impl QuicServer {
    pub fn bind(bind_addr: SocketAddr, tls: &TlsConfig) -> Result<Self> {
        let server_config = ServerConfig::with_crypto(Arc::new(
            quinn::crypto::rustls::QuicServerConfig::try_from(tls.server.clone())
                .map_err(|e| NeuralinkError::Network(e.to_string()))?,
        ));

        let endpoint = Endpoint::server(server_config, bind_addr)
            .map_err(|e| NeuralinkError::Network(e.to_string()))?;
        let addr = endpoint.local_addr().map_err(|e| NeuralinkError::Network(e.to_string()))?;
        info!(%addr, "QUIC server listening");
        Ok(Self { endpoint, addr })
    }

    pub fn endpoint(&self) -> &Endpoint {
        &self.endpoint
    }

    pub async fn accept(&self) -> Result<quinn::Incoming> {
        self.endpoint.accept().await.ok_or_else(|| NeuralinkError::Network("server closed".into()))
    }
}
