use crate::messages::Frame;
use bytes::{Buf, Bytes, BytesMut};
use neuralink_shared::{NeuralinkError, Result};

const MAX_FRAME_SIZE: usize = 16 * 1024 * 1024;

/// Encode a frame: [4-byte BE length][JSON payload]
pub fn encode_frame(frame: &Frame) -> Result<Vec<u8>> {
    let payload = serde_json::to_vec(frame)?;
    if payload.len() > MAX_FRAME_SIZE {
        return Err(NeuralinkError::Protocol("frame too large".into()));
    }
    let mut buf = Vec::with_capacity(4 + payload.len());
    buf.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    buf.extend_from_slice(&payload);
    Ok(buf)
}

/// Decode a frame from buffer; returns (frame, bytes_consumed).
pub fn decode_frame(buf: &[u8]) -> Result<Option<(Frame, usize)>> {
    if buf.len() < 4 {
        return Ok(None);
    }
    let len = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]) as usize;
    if len > MAX_FRAME_SIZE {
        return Err(NeuralinkError::Protocol("frame length exceeds maximum".into()));
    }
    if buf.len() < 4 + len {
        return Ok(None);
    }
    let frame: Frame = serde_json::from_slice(&buf[4..4 + len])?;
    Ok(Some((frame, 4 + len)))
}

/// Encode raw chunk bytes: [8-byte BE length][payload]
pub fn encode_binary_chunk(data: &[u8]) -> Bytes {
    let mut buf = BytesMut::with_capacity(8 + data.len());
    buf.extend_from_slice(&(data.len() as u64).to_be_bytes());
    buf.extend_from_slice(data);
    buf.freeze()
}

/// Try to decode one binary chunk from a buffer; returns payload and bytes consumed.
pub fn decode_binary_chunk(buf: &mut BytesMut) -> Option<Bytes> {
    if buf.len() < 8 {
        return None;
    }
    let len = u64::from_be_bytes([buf[0], buf[1], buf[2], buf[3], buf[4], buf[5], buf[6], buf[7]])
        as usize;
    if buf.len() < 8 + len {
        return None;
    }
    buf.advance(8);
    Some(buf.split_to(len).freeze())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::messages::{ChunkDataPayload, Frame, HelloPayload};
    use neuralink_shared::ChunkDescriptor;

    #[test]
    fn roundtrip_hello() {
        let frame = Frame::Hello(HelloPayload {
            protocol_version: 2,
            device_id: "test".into(),
            hostname: "host".into(),
            app_version: "0.1.0".into(),
            fingerprint: "abc".into(),
        });
        let encoded = encode_frame(&frame).unwrap();
        let (decoded, consumed) = decode_frame(&encoded).unwrap().unwrap();
        assert_eq!(consumed, encoded.len());
        match decoded {
            Frame::Hello(h) => assert_eq!(h.hostname, "host"),
            _ => panic!("wrong frame type"),
        }
    }

    #[test]
    fn roundtrip_chunk_data_metadata() {
        let frame = Frame::ChunkData(ChunkDataPayload {
            descriptor: ChunkDescriptor {
                file_index: 0,
                chunk_index: 1,
                offset: 256,
                size: 1024,
                checksum: [0u8; 32],
            },
            data_len: 1024,
            stream_index: 0,
        });
        let encoded = encode_frame(&frame).unwrap();
        let (decoded, _) = decode_frame(&encoded).unwrap().unwrap();
        match decoded {
            Frame::ChunkData(c) => {
                assert_eq!(c.data_len, 1024);
                assert_eq!(c.descriptor.chunk_index, 1);
            }
            _ => panic!("wrong frame type"),
        }
    }

    #[test]
    fn binary_chunk_roundtrip() {
        let data = b"hello binary chunk payload";
        let encoded = encode_binary_chunk(data);
        let mut buf = BytesMut::from(encoded.as_ref());
        let decoded = decode_binary_chunk(&mut buf).unwrap();
        assert_eq!(decoded.as_ref(), data);
        assert!(buf.is_empty());
    }
}
