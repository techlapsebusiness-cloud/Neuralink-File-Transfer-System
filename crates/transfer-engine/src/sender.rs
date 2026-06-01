use crate::queue::TransferControl;
use neuralink_network::{
    client_handshake, open_data_stream, send_control_frame, wait_transfer_accept,
    write_binary_chunk, SharedControlSend,
};
use neuralink_protocol::{ChunkDataPayload, Frame, HelloPayload, TransferOfferPayload};
use neuralink_shared::{
    ChunkDescriptor, NeuralinkError, Result, TransferDirection, TransferManifest, TransferProgress,
    TransferStatus,
};
use quinn::Connection;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;
use tokio::fs::File;
use tokio::io::{AsyncReadExt, AsyncSeekExt};
use tokio::sync::Mutex;
use tokio::task::JoinSet;

#[derive(Debug, Clone)]
pub struct SenderConfig {
    pub chunk_size: usize,
    pub compress: bool,
    pub parallel_streams: usize,
}

struct PlannedChunk {
    file_index: usize,
    chunk_index: u32,
    offset: u64,
    read_size: usize,
    file_path: PathBuf,
    stream_index: u32,
}

/// Send files incrementally over QUIC control + binary data streams.
pub struct TransferSender {
    config: SenderConfig,
}

impl TransferSender {
    pub fn new(config: SenderConfig) -> Self {
        Self { config }
    }

    pub async fn send(
        &self,
        conn: &Connection,
        transfer_id: u64,
        source: &Path,
        manifest: TransferManifest,
        peer_name: String,
        hello: HelloPayload,
        control: TransferControl,
        on_progress: Arc<dyn Fn(TransferProgress) + Send + Sync>,
    ) -> Result<String> {
        let (mut send, mut recv) =
            conn.open_bi().await.map_err(|e| NeuralinkError::Transfer(e.to_string()))?;

        client_handshake(&mut send, &mut recv, hello).await?;

        let offer = Frame::TransferOffer(TransferOfferPayload {
            transfer_id,
            manifest: manifest.clone(),
            compressed: self.config.compress,
        });
        send.write_all(&neuralink_protocol::encode_frame(&offer)?)
            .await
            .map_err(|e| NeuralinkError::Transfer(e.to_string()))?;

        let accept = wait_transfer_accept(&mut recv).await?;
        let skip = build_skip_set(accept.resume_from.as_ref());

        let shared_send: SharedControlSend = Arc::new(Mutex::new(send));
        let chunks =
            plan_chunks(source, &manifest, self.config.chunk_size, self.config.parallel_streams);

        let n_streams = self.config.parallel_streams.min(chunks.len().max(1));
        let mut join_set = JoinSet::new();
        let mut buckets: Vec<Vec<PlannedChunk>> = (0..n_streams).map(|_| Vec::new()).collect();
        for chunk in chunks {
            buckets[chunk.stream_index as usize].push(chunk);
        }

        let shared_send_clone = shared_send.clone();
        let compress = self.config.compress;
        let manifest_clone = manifest.clone();
        let peer_name_clone = peer_name.clone();
        let cancel = control.cancel.clone();
        let paused = control.paused.clone();
        let start = Instant::now();
        let bytes_done = Arc::new(std::sync::atomic::AtomicU64::new(0));

        for (stream_idx, bucket) in buckets.into_iter().enumerate() {
            if bucket.is_empty() {
                continue;
            }
            let mut data_send = open_data_stream(conn).await?;
            let shared_send = shared_send_clone.clone();
            let skip = skip.clone();
            let manifest = manifest_clone.clone();
            let peer_name = peer_name_clone.clone();
            let cancel = cancel.clone();
            let paused = paused.clone();
            let bytes_done = bytes_done.clone();
            let on_progress = Arc::clone(&on_progress);
            let stream_index = stream_idx as u32;

            join_set.spawn(async move {
                for planned in bucket {
                    if cancel.is_cancelled() {
                        return Err(NeuralinkError::Transfer("transfer cancelled".into()));
                    }
                    while paused.load(std::sync::atomic::Ordering::Relaxed)
                        && !cancel.is_cancelled()
                    {
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                    if cancel.is_cancelled() {
                        return Err(NeuralinkError::Transfer("transfer cancelled".into()));
                    }

                    let key = (planned.file_index as u32, planned.chunk_index);
                    if skip.contains(&key) {
                        let done = bytes_done.fetch_add(
                            planned.read_size as u64,
                            std::sync::atomic::Ordering::Relaxed,
                        ) + planned.read_size as u64;
                        report_progress(
                            transfer_id,
                            &manifest,
                            &peer_name,
                            done,
                            start,
                            &on_progress,
                        );
                        continue;
                    }

                    let mut f = File::open(&planned.file_path).await.map_err(|e| {
                        NeuralinkError::Transfer(format!(
                            "open {}: {}",
                            planned.file_path.display(),
                            e
                        ))
                    })?;
                    let mut buf = vec![0u8; planned.read_size];
                    f.seek(std::io::SeekFrom::Start(planned.offset))
                        .await
                        .map_err(NeuralinkError::Io)?;
                    f.read_exact(&mut buf).await.map_err(NeuralinkError::Io)?;

                    let data = if compress {
                        zstd::encode_all(&buf[..], 3)
                            .map_err(|e| NeuralinkError::Transfer(e.to_string()))?
                    } else {
                        buf
                    };

                    let checksum = *blake3::hash(&data).as_bytes();
                    let descriptor = ChunkDescriptor {
                        file_index: planned.file_index as u32,
                        chunk_index: planned.chunk_index,
                        offset: planned.offset,
                        size: data.len() as u32,
                        checksum,
                    };
                    let meta = ChunkDataPayload::new(descriptor, data.len() as u64, stream_index);

                    send_control_frame(&shared_send, &Frame::ChunkData(meta)).await?;
                    write_binary_chunk(&mut data_send, &data).await?;

                    let done = bytes_done
                        .fetch_add(planned.read_size as u64, std::sync::atomic::Ordering::Relaxed)
                        + planned.read_size as u64;
                    report_progress(transfer_id, &manifest, &peer_name, done, start, &on_progress);
                }
                Ok::<(), NeuralinkError>(())
            });
        }

        while let Some(result) = join_set.join_next().await {
            result.map_err(|e| NeuralinkError::Transfer(format!("worker panicked: {}", e)))??;
        }

        let mut hasher = blake3::Hasher::new();
        for file in &manifest.files {
            let file_path = if let Some(ref abs) = file.source_abs {
                PathBuf::from(abs)
            } else {
                resolve_path(source, &file.relative_path)
            };
            let data = tokio::fs::read(&file_path).await.map_err(NeuralinkError::Io)?;
            hasher.update(&data);
        }

        let checksum = hex::encode(hasher.finalize().as_bytes());
        let complete = Frame::TransferComplete(neuralink_protocol::TransferCompletePayload {
            transfer_id,
            checksum: checksum.clone(),
            files: manifest.files,
        });
        send_control_frame(&shared_send, &complete).await?;
        {
            let mut guard = shared_send.lock().await;
            guard.finish().map_err(|e| NeuralinkError::Transfer(e.to_string()))?;
        }

        Ok(checksum)
    }
}

fn build_skip_set(resume_from: Option<&Vec<ChunkDescriptor>>) -> HashSet<(u32, u32)> {
    resume_from
        .map(|v| v.iter().map(|d| (d.file_index, d.chunk_index)).collect())
        .unwrap_or_default()
}

fn plan_chunks(
    source: &Path,
    manifest: &TransferManifest,
    chunk_size: usize,
    parallel_streams: usize,
) -> Vec<PlannedChunk> {
    let n = parallel_streams.max(1);
    let mut all = Vec::new();
    for (file_index, file) in manifest.files.iter().enumerate() {
        let file_path = if let Some(ref abs) = file.source_abs {
            PathBuf::from(abs)
        } else {
            resolve_path(source, &file.relative_path)
        };
        let mut chunk_index = 0u32;
        let mut offset = 0u64;
        while offset < file.size {
            let read_size = ((file.size - offset) as usize).min(chunk_size);
            all.push(PlannedChunk {
                file_index,
                chunk_index,
                offset,
                read_size,
                file_path: file_path.clone(),
                stream_index: 0,
            });
            offset += read_size as u64;
            chunk_index += 1;
        }
    }
    for (i, chunk) in all.iter_mut().enumerate() {
        chunk.stream_index = (i % n) as u32;
    }
    all
}

fn report_progress(
    transfer_id: u64,
    manifest: &TransferManifest,
    peer_name: &str,
    bytes_done: u64,
    start: Instant,
    on_progress: &Arc<dyn Fn(TransferProgress) + Send + Sync>,
) {
    let elapsed = start.elapsed().as_secs_f64().max(0.001);
    let speed = (bytes_done as f64 / elapsed) as u64;
    on_progress(TransferProgress {
        transfer_id,
        name: manifest.root_name.clone(),
        direction: TransferDirection::Send,
        status: TransferStatus::Active,
        bytes_done,
        bytes_total: manifest.total_bytes,
        speed_bps: speed,
        eta_secs: if speed > 0 {
            Some((manifest.total_bytes.saturating_sub(bytes_done)) / speed)
        } else {
            None
        },
        peer_name: peer_name.to_string(),
    });
}

fn resolve_path(source: &Path, relative: &str) -> PathBuf {
    if source.is_file() {
        source.to_path_buf()
    } else {
        source.join(relative)
    }
}
