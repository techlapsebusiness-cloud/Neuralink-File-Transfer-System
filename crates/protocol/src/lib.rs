//! Wire protocol for encrypted QUIC file transfers.

pub mod codec;
pub mod messages;

pub use codec::{decode_binary_chunk, decode_frame, encode_binary_chunk, encode_frame};
pub use messages::*;
