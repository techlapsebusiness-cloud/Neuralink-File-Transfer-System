use neuralink_shared::{ChunkDescriptor, FileEntry, TransferManifest};
use serde::{Deserialize, Serialize};

/// Protocol frame types exchanged over QUIC streams.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload")]
pub enum Frame {
    /// Handshake: version + device identity
    Hello(HelloPayload),
    HelloAck(HelloAckPayload),
    /// Pairing challenge/response
    PairRequest(PairRequestPayload),
    PairResponse(PairResponsePayload),
    /// Transfer lifecycle
    TransferOffer(TransferOfferPayload),
    TransferAccept(TransferAcceptPayload),
    TransferReject(TransferRejectPayload),
    Manifest(TransferManifest),
    ChunkData(ChunkDataPayload),
    ChunkAck(ChunkAckPayload),
    TransferComplete(TransferCompletePayload),
    TransferPause,
    TransferResume,
    Heartbeat,
    HeartbeatAck,
    Error(ErrorPayload),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloPayload {
    pub protocol_version: u32,
    pub device_id: String,
    pub hostname: String,
    pub app_version: String,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloAckPayload {
    pub accepted: bool,
    pub fingerprint: String,
    pub message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairRequestPayload {
    pub device_id: String,
    pub hostname: String,
    pub method: String,
    pub passphrase: Option<String>,
    #[serde(default)]
    pub fingerprint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PairResponsePayload {
    pub accepted: bool,
    pub fingerprint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferOfferPayload {
    pub transfer_id: u64,
    pub manifest: TransferManifest,
    pub compressed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferAcceptPayload {
    pub transfer_id: u64,
    pub resume_from: Option<Vec<ChunkDescriptor>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferRejectPayload {
    pub transfer_id: u64,
    pub reason: String,
}

/// Control-frame metadata for a chunk; raw bytes follow on a data stream.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkDataPayload {
    pub descriptor: ChunkDescriptor,
    pub data_len: u64,
    #[serde(default)]
    pub stream_index: u32,
}

impl ChunkDataPayload {
    pub fn new(descriptor: ChunkDescriptor, data_len: u64, stream_index: u32) -> Self {
        Self { descriptor, data_len, stream_index }
    }
}

/// In-memory chunk with raw bytes (not serialized over the JSON control channel).
#[derive(Debug, Clone)]
pub struct ChunkDataBinary {
    pub metadata: ChunkDataPayload,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChunkAckPayload {
    pub file_index: u32,
    pub chunk_index: u32,
    pub success: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferCompletePayload {
    pub transfer_id: u64,
    pub checksum: String,
    pub files: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ErrorPayload {
    pub code: u32,
    pub message: String,
}

/// Re-export stream ID constants from shared for convenience.
pub use neuralink_shared::{
    CONTROL_STREAM_ID as STREAM_CONTROL, DATA_STREAM_ID_BASE as STREAM_DATA_BASE,
};
