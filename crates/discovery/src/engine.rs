use crate::multicast::MulticastBeacon;
use chrono::Utc;
use dashmap::DashMap;
use mdns_sd::{ServiceDaemon, ServiceInfo};
use neuralink_shared::{
    DeviceId, NodeInfo, OSType, Result, TransferCapabilities, APP_VERSION, DEFAULT_QUIC_PORT,
    HEARTBEAT_INTERVAL_SECS, MDNS_SERVICE_TYPE, NODE_TIMEOUT_SECS,
};
use parking_lot::RwLock;
use std::collections::HashSet;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

pub type NodeMap = Arc<DashMap<DeviceId, NodeInfo>>;

/// Control signals sent to discovery background tasks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryControl {
    /// Send an immediate multicast heartbeat and refresh mDNS advertisement.
    TriggerScan,
    /// Re-register mDNS with updated local node fields (nickname, etc.).
    RefreshAdvertisement,
}

pub struct DiscoveryEngine {
    pub nodes: NodeMap,
    local_node: Arc<RwLock<NodeInfo>>,
    shutdown: tokio::sync::watch::Sender<bool>,
    control_tx: mpsc::UnboundedSender<DiscoveryControl>,
    control_rx: std::sync::Mutex<Option<mpsc::UnboundedReceiver<DiscoveryControl>>>,
    active: Arc<AtomicBool>,
    started: Arc<AtomicBool>,
}

impl DiscoveryEngine {
    pub fn new(
        device_id: DeviceId,
        hostname: String,
        nickname: Option<String>,
        quic_port: u16,
    ) -> Self {
        let addresses = neuralink_shared::net::local_lan_addresses();
        let local_node = NodeInfo {
            device_id: device_id.clone(),
            hostname,
            nickname,
            os: OSType::current(),
            app_version: APP_VERSION.to_string(),
            quic_port,
            addresses,
            capabilities: TransferCapabilities::default(),
            encryption_support: true,
            last_seen: Utc::now(),
        };
        let (shutdown, _) = tokio::sync::watch::channel(false);
        let (control_tx, control_rx) = mpsc::unbounded_channel();
        Self {
            nodes: Arc::new(DashMap::new()),
            local_node: Arc::new(RwLock::new(local_node)),
            shutdown,
            control_tx,
            control_rx: std::sync::Mutex::new(Some(control_rx)),
            active: Arc::new(AtomicBool::new(false)),
            started: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_active(&self) -> bool {
        self.active.load(Ordering::Relaxed)
    }

    pub fn is_started(&self) -> bool {
        self.started.load(Ordering::Relaxed)
    }

    pub fn pause(&self) {
        self.active.store(false, Ordering::Relaxed);
    }

    pub fn resume(&self) {
        self.active.store(true, Ordering::Relaxed);
    }

    pub fn local_node(&self) -> NodeInfo {
        self.local_node.read().clone()
    }

    pub fn device_id(&self) -> DeviceId {
        self.local_node.read().device_id.clone()
    }

    pub fn update_local_nickname(&self, nickname: String) {
        self.local_node.write().nickname = Some(nickname);
        let _ = self.control_tx.send(DiscoveryControl::RefreshAdvertisement);
    }

    pub fn update_local_identity(&self, device_id: DeviceId, nickname: Option<String>) {
        {
            let mut local = self.local_node.write();
            local.device_id = device_id;
            local.nickname = nickname;
            local.addresses = neuralink_shared::net::local_lan_addresses();
        }
        let _ = self.control_tx.send(DiscoveryControl::RefreshAdvertisement);
    }

    pub fn refresh_local_addresses(&self) {
        self.local_node.write().addresses = neuralink_shared::net::local_lan_addresses();
    }

    /// Request an immediate discovery pulse (multicast beacon + mDNS refresh).
    pub fn trigger_scan(&self) {
        let _ = self.control_tx.send(DiscoveryControl::TriggerScan);
    }

    pub fn list_nodes(&self) -> Vec<NodeInfo> {
        self.nodes.iter().map(|e| e.value().clone()).collect()
    }

    pub fn upsert_node(&self, mut node: NodeInfo) {
        node.last_seen = Utc::now();
        self.nodes.insert(node.device_id.clone(), node);
    }

    pub fn shutdown(&self) {
        let _ = self.shutdown.send(true);
    }

    /// Start mDNS registration + browse and multicast heartbeat.
    pub async fn start(
        &self,
        discovery_enabled: bool,
        mdns_enabled: bool,
        multicast_enabled: bool,
        event_tx: mpsc::UnboundedSender<DiscoveryEvent>,
    ) -> Result<()> {
        if !discovery_enabled {
            return Ok(());
        }

        self.active.store(true, Ordering::Relaxed);
        self.started.store(true, Ordering::Relaxed);

        let control_rx = self.control_rx.lock().unwrap().take().ok_or_else(|| {
            neuralink_shared::NeuralinkError::Discovery("discovery already started".into())
        })?;

        let shutdown_rx = self.shutdown.subscribe();
        let active = self.active.clone();

        let mdns_on = mdns_enabled;
        let mc_on = multicast_enabled;

        if mdns_on || mc_on {
            let (mdns_ctrl_tx, mdns_ctrl_rx) = mpsc::unbounded_channel::<DiscoveryControl>();
            let (mc_ctrl_tx, mc_ctrl_rx) = mpsc::unbounded_channel::<DiscoveryControl>();

            tokio::spawn(async move {
                let mut control_rx = control_rx;
                while let Some(cmd) = control_rx.recv().await {
                    if mdns_on {
                        let _ = mdns_ctrl_tx.send(cmd);
                    }
                    if mc_on {
                        let _ = mc_ctrl_tx.send(cmd);
                    }
                }
            });

            if mdns_on {
                let local = self.local_node.clone();
                let nodes = self.nodes.clone();
                let tx = event_tx.clone();
                let active = active.clone();
                tokio::spawn(async move {
                    if let Err(e) = run_mdns(local, nodes, tx, mdns_ctrl_rx, active).await {
                        warn!(error = %e, "mDNS discovery error");
                    }
                });
            }

            if mc_on {
                let local = self.local_node.clone();
                let nodes = self.nodes.clone();
                let tx = event_tx.clone();
                let mut shutdown = shutdown_rx.clone();
                let active = active.clone();
                tokio::spawn(async move {
                    if let Err(e) =
                        run_multicast(local, nodes, tx, &mut shutdown, mc_ctrl_rx, active).await
                    {
                        warn!(error = %e, "multicast discovery error");
                    }
                });
            }
        }

        // Prune stale nodes
        let nodes = self.nodes.clone();
        let tx = event_tx.clone();
        let active = active.clone();
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_secs(HEARTBEAT_INTERVAL_SECS)).await;
                if !active.load(Ordering::Relaxed) {
                    continue;
                }
                let now = Utc::now();
                nodes.retain(|_, node| {
                    let alive = (now - node.last_seen).num_seconds() < NODE_TIMEOUT_SECS as i64;
                    if !alive {
                        let _ = tx.send(DiscoveryEvent::NodeOffline(node.device_id.clone()));
                    }
                    alive
                });
            }
        });

        Ok(())
    }
}

#[derive(Debug, Clone)]
pub enum DiscoveryEvent {
    NodeFound(NodeInfo),
    NodeUpdated(NodeInfo),
    NodeOffline(DeviceId),
    /// Another machine on the LAN is using our device_id.
    DuplicateDeviceId(NodeInfo),
}

/// Returns true when a remote node shares our device_id but is clearly a different machine.
pub fn is_foreign_duplicate(local: &NodeInfo, remote: &NodeInfo) -> bool {
    if local.device_id != remote.device_id {
        return false;
    }
    let local_ips: HashSet<&str> = local.addresses.iter().map(|s| s.as_str()).collect();
    remote.addresses.iter().all(|a| !local_ips.contains(a.as_str()))
}

fn mdns_instance_name(local: &NodeInfo) -> String {
    format!("{}-{}", local.short_id(), local.hostname)
}

fn build_mdns_properties(local: &NodeInfo) -> Vec<(&str, String)> {
    vec![
        ("device_id", local.device_id.to_string()),
        ("hostname", local.hostname.clone()),
        ("nickname", local.nickname.clone().unwrap_or_default()),
        ("os", local.os.to_string()),
        ("version", local.app_version.clone()),
        ("quic_port", local.quic_port.to_string()),
    ]
}

fn register_mdns(mdns: &ServiceDaemon, local: &NodeInfo) -> neuralink_shared::Result<ServiceInfo> {
    let properties = build_mdns_properties(local);
    let props_refs: Vec<(&str, &str)> = properties.iter().map(|(k, v)| (*k, v.as_str())).collect();

    let my_addr = local.addresses.first().cloned().unwrap_or_else(|| "127.0.0.1".to_string());

    let instance = mdns_instance_name(local);
    let service_info = ServiceInfo::new(
        MDNS_SERVICE_TYPE,
        &instance,
        &format!("{}.local.", local.hostname),
        my_addr.as_str(),
        local.quic_port,
        &props_refs[..],
    )
    .map_err(|e| neuralink_shared::NeuralinkError::Discovery(e.to_string()))?;

    mdns.register(service_info.clone())
        .map_err(|e| neuralink_shared::NeuralinkError::Discovery(e.to_string()))?;

    Ok(service_info)
}

async fn run_mdns(
    local: Arc<RwLock<NodeInfo>>,
    nodes: NodeMap,
    tx: mpsc::UnboundedSender<DiscoveryEvent>,
    mut control: mpsc::UnboundedReceiver<DiscoveryControl>,
    active: Arc<AtomicBool>,
) -> neuralink_shared::Result<()> {
    let mdns = ServiceDaemon::new()
        .map_err(|e| neuralink_shared::NeuralinkError::Discovery(e.to_string()))?;

    let local_id = local.read().device_id.clone();
    let mut registered = register_mdns(&mdns, &local.read())?;

    let receiver = mdns
        .browse(MDNS_SERVICE_TYPE)
        .map_err(|e| neuralink_shared::NeuralinkError::Discovery(e.to_string()))?;

    info!("mDNS discovery active");
    loop {
        if !active.load(Ordering::Relaxed) {
            tokio::time::sleep(Duration::from_millis(200)).await;
            continue;
        }

        tokio::select! {
            cmd = control.recv() => {
                match cmd {
                    Some(DiscoveryControl::TriggerScan) | Some(DiscoveryControl::RefreshAdvertisement) => {
                        if !active.load(Ordering::Relaxed) {
                            continue;
                        }
                        local.write().addresses = neuralink_shared::net::local_lan_addresses();
                        let _ = mdns.unregister(&registered.get_fullname());
                        registered = register_mdns(&mdns, &local.read())?;
                        debug!("mDNS advertisement refreshed");
                    }
                    None => break,
                }
            }
            event = receiver.recv_async() => {
                if !active.load(Ordering::Relaxed) {
                    continue;
                }
                match event {
                    Ok(mdns_sd::ServiceEvent::ServiceResolved(info)) => {
                        if let Some(node) = parse_mdns_service(&info) {
                            if node.device_id == local_id {
                                continue;
                            }
                            if is_foreign_duplicate(&local.read(), &node) {
                                // Same device_id on another host — usually from copying config.toml
                                // between machines. Runtime regenerates local device_id on this event.
                                let _ = tx.send(DiscoveryEvent::DuplicateDeviceId(node.clone()));
                            }
                            let is_new = !nodes.contains_key(&node.device_id);
                            nodes.insert(node.device_id.clone(), node.clone());
                            let evt = if is_new {
                                DiscoveryEvent::NodeFound(node)
                            } else {
                                DiscoveryEvent::NodeUpdated(node)
                            };
                            let _ = tx.send(evt);
                        }
                    }
                    Ok(_) => {}
                    Err(_) => break,
                }
            }
        }
    }
    Ok(())
}

pub fn parse_mdns_service(info: &ServiceInfo) -> Option<NodeInfo> {
    let device_id = info.get_property_val_str("device_id")?;
    let hostname = info.get_property_val_str("hostname").unwrap_or(info.get_fullname()).to_string();
    let nickname =
        info.get_property_val_str("nickname").filter(|s| !s.is_empty()).map(|s| s.to_string());
    let quic_port: u16 = info
        .get_property_val_str("quic_port")
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_QUIC_PORT);

    let os = info.get_property_val_str("os").and_then(parse_os_type).unwrap_or(OSType::Unknown);

    let addresses: Vec<String> = info.get_addresses().iter().map(|a| a.to_string()).collect();

    Some(NodeInfo {
        device_id: DeviceId::from_str(device_id)?,
        hostname,
        nickname,
        os,
        app_version: info.get_property_val_str("version").unwrap_or("unknown").to_string(),
        quic_port,
        addresses,
        capabilities: TransferCapabilities::default(),
        encryption_support: true,
        last_seen: Utc::now(),
    })
}

fn parse_os_type(s: &str) -> Option<OSType> {
    match s {
        "Linux" => Some(OSType::Linux),
        "macOS" => Some(OSType::MacOS),
        "Windows" => Some(OSType::Windows),
        _ => Some(OSType::Unknown),
    }
}

async fn run_multicast(
    local: Arc<RwLock<NodeInfo>>,
    nodes: NodeMap,
    tx: mpsc::UnboundedSender<DiscoveryEvent>,
    shutdown: &mut tokio::sync::watch::Receiver<bool>,
    mut control: mpsc::UnboundedReceiver<DiscoveryControl>,
    active: Arc<AtomicBool>,
) -> neuralink_shared::Result<()> {
    let beacon = MulticastBeacon::bind().await?;
    let mut buf = vec![0u8; 65536];

    let local_id = local.read().device_id.clone();
    let send_beacon = beacon.clone_for_send();
    let recv_beacon = beacon;

    let send_local = local.clone();
    let send_active = active.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(HEARTBEAT_INTERVAL_SECS));
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if !send_active.load(Ordering::Relaxed) {
                        continue;
                    }
                    {
                        let mut l = send_local.write();
                        l.addresses = neuralink_shared::net::local_lan_addresses();
                    }
                    let node = send_local.read().clone();
                    if send_beacon.send(&node).await.is_ok() {
                        debug!("multicast heartbeat sent");
                    }
                }
                cmd = control.recv() => {
                    match cmd {
                        Some(DiscoveryControl::TriggerScan) | Some(DiscoveryControl::RefreshAdvertisement) => {
                            if !send_active.load(Ordering::Relaxed) {
                                continue;
                            }
                            {
                                let mut l = send_local.write();
                                l.addresses = neuralink_shared::net::local_lan_addresses();
                            }
                            let node = send_local.read().clone();
                            if send_beacon.send(&node).await.is_ok() {
                                debug!("multicast scan pulse sent");
                            }
                        }
                        None => break,
                    }
                }
            }
        }
    });

    loop {
        if !active.load(Ordering::Relaxed) {
            tokio::select! {
                _ = shutdown.changed() => {
                    if *shutdown.borrow() { break; }
                }
                _ = tokio::time::sleep(Duration::from_millis(200)) => {}
            }
            continue;
        }

        tokio::select! {
            _ = shutdown.changed() => {
                if *shutdown.borrow() { break; }
            }
            result = recv_beacon.recv(&mut buf) => {
                if let Ok((packet, _addr)) = result {
                    if packet.node.device_id == local_id { continue; }
                    if is_foreign_duplicate(&local.read(), &packet.node) {
                        let _ = tx.send(DiscoveryEvent::DuplicateDeviceId(packet.node.clone()));
                    }
                    let is_new = !nodes.contains_key(&packet.node.device_id);
                    let mut node = packet.node;
                    node.last_seen = Utc::now();
                    nodes.insert(node.device_id.clone(), node.clone());
                    let evt = if is_new {
                        DiscoveryEvent::NodeFound(node)
                    } else {
                        DiscoveryEvent::NodeUpdated(node)
                    };
                    let _ = tx.send(evt);
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_and_resume_toggle_active() {
        let engine = DiscoveryEngine::new(
            DeviceId::new(),
            "test-host".into(),
            None,
            DEFAULT_QUIC_PORT,
        );
        assert!(!engine.is_active());
        engine.resume();
        assert!(engine.is_active());
        engine.pause();
        assert!(!engine.is_active());
    }
}
