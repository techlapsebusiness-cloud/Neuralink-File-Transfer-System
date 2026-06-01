CREATE TABLE IF NOT EXISTS transfers (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    direction TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued',
    bytes_total INTEGER NOT NULL DEFAULT 0,
    bytes_done INTEGER NOT NULL DEFAULT 0,
    peer_device_id TEXT NOT NULL,
    peer_name TEXT NOT NULL,
    checksum TEXT,
    started_at TEXT NOT NULL,
    completed_at TEXT
);

CREATE INDEX IF NOT EXISTS idx_transfers_status ON transfers(status);
CREATE INDEX IF NOT EXISTS idx_transfers_started ON transfers(started_at);

CREATE TABLE IF NOT EXISTS trusted_devices (
    device_id TEXT PRIMARY KEY,
    hostname TEXT NOT NULL,
    nickname TEXT,
    public_key_fingerprint TEXT NOT NULL,
    paired_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS device_cache (
    device_id TEXT PRIMARY KEY,
    hostname TEXT NOT NULL,
    last_seen TEXT NOT NULL,
    metadata_json TEXT
);

CREATE TABLE IF NOT EXISTS event_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    level TEXT NOT NULL,
    message TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX IF NOT EXISTS idx_event_logs_created ON event_logs(created_at);
