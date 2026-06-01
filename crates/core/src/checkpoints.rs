//! SQLite-backed chunk checkpoint store for resumable transfers.

use async_trait::async_trait;
use neuralink_shared::{ChunkDescriptor, Result};
use neuralink_storage::repository::Repository;
use neuralink_transfer_engine::receiver::ChunkCheckpointStore;
use sqlx::SqlitePool;
use std::sync::Arc;

pub struct RepoCheckpointStore {
    pool: SqlitePool,
}

impl RepoCheckpointStore {
    pub fn new(pool: SqlitePool) -> Arc<Self> {
        Arc::new(Self { pool })
    }
}

#[async_trait]
impl ChunkCheckpointStore for RepoCheckpointStore {
    async fn load_checkpoints(&self, transfer_id: u64) -> Result<Vec<ChunkDescriptor>> {
        Repository::new(&self.pool).load_chunk_checkpoints(transfer_id).await
    }

    async fn save_checkpoint(&self, transfer_id: u64, desc: &ChunkDescriptor) -> Result<()> {
        Repository::new(&self.pool)
            .save_chunk_checkpoint(transfer_id, desc.file_index, desc.chunk_index, &desc.checksum)
            .await
    }

    async fn clear_checkpoints(&self, transfer_id: u64) -> Result<()> {
        Repository::new(&self.pool).clear_chunk_checkpoints(transfer_id).await
    }
}
