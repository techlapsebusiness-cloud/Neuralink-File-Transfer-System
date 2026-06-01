use neuralink_discovery::DiscoveryEngine;
use neuralink_security::{Identity, PairingManager, TlsConfig};
use neuralink_shared::DeviceId;
use neuralink_transfer_engine::TransferEngine;
use parking_lot::RwLock;
use std::sync::Arc;
use std::time::Instant;

pub struct SharedState {
    pub device_id: DeviceId,
    pub identity: Identity,
    pub tls: Arc<TlsConfig>,
    pub discovery: Arc<DiscoveryEngine>,
    pub transfers: Arc<TransferEngine>,
    pub pairing: Arc<PairingManager>,
    pub started_at: Instant,
    pub hostname: String,
}

impl SharedState {
    pub fn uptime_secs(&self) -> u64 {
        self.started_at.elapsed().as_secs()
    }
}

pub type SharedStateHandle = Arc<RwLock<SharedState>>;
