use bytes::BytesMut;
use neuralink_protocol::{
    decode_binary_chunk, decode_frame, encode_binary_chunk, encode_frame, Frame,
};
use neuralink_shared::{NeuralinkError, Result};
use quinn::{Connection, RecvStream, SendStream};
use std::collections::VecDeque;
use std::sync::Arc;
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;

/// Buffered control stream reader/writer.
pub struct ControlStream {
    send: SendStream,
    recv_buf: Vec<u8>,
    pending: VecDeque<Frame>,
}

impl ControlStream {
    pub fn new(send: SendStream, _recv: RecvStream) -> Self {
        Self { send, recv_buf: Vec::new(), pending: VecDeque::new() }
    }

    pub async fn send_frame(&mut self, frame: &Frame) -> Result<()> {
        let data = encode_frame(frame)?;
        self.send.write_all(&data).await.map_err(|e| NeuralinkError::Network(e.to_string()))?;
        Ok(())
    }

    pub async fn recv_frame(&mut self, recv: &mut RecvStream) -> Result<Frame> {
        loop {
            if let Some(frame) = self.pending.pop_front() {
                return Ok(frame);
            }
            if let Some((frame, consumed)) = decode_frame(&self.recv_buf)? {
                self.recv_buf.drain(..consumed);
                return Ok(frame);
            }
            let mut chunk = vec![0u8; 8192];
            let n = recv
                .read(&mut chunk)
                .await
                .map_err(|e| NeuralinkError::Network(e.to_string()))?
                .ok_or_else(|| NeuralinkError::Network("stream closed".into()))?;
            if n == 0 {
                return Err(NeuralinkError::Network("stream closed".into()));
            }
            self.recv_buf.extend_from_slice(&chunk[..n]);
        }
    }
}

/// Thread-safe control stream for parallel send workers.
pub type SharedControlSend = Arc<Mutex<SendStream>>;

pub async fn send_control_frame(send: &SharedControlSend, frame: &Frame) -> Result<()> {
    let data = encode_frame(frame)?;
    let mut guard = send.lock().await;
    guard.write_all(&data).await.map_err(|e| NeuralinkError::Network(e.to_string()))?;
    Ok(())
}

/// Open a unidirectional data stream for chunk payloads (sender side).
pub async fn open_data_stream(conn: &Connection) -> Result<SendStream> {
    conn.open_uni().await.map_err(|e| NeuralinkError::Network(e.to_string()))
}

/// Accept an incoming unidirectional data stream (receiver side).
pub async fn accept_data_stream(conn: &Connection) -> Result<RecvStream> {
    conn.accept_uni().await.map_err(|e| NeuralinkError::Network(e.to_string()))
}

/// Write length-prefixed raw chunk bytes on a data stream.
pub async fn write_binary_chunk(send: &mut SendStream, data: &[u8]) -> Result<()> {
    let encoded = encode_binary_chunk(data);
    send.write_all(&encoded).await.map_err(|e| NeuralinkError::Network(e.to_string()))?;
    Ok(())
}

/// Read exactly `expected_len` bytes from a data stream (after length prefix validation).
pub async fn read_binary_chunk(recv: &mut RecvStream, expected_len: u64) -> Result<Vec<u8>> {
    let mut buf = BytesMut::new();
    let mut tmp = [0u8; 65536];
    loop {
        if let Some(data) = decode_binary_chunk(&mut buf) {
            if data.len() as u64 != expected_len {
                return Err(NeuralinkError::Protocol(format!(
                    "chunk length mismatch: expected {}, got {}",
                    expected_len,
                    data.len()
                )));
            }
            return Ok(data.to_vec());
        }
        let n = recv
            .read(&mut tmp)
            .await
            .map_err(|e| NeuralinkError::Network(e.to_string()))?
            .ok_or_else(|| NeuralinkError::Network("data stream closed".into()))?;
        if n == 0 {
            return Err(NeuralinkError::Network("data stream closed before chunk complete".into()));
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}

/// Read a chunk from a persistent data stream buffer (for parallel streams).
pub async fn read_binary_chunk_from_stream(
    recv: &mut RecvStream,
    buf: &mut BytesMut,
    expected_len: u64,
) -> Result<Vec<u8>> {
    loop {
        if let Some(data) = decode_binary_chunk(buf) {
            if data.len() as u64 != expected_len {
                return Err(NeuralinkError::Protocol(format!(
                    "chunk length mismatch: expected {}, got {}",
                    expected_len,
                    data.len()
                )));
            }
            return Ok(data.to_vec());
        }
        let mut tmp = [0u8; 65536];
        let n = recv
            .read(&mut tmp)
            .await
            .map_err(|e| NeuralinkError::Network(e.to_string()))?
            .ok_or_else(|| NeuralinkError::Network("data stream closed".into()))?;
        if n == 0 {
            return Err(NeuralinkError::Network("data stream closed before chunk complete".into()));
        }
        buf.extend_from_slice(&tmp[..n]);
    }
}
