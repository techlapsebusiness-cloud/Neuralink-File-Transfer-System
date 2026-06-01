use async_trait::async_trait;
use bytes::BytesMut;
use neuralink_network::{accept_data_stream, read_binary_chunk_from_stream};
use neuralink_protocol::{
    decode_frame, encode_frame, Frame, HelloPayload, TransferAcceptPayload, TransferOfferPayload,
};
use neuralink_shared::{
    ChunkDescriptor, NeuralinkError, Result, TransferDirection, TransferManifest, TransferProgress,
    TransferStatus,
};
use quinn::{Connection, RecvStream, SendStream};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;
use tokio::fs::{self, File, OpenOptions};
use tokio::io::{AsyncSeekExt, AsyncWriteExt};

/// Optional persistence for resumable transfer checkpoints.
#[async_trait]
pub trait ChunkCheckpointStore: Send + Sync {
    async fn load_checkpoints(&self, transfer_id: u64) -> Result<Vec<ChunkDescriptor>>;
    async fn save_checkpoint(&self, transfer_id: u64, desc: &ChunkDescriptor) -> Result<()>;
    async fn clear_checkpoints(&self, transfer_id: u64) -> Result<()>;
}

/// Incoming transfer handler (server side).
pub struct TransferReceiver {
    pub downloads_base: PathBuf,
    pub auto_accept: bool,
    pub decompress: bool,
}

impl TransferReceiver {
    pub async fn handle_incoming<F, Fut>(
        &self,
        conn: &Connection,
        peer_name: String,
        local_fingerprint: &str,
        on_peer_hello: impl Fn(HelloPayload) + Send + Sync + 'static,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
        on_offer: F,
    ) -> Result<()>
    where
        F: Fn(&TransferManifest) -> Fut + Send + Sync,
        Fut: std::future::Future<Output = bool> + Send,
    {
        let (mut send_stream, mut recv_stream) =
            conn.accept_bi().await.map_err(|e| NeuralinkError::Transfer(e.to_string()))?;

        let peer_hello = neuralink_network::server_handshake(
            &mut send_stream,
            &mut recv_stream,
            local_fingerprint,
        )
        .await?;
        on_peer_hello(peer_hello);

        self.handle_after_hello(
            conn,
            peer_name,
            send_stream,
            recv_stream,
            on_progress,
            on_offer,
            None,
        )
        .await
    }

    pub async fn handle_after_hello<F, Fut>(
        &self,
        conn: &Connection,
        peer_name: String,
        mut send_stream: SendStream,
        mut recv_stream: RecvStream,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
        on_offer: F,
        checkpoints: Option<Arc<dyn ChunkCheckpointStore>>,
    ) -> Result<()>
    where
        F: Fn(&TransferManifest) -> Fut + Send + Sync,
        Fut: std::future::Future<Output = bool> + Send,
    {
        let mut buf = Vec::new();
        let mut tmp = vec![0u8; 65536];
        let mut manifest: Option<TransferManifest> = None;
        let mut dest_root: Option<PathBuf> = None;
        let mut open_files: HashMap<u32, File> = HashMap::new();
        let mut compressed_transfer = false;
        let start = Instant::now();
        let mut bytes_done = 0u64;
        let mut transfer_id = 0u64;
        let mut data_streams: HashMap<u32, (RecvStream, BytesMut)> = HashMap::new();

        loop {
            let n = recv_stream
                .read(&mut tmp)
                .await
                .map_err(|e| NeuralinkError::Transfer(e.to_string()))?;
            let n = match n {
                Some(n) => n,
                None => break,
            };
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&tmp[..n]);

            while let Some((frame, consumed)) = decode_frame(&buf)? {
                buf.drain(..consumed);
                match frame {
                    Frame::TransferOffer(TransferOfferPayload {
                        transfer_id: tid,
                        manifest: m,
                        compressed,
                    }) => {
                        transfer_id = tid;
                        if !on_offer(&m).await {
                            let reject = encode_frame(&Frame::TransferReject(
                                neuralink_protocol::TransferRejectPayload {
                                    transfer_id: tid,
                                    reason: "Transfer rejected by user".into(),
                                },
                            ))?;
                            send_stream
                                .write_all(&reject)
                                .await
                                .map_err(|e| NeuralinkError::Transfer(e.to_string()))?;
                            return Err(NeuralinkError::Transfer("transfer rejected".into()));
                        }

                        let dest = if m.files.len() == 1 && !m.is_directory {
                            self.downloads_base.join(tid.to_string())
                        } else {
                            self.downloads_base.join(tid.to_string()).join(&m.root_name)
                        };
                        fs::create_dir_all(&dest).await.map_err(NeuralinkError::Io)?;

                        let resume_from = if let Some(ref store) = checkpoints {
                            store.load_checkpoints(tid).await.ok()
                        } else {
                            None
                        };

                        let accept = encode_frame(&Frame::TransferAccept(TransferAcceptPayload {
                            transfer_id: tid,
                            resume_from,
                        }))?;
                        send_stream
                            .write_all(&accept)
                            .await
                            .map_err(|e| NeuralinkError::Transfer(e.to_string()))?;

                        on_progress(TransferProgress {
                            transfer_id: tid,
                            name: m.root_name.clone(),
                            direction: TransferDirection::Receive,
                            status: TransferStatus::Active,
                            bytes_done: 0,
                            bytes_total: m.total_bytes,
                            speed_bps: 0,
                            eta_secs: None,
                            peer_name: peer_name.clone(),
                        });

                        compressed_transfer = compressed;
                        manifest = Some(m);
                        dest_root = Some(dest);
                    }
                    Frame::ChunkData(chunk) => {
                        let m = manifest
                            .as_ref()
                            .ok_or_else(|| NeuralinkError::Transfer("no manifest".into()))?;
                        let dest = dest_root
                            .as_ref()
                            .ok_or_else(|| NeuralinkError::Transfer("no dest".into()))?;
                        let fi = chunk.descriptor.file_index as usize;
                        let file = m.files.get(fi).ok_or_else(|| {
                            NeuralinkError::Transfer(format!("bad file index {}", fi))
                        })?;

                        let stream_idx = chunk.stream_index;
                        if !data_streams.contains_key(&stream_idx) {
                            let recv = accept_data_stream(conn).await?;
                            data_streams.insert(stream_idx, (recv, BytesMut::new()));
                        }
                        let (recv, stream_buf) =
                            data_streams.get_mut(&stream_idx).expect("stream just inserted");

                        let mut data =
                            read_binary_chunk_from_stream(recv, stream_buf, chunk.data_len).await?;

                        if compressed_transfer {
                            data = zstd::decode_all(&data[..])
                                .map_err(|e| NeuralinkError::Transfer(e.to_string()))?;
                        }

                        let hash = blake3::hash(&data);
                        if hash.as_bytes() != &chunk.descriptor.checksum {
                            return Err(NeuralinkError::Transfer(format!(
                                "checksum mismatch file {} chunk {}",
                                fi, chunk.descriptor.chunk_index
                            )));
                        }

                        let out_path = dest.join(&file.relative_path);
                        if let Some(parent) = out_path.parent() {
                            fs::create_dir_all(parent).await.map_err(NeuralinkError::Io)?;
                        }

                        let f = if let Some(f) = open_files.get_mut(&chunk.descriptor.file_index) {
                            f
                        } else {
                            let file = OpenOptions::new()
                                .create(true)
                                .write(true)
                                .truncate(false)
                                .open(&out_path)
                                .await
                                .map_err(NeuralinkError::Io)?;
                            open_files.insert(chunk.descriptor.file_index, file);
                            open_files.get_mut(&chunk.descriptor.file_index).expect("just inserted")
                        };

                        f.seek(std::io::SeekFrom::Start(chunk.descriptor.offset))
                            .await
                            .map_err(NeuralinkError::Io)?;
                        f.write_all(&data).await.map_err(NeuralinkError::Io)?;

                        if let Some(ref store) = checkpoints {
                            let _ = store.save_checkpoint(transfer_id, &chunk.descriptor).await;
                        }

                        bytes_done += data.len() as u64;
                        let elapsed = start.elapsed().as_secs_f64().max(0.001);
                        let speed = (bytes_done as f64 / elapsed) as u64;
                        on_progress(TransferProgress {
                            transfer_id: m.transfer_id,
                            name: m.root_name.clone(),
                            direction: TransferDirection::Receive,
                            status: TransferStatus::Active,
                            bytes_done,
                            bytes_total: m.total_bytes,
                            speed_bps: speed,
                            eta_secs: if speed > 0 {
                                Some((m.total_bytes.saturating_sub(bytes_done)) / speed)
                            } else {
                                None
                            },
                            peer_name: peer_name.clone(),
                        });
                    }
                    Frame::TransferComplete(_) => {
                        if let Some(ref store) = checkpoints {
                            let _ = store.clear_checkpoints(transfer_id).await;
                        }
                        if let Some(m) = manifest.as_ref() {
                            on_progress(TransferProgress {
                                transfer_id: m.transfer_id,
                                name: m.root_name.clone(),
                                direction: TransferDirection::Receive,
                                status: TransferStatus::Completed,
                                bytes_done: m.total_bytes,
                                bytes_total: m.total_bytes,
                                speed_bps: 0,
                                eta_secs: Some(0),
                                peer_name: peer_name.clone(),
                            });
                        }
                        break;
                    }
                    Frame::TransferPause => {
                        if let Some(m) = manifest.as_ref() {
                            on_progress(TransferProgress {
                                transfer_id: m.transfer_id,
                                name: m.root_name.clone(),
                                direction: TransferDirection::Receive,
                                status: TransferStatus::Paused,
                                bytes_done,
                                bytes_total: m.total_bytes,
                                speed_bps: 0,
                                eta_secs: None,
                                peer_name: peer_name.clone(),
                            });
                        }
                    }
                    Frame::TransferResume => {
                        if let Some(m) = manifest.as_ref() {
                            on_progress(TransferProgress {
                                transfer_id: m.transfer_id,
                                name: m.root_name.clone(),
                                direction: TransferDirection::Receive,
                                status: TransferStatus::Active,
                                bytes_done,
                                bytes_total: m.total_bytes,
                                speed_bps: 0,
                                eta_secs: None,
                                peer_name: peer_name.clone(),
                            });
                        }
                    }
                    Frame::Error(e) => {
                        return Err(NeuralinkError::Transfer(e.message));
                    }
                    _ => {}
                }
            }
        }

        Ok(())
    }
}
