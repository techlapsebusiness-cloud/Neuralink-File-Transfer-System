use chrono::{DateTime, Utc};
use neuralink_shared::{
    DeviceId, NeuralinkError, Result, TransferDirection, TransferStatus, TrustedDevice,
};
use sqlx::SqlitePool;

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct TransferRecord {
    pub id: i64,
    pub name: String,
    pub direction: String,
    pub status: String,
    pub bytes_total: i64,
    pub bytes_done: i64,
    pub peer_device_id: String,
    pub peer_name: String,
    pub checksum: Option<String>,
    pub started_at: String,
    pub completed_at: Option<String>,
}

pub struct Repository<'a> {
    pool: &'a SqlitePool,
}

impl<'a> Repository<'a> {
    pub fn new(pool: &'a SqlitePool) -> Self {
        Self { pool }
    }

    pub async fn insert_transfer(
        &self,
        name: &str,
        direction: TransferDirection,
        bytes_total: u64,
        peer_device_id: &DeviceId,
        peer_name: &str,
    ) -> Result<i64> {
        let dir = match direction {
            TransferDirection::Send => "send",
            TransferDirection::Receive => "receive",
        };
        let result = sqlx::query(
            r#"
            INSERT INTO transfers (name, direction, status, bytes_total, bytes_done, peer_device_id, peer_name, started_at)
            VALUES (?, ?, 'active', ?, 0, ?, ?, datetime('now'))
            "#,
        )
        .bind(name)
        .bind(dir)
        .bind(bytes_total as i64)
        .bind(peer_device_id.to_string())
        .bind(peer_name)
        .execute(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        Ok(result.last_insert_rowid())
    }

    pub async fn update_progress(&self, id: i64, bytes_done: u64) -> Result<()> {
        sqlx::query("UPDATE transfers SET bytes_done = ? WHERE id = ?")
            .bind(bytes_done as i64)
            .bind(id)
            .execute(self.pool)
            .await
            .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub async fn complete_transfer(
        &self,
        id: i64,
        status: TransferStatus,
        checksum: Option<&str>,
    ) -> Result<()> {
        let status_str = match status {
            TransferStatus::Completed => "completed",
            TransferStatus::Failed => "failed",
            TransferStatus::Cancelled => "cancelled",
            TransferStatus::Paused => "paused",
            _ => "active",
        };
        sqlx::query(
            "UPDATE transfers SET status = ?, bytes_done = bytes_total, checksum = ?, completed_at = datetime('now') WHERE id = ?",
        )
        .bind(status_str)
        .bind(checksum)
        .bind(id)
        .execute(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub async fn list_recent(&self, limit: i64) -> Result<Vec<TransferRecord>> {
        self.list_transfers(limit).await
    }

    pub async fn list_transfers(&self, limit: i64) -> Result<Vec<TransferRecord>> {
        sqlx::query_as::<_, TransferRecord>(
            "SELECT * FROM transfers ORDER BY started_at DESC LIMIT ?",
        )
        .bind(limit)
        .fetch_all(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))
    }

    pub async fn save_chunk_checkpoint(
        &self,
        transfer_id: u64,
        file_index: u32,
        chunk_index: u32,
        checksum: &[u8; 32],
    ) -> Result<()> {
        let checksum_hex = hex::encode(checksum);
        sqlx::query(
            r#"
            INSERT INTO transfer_chunks (transfer_id, file_index, chunk_index, checksum)
            VALUES (?, ?, ?, ?)
            ON CONFLICT(transfer_id, file_index, chunk_index) DO UPDATE SET
                checksum = excluded.checksum,
                completed_at = datetime('now')
            "#,
        )
        .bind(transfer_id.to_string())
        .bind(file_index as i64)
        .bind(chunk_index as i64)
        .bind(checksum_hex)
        .execute(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub async fn load_chunk_checkpoints(
        &self,
        transfer_id: u64,
    ) -> Result<Vec<neuralink_shared::ChunkDescriptor>> {
        let rows: Vec<(i64, i64, String)> = sqlx::query_as(
            "SELECT file_index, chunk_index, checksum FROM transfer_chunks WHERE transfer_id = ?",
        )
        .bind(transfer_id.to_string())
        .fetch_all(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        rows.into_iter()
            .map(|(fi, ci, checksum_hex)| {
                let mut checksum = [0u8; 32];
                let decoded = hex::decode(checksum_hex)
                    .map_err(|e| NeuralinkError::Storage(format!("invalid checksum hex: {}", e)))?;
                if decoded.len() != 32 {
                    return Err(NeuralinkError::Storage("checksum wrong length".into()));
                }
                checksum.copy_from_slice(&decoded);
                Ok(neuralink_shared::ChunkDescriptor {
                    file_index: fi as u32,
                    chunk_index: ci as u32,
                    offset: 0,
                    size: 0,
                    checksum,
                })
            })
            .collect()
    }

    pub async fn clear_chunk_checkpoints(&self, transfer_id: u64) -> Result<()> {
        sqlx::query("DELETE FROM transfer_chunks WHERE transfer_id = ?")
            .bind(transfer_id.to_string())
            .execute(self.pool)
            .await
            .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub async fn save_trusted_device(&self, device: &TrustedDevice) -> Result<()> {
        sqlx::query(
            r#"
            INSERT INTO trusted_devices (device_id, hostname, nickname, public_key_fingerprint, paired_at)
            VALUES (?, ?, ?, ?, ?)
            ON CONFLICT(device_id) DO UPDATE SET
                hostname = excluded.hostname,
                nickname = excluded.nickname,
                public_key_fingerprint = excluded.public_key_fingerprint
            "#,
        )
        .bind(device.device_id.to_string())
        .bind(&device.hostname)
        .bind(&device.nickname)
        .bind(&device.public_key_fingerprint)
        .bind(device.paired_at.to_rfc3339())
        .execute(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(())
    }

    pub async fn list_trusted_devices(&self) -> Result<Vec<TrustedDevice>> {
        let rows: Vec<(String, String, Option<String>, String, String)> = sqlx::query_as(
            "SELECT device_id, hostname, nickname, public_key_fingerprint, paired_at FROM trusted_devices",
        )
        .fetch_all(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        rows.into_iter()
            .map(|(id, hostname, nickname, fp, paired)| {
                let device_id = DeviceId::from_str(&id)
                    .ok_or_else(|| NeuralinkError::Storage("invalid device id".into()))?;
                let paired_at: DateTime<Utc> = paired
                    .parse::<DateTime<Utc>>()
                    .map_err(|e: chrono::ParseError| NeuralinkError::Storage(e.to_string()))?;
                Ok(TrustedDevice {
                    device_id,
                    hostname,
                    nickname,
                    public_key_fingerprint: fp,
                    paired_at,
                })
            })
            .collect()
    }

    pub async fn is_trusted(&self, device_id: &DeviceId) -> Result<bool> {
        let row: Option<(i64,)> =
            sqlx::query_as("SELECT 1 FROM trusted_devices WHERE device_id = ?")
                .bind(device_id.to_string())
                .fetch_optional(self.pool)
                .await
                .map_err(|e| NeuralinkError::Storage(e.to_string()))?;
        Ok(row.is_some())
    }

    pub async fn network_stats(&self) -> Result<(u64, u64, u32, u32)> {
        let sent: (i64,) = sqlx::query_as(
            "SELECT COALESCE(SUM(bytes_done), 0) FROM transfers WHERE direction = 'send' AND status = 'completed'",
        )
        .fetch_one(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        let received: (i64,) = sqlx::query_as(
            "SELECT COALESCE(SUM(bytes_done), 0) FROM transfers WHERE direction = 'receive' AND status = 'completed'",
        )
        .fetch_one(self.pool)
        .await
        .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        let active: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM transfers WHERE status = 'active'")
                .fetch_one(self.pool)
                .await
                .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        let completed: (i64,) =
            sqlx::query_as("SELECT COUNT(*) FROM transfers WHERE status = 'completed'")
                .fetch_one(self.pool)
                .await
                .map_err(|e| NeuralinkError::Storage(e.to_string()))?;

        Ok((
            sent.0.max(0) as u64,
            received.0.max(0) as u64,
            active.0.max(0) as u32,
            completed.0.max(0) as u32,
        ))
    }
}
