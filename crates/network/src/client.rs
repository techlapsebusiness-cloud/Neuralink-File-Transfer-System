use neuralink_security::SNI_NAME;
use neuralink_shared::{NeuralinkError, Result};
use quinn::{ClientConfig, Connection, Endpoint};
use rustls::ClientConfig as RustlsClientConfig;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;

pub struct QuicClient {
    endpoint: Endpoint,
}

impl Clone for QuicClient {
    fn clone(&self) -> Self {
        Self {
            endpoint: self.endpoint.clone(),
        }
    }
}

impl QuicClient {
    pub fn new(rustls_client: Arc<RustlsClientConfig>) -> Result<Self> {
        Self::from_rustls(rustls_client)
    }

    pub fn from_rustls(rustls_client: Arc<RustlsClientConfig>) -> Result<Self> {
        let mut endpoint = Endpoint::client("0.0.0.0:0".parse().unwrap())
            .map_err(|e| NeuralinkError::Network(e.to_string()))?;
        let client_config = ClientConfig::new(Arc::new(
            quinn::crypto::rustls::QuicClientConfig::try_from(rustls_client)
                .map_err(|e| NeuralinkError::Network(e.to_string()))?,
        ));
        endpoint.set_default_client_config(client_config);
        Ok(Self { endpoint })
    }

    pub async fn connect(
        &self,
        addr: SocketAddr,
        rustls_client: Arc<RustlsClientConfig>,
    ) -> Result<Connection> {
        let mut endpoint = self.endpoint.clone();
        let client_config = ClientConfig::new(Arc::new(
            quinn::crypto::rustls::QuicClientConfig::try_from(rustls_client)
                .map_err(|e| NeuralinkError::Network(e.to_string()))?,
        ));
        endpoint.set_default_client_config(client_config);

        info!(%addr, "connecting QUIC");
        let connecting =
            endpoint.connect(addr, SNI_NAME).map_err(|e| NeuralinkError::Network(e.to_string()))?;
        let conn = connecting.await.map_err(|e| NeuralinkError::Network(e.to_string()))?;
        Ok(conn)
    }
}
