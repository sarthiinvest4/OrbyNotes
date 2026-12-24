-- OrbyNotes Migration 011: Local E2EE Sync Queue, Cursor & Conflict Store
-- Preserves 100% offline-first operation. Sync stays disabled until explicitly configured.

CREATE TABLE IF NOT EXISTS sync_config (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    sync_enabled INTEGER NOT NULL DEFAULT 0,
    server_url TEXT NOT NULL DEFAULT '',
    account_id TEXT NOT NULL DEFAULT '',
    device_id TEXT NOT NULL DEFAULT '',
    device_name TEXT NOT NULL DEFAULT 'Windows Desktop',
    kdf_salt_b64 TEXT NOT NULL DEFAULT '',
    wrapped_master_key_b64 TEXT NOT NULL DEFAULT '',
    wrapped_mk_nonce_b64 TEXT NOT NULL DEFAULT '',
    recovery_fingerprint TEXT NOT NULL DEFAULT '',
    last_pulled_seq INTEGER NOT NULL DEFAULT 0,
    lamport_clock INTEGER NOT NULL DEFAULT 0,
    last_sync_at TEXT NULL,
    last_sync_error TEXT NULL,
    updated_at TEXT NOT NULL DEFAULT ''
);

INSERT OR IGNORE INTO sync_config (id, sync_enabled, device_name, last_pulled_seq, lamport_clock)
VALUES (1, 0, 'Windows Desktop', 0, 0);

CREATE TABLE IF NOT EXISTS sync_outbox (
    id TEXT PRIMARY KEY,
    change_id TEXT NOT NULL UNIQUE,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    lamport_clock INTEGER NOT NULL,
    is_tombstone INTEGER NOT NULL DEFAULT 0,
    plaintext_json TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'sent', 'failed')),
    retry_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_sync_outbox_pending ON sync_outbox(status, lamport_clock);

CREATE TABLE IF NOT EXISTS sync_tombstones (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    deleted_at TEXT NOT NULL,
    synced INTEGER NOT NULL DEFAULT 0,
    UNIQUE (entity_type, entity_id)
);

CREATE TABLE IF NOT EXISTS sync_conflicts (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    local_snapshot_json TEXT NOT NULL,
    remote_snapshot_json TEXT NOT NULL,
    remote_device_id TEXT NOT NULL,
    remote_lamport_clock INTEGER NOT NULL,
    resolution_status TEXT NOT NULL DEFAULT 'unresolved'
        CHECK (resolution_status IN ('unresolved', 'kept_local', 'kept_remote', 'kept_both')),
    created_at TEXT NOT NULL,
    resolved_at TEXT NULL
);

CREATE TABLE IF NOT EXISTS sync_attachment_queue (
    id TEXT PRIMARY KEY,
    file_sha256 TEXT NOT NULL,
    local_path TEXT NOT NULL,
    total_chunks INTEGER NOT NULL DEFAULT 1,
    uploaded_chunks INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending', 'uploaded', 'failed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
