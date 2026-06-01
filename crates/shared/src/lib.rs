//! Shared types, constants, and errors for NEURALINK Terminal Transfer.

pub mod error;
pub mod net;
pub mod types;

pub use error::{NeuralinkError, Result};
pub use types::*;

/// Application name and version constants.
pub const APP_NAME: &str = "NEURALINK TERMINAL TRANSFER";
pub const APP_CODENAME: &str = "neuralink-terminal";
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PROTOCOL_VERSION: u32 = 2;
pub const CONTROL_STREAM_ID: u64 = 0;
pub const DATA_STREAM_ID_BASE: u64 = 1;
pub const MDNS_SERVICE_TYPE: &str = "_neuralink._udp.local.";
pub const MULTICAST_ADDR: &str = "239.255.77.88";
pub const MULTICAST_PORT: u16 = 47788;
pub const DEFAULT_QUIC_PORT: u16 = 47789;
pub const CHUNK_SIZE_DEFAULT: usize = 256 * 1024;
pub const CHUNK_SIZE_MIN: usize = 64 * 1024;
pub const CHUNK_SIZE_MAX: usize = 4 * 1024 * 1024;
pub const MAX_PARALLEL_STREAMS: usize = 8;
pub const HEARTBEAT_INTERVAL_SECS: u64 = 5;
pub const NODE_TIMEOUT_SECS: u64 = 15;
