use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Unique device identifier (persistent across sessions).
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DeviceId(pub Uuid);

impl DeviceId {
    pub fn new() -> Self {
        Self(Uuid::new_v4())
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        Uuid::parse_str(s).ok().map(Self)
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl Default for DeviceId {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OSType {
    Linux,
    MacOS,
    Windows,
    Unknown,
}

impl OSType {
    pub fn current() -> Self {
        if cfg!(target_os = "linux") {
            Self::Linux
        } else if cfg!(target_os = "macos") {
            Self::MacOS
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Unknown
        }
    }
}

impl std::fmt::Display for OSType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Linux => write!(f, "Linux"),
            Self::MacOS => write!(f, "macOS"),
            Self::Windows => write!(f, "Windows"),
            Self::Unknown => write!(f, "Unknown"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferCapabilities {
    pub compression: bool,
    pub resumable: bool,
    pub parallel_streams: u8,
    pub max_chunk_size: u32,
}

impl Default for TransferCapabilities {
    fn default() -> Self {
        Self {
            compression: true,
            resumable: true,
            parallel_streams: crate::MAX_PARALLEL_STREAMS as u8,
            max_chunk_size: crate::CHUNK_SIZE_MAX as u32,
        }
    }
}

/// LAN-discoverable node advertisement.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeInfo {
    pub device_id: DeviceId,
    pub hostname: String,
    pub nickname: Option<String>,
    pub os: OSType,
    pub app_version: String,
    pub quic_port: u16,
    pub addresses: Vec<String>,
    pub capabilities: TransferCapabilities,
    pub encryption_support: bool,
    pub last_seen: DateTime<Utc>,
}

impl NodeInfo {
    pub fn display_name(&self) -> &str {
        self.nickname.as_deref().unwrap_or(&self.hostname)
    }

    /// First 8 hex chars of the device UUID for compact disambiguation.
    pub fn short_id(&self) -> String {
        let s = self.device_id.to_string();
        s.chars().take(8).collect()
    }

    /// First non-loopback LAN address, if any.
    pub fn primary_ip(&self) -> &str {
        self.addresses
            .iter()
            .find(|a| !a.starts_with("127.") && a.as_str() != "::1")
            .map(|s| s.as_str())
            .unwrap_or("no-ip")
    }

    /// Human-readable row for device lists: `name │ ip │ id:xxxx │ OS │ QUIC:port`.
    pub fn list_label(&self) -> String {
        format!(
            "{} │ {} │ id:{} │ {} │ QUIC:{}",
            self.display_name(),
            self.primary_ip(),
            self.short_id(),
            self.os,
            self.quic_port
        )
    }

    pub fn is_online(&self) -> bool {
        let elapsed = Utc::now() - self.last_seen;
        elapsed.num_seconds() < crate::NODE_TIMEOUT_SECS as i64
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NodeStatus {
    Online,
    Offline,
    Pairing,
    Transferring,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferDirection {
    Send,
    Receive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferStatus {
    Queued,
    Active,
    Paused,
    Completed,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub transfer_id: u64,
    pub name: String,
    pub direction: TransferDirection,
    pub status: TransferStatus,
    pub bytes_done: u64,
    pub bytes_total: u64,
    pub speed_bps: u64,
    pub eta_secs: Option<u64>,
    pub peer_name: String,
}

impl TransferProgress {
    pub fn percent(&self) -> f64 {
        if self.bytes_total == 0 {
            0.0
        } else {
            (self.bytes_done as f64 / self.bytes_total as f64) * 100.0
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
    Success,
    System,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventLogEntry {
    pub timestamp: DateTime<Utc>,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TrustedDevice {
    pub device_id: DeviceId,
    pub hostname: String,
    pub nickname: Option<String>,
    pub public_key_fingerprint: String,
    pub paired_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PairingMethod {
    Passphrase,
    QrCode,
    Manual,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairingRequest {
    pub requester_id: DeviceId,
    pub requester_hostname: String,
    pub method: PairingMethod,
    pub passphrase_hint: Option<String>,
    pub expires_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkStats {
    pub bytes_sent: u64,
    pub bytes_received: u64,
    pub active_transfers: u32,
    pub completed_transfers: u32,
    pub uptime_secs: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub relative_path: String,
    pub size: u64,
    pub is_dir: bool,
    pub modified: Option<i64>,
    pub permissions: Option<u32>,
    /// Absolute source path on sender (receiver ignores).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_abs: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferManifest {
    pub transfer_id: u64,
    pub root_name: String,
    pub is_directory: bool,
    pub files: Vec<FileEntry>,
    pub total_bytes: u64,
    pub checksum: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkDescriptor {
    pub file_index: u32,
    pub chunk_index: u32,
    pub offset: u64,
    pub size: u32,
    pub checksum: [u8; 32],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemMessage {
    pub text: String,
    pub priority: u8,
}
