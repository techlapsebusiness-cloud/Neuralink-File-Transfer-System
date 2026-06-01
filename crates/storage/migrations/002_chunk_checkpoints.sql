//! Chunk checkpoint persistence for resumable transfers.

CREATE TABLE IF NOT EXISTS transfer_chunks (
    transfer_id TEXT NOT NULL,
    file_index  INTEGER NOT NULL,
    chunk_index INTEGER NOT NULL,
    checksum    TEXT NOT NULL,
    completed_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (transfer_id, file_index, chunk_index)
);
CREATE INDEX IF NOT EXISTS idx_chunks_transfer ON transfer_chunks(transfer_id);
