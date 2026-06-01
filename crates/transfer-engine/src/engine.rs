use crate::manifest::{build_combined_manifest, build_manifest};
use crate::queue::TransferQueue;
use crate::receiver::TransferReceiver;
use crate::sender::{SenderConfig, TransferSender};
use neuralink_protocol::HelloPayload;
use neuralink_shared::{
    NeuralinkError, NodeInfo, Result, TransferDirection, TransferManifest, TransferProgress,
    TransferStatus,
};
use quinn::Connection;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct TransferEngine {
    pub queue: Arc<TransferQueue>,
    sender: TransferSender,
    pub receiver: TransferReceiver,
    pub max_transfer_bytes: u64,
    pub parallel_streams: usize,
}

impl TransferEngine {
    pub fn new(
        chunk_size: usize,
        compress: bool,
        downloads_base: PathBuf,
        auto_accept: bool,
        max_transfer_bytes: u64,
        parallel_streams: usize,
    ) -> Self {
        let parallel_streams = parallel_streams.clamp(1, neuralink_shared::MAX_PARALLEL_STREAMS);
        Self {
            queue: Arc::new(TransferQueue::new()),
            sender: TransferSender::new(SenderConfig { chunk_size, compress, parallel_streams }),
            receiver: TransferReceiver { downloads_base, auto_accept, decompress: compress },
            max_transfer_bytes,
            parallel_streams,
        }
    }

    pub async fn send_to_peer(
        &self,
        conn: &Connection,
        source: &Path,
        peer: &NodeInfo,
        hello: HelloPayload,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
    ) -> Result<u64> {
        let transfer_id = self.queue.allocate_id();
        let manifest = build_manifest_with_cap(transfer_id, source, self.max_transfer_bytes)?;

        self.send_manifest(conn, transfer_id, source, manifest, peer, hello, on_progress).await
    }

    pub async fn send_paths_to_peer(
        &self,
        conn: &Connection,
        paths: &[PathBuf],
        peer: &NodeInfo,
        hello: HelloPayload,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
    ) -> Result<u64> {
        let transfer_id = self.queue.allocate_id();
        let manifest = build_combined_manifest(transfer_id, paths, self.max_transfer_bytes)?;
        let source = paths.first().map(|p| p.as_path()).unwrap_or(Path::new("."));

        self.send_manifest(conn, transfer_id, source, manifest, peer, hello, on_progress).await
    }

    pub async fn send_manifest(
        &self,
        conn: &Connection,
        transfer_id: u64,
        source: &Path,
        manifest: TransferManifest,
        peer: &NodeInfo,
        hello: HelloPayload,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
    ) -> Result<u64> {
        let progress = TransferProgress {
            transfer_id,
            name: manifest.root_name.clone(),
            direction: TransferDirection::Send,
            status: TransferStatus::Active,
            bytes_done: 0,
            bytes_total: manifest.total_bytes,
            speed_bps: 0,
            eta_secs: None,
            peer_name: peer.display_name().to_string(),
        };
        self.queue.add_active(progress);

        let peer_name = peer.display_name().to_string();
        let control = self.queue.control(transfer_id).unwrap_or_default();

        let user_cb: Arc<dyn Fn(TransferProgress) + Send + Sync> = Arc::new(on_progress);
        let queue = self.queue.clone();
        let progress_cb: Arc<dyn Fn(TransferProgress) + Send + Sync> = {
            let user_cb = Arc::clone(&user_cb);
            Arc::new(move |p: TransferProgress| {
                queue.update(p.transfer_id, p.bytes_done, p.speed_bps);
                user_cb(p);
            })
        };

        let checksum = self
            .sender
            .send(conn, transfer_id, source, manifest, peer_name, hello, control, progress_cb)
            .await?;

        self.queue.set_status(transfer_id, TransferStatus::Completed);
        tracing::info!(transfer_id, checksum = %checksum, "transfer complete");
        Ok(transfer_id)
    }

    pub async fn receive_from_peer<F, Fut>(
        &self,
        conn: &Connection,
        peer_name: String,
        local_fingerprint: &str,
        on_peer_hello: impl Fn(HelloPayload) + Send + Sync + 'static,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
        on_offer: F,
    ) -> Result<()>
    where
        F: Fn(&TransferManifest) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = bool> + Send,
    {
        self.receiver
            .handle_incoming(
                conn,
                peer_name,
                local_fingerprint,
                on_peer_hello,
                on_progress,
                on_offer,
            )
            .await
    }

    pub async fn receive_after_hello<F, Fut>(
        &self,
        conn: &Connection,
        peer_name: String,
        send: quinn::SendStream,
        recv: quinn::RecvStream,
        on_progress: impl Fn(TransferProgress) + Send + Sync + 'static,
        on_offer: F,
    ) -> Result<()>
    where
        F: Fn(&TransferManifest) -> Fut + Send + Sync + 'static,
        Fut: std::future::Future<Output = bool> + Send,
    {
        self.receiver
            .handle_after_hello(conn, peer_name, send, recv, on_progress, on_offer, None)
            .await
    }

    pub fn cancel(&self, id: u64) -> bool {
        self.queue.cancel(id)
    }

    pub fn pause(&self, id: u64) -> bool {
        self.queue.pause(id)
    }

    pub fn resume(&self, id: u64) -> bool {
        self.queue.resume(id)
    }

    pub fn active(&self) -> Vec<TransferProgress> {
        self.queue.active_transfers()
    }

    fn matches_query(node: &NodeInfo, q: &str) -> bool {
        node.hostname.to_lowercase().contains(q)
            || node.display_name().to_lowercase().contains(q)
            || node.device_id.to_string().starts_with(q)
            || node.short_id().to_lowercase().starts_with(q)
            || node.addresses.iter().any(|a| a.to_lowercase().contains(q))
    }

    pub fn find_node<'a>(&self, nodes: &'a [NodeInfo], query: &str) -> Option<&'a NodeInfo> {
        let q = query.to_lowercase();
        let matches: Vec<_> = nodes.iter().filter(|n| Self::matches_query(n, &q)).collect();
        if matches.len() == 1 {
            Some(matches[0])
        } else {
            None
        }
    }

    pub fn resolve_peer<'a>(nodes: &'a [NodeInfo], query: &str) -> Result<&'a NodeInfo> {
        let q = query.to_lowercase();
        let matches: Vec<_> = nodes.iter().filter(|n| Self::matches_query(n, &q)).collect();
        match matches.len() {
            0 => Err(NeuralinkError::DeviceNotFound(query.to_string())),
            1 => Ok(matches[0]),
            _ => {
                let candidates = matches
                    .iter()
                    .map(|n| {
                        format!("{} @ {} (id:{})", n.display_name(), n.primary_ip(), n.short_id())
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                Err(NeuralinkError::AmbiguousDevice { query: query.to_string(), candidates })
            }
        }
    }
}

fn build_manifest_with_cap(transfer_id: u64, path: &Path, max: u64) -> Result<TransferManifest> {
    let m = build_manifest(transfer_id, path)?;
    if max > 0 && m.total_bytes > max {
        return Err(NeuralinkError::Transfer(format!(
            "transfer size {} exceeds limit {}",
            m.total_bytes, max
        )));
    }
    Ok(m)
}
