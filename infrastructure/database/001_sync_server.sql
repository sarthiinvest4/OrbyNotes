-- OrbyNotes Self-Hosted E2EE Sync Server PostgreSQL Schema
-- Stores ZERO plaintext notes, titles, amounts, OCR text, or decryption keys.

CREATE TABLE IF NOT EXISTS sync_accounts (
    account_id TEXT PRIMARY KEY,
    account_label TEXT NOT NULL,
    recovery_envelope_b64 TEXT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS sync_devices (
    device_id TEXT PRIMARY KEY,
    account_id TEXT NOT NULL REFERENCES sync_accounts(account_id) ON DELETE CASCADE,
    device_name TEXT NOT NULL,
    platform TEXT NOT NULL CHECK (platform IN ('windows', 'android', 'linux', 'macos')),
    bearer_token_hash TEXT NOT NULL,
    refresh_token_hash TEXT NOT NULL,
    revoked_at TIMESTAMPTZ NULL,
    last_seen_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_sync_devices_account ON sync_devices(account_id, revoked_at);
CREATE INDEX IF NOT EXISTS idx_sync_devices_token ON sync_devices(bearer_token_hash);

CREATE SEQUENCE IF NOT EXISTS sync_global_seq START 1;

CREATE TABLE IF NOT EXISTS encrypted_changes (
    server_seq BIGINT PRIMARY KEY DEFAULT nextval('sync_global_seq'),
    account_id TEXT NOT NULL REFERENCES sync_accounts(account_id) ON DELETE CASCADE,
    device_id TEXT NOT NULL REFERENCES sync_devices(device_id) ON DELETE CASCADE,
    change_id TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    lamport_clock BIGINT NOT NULL,
    is_tombstone BOOLEAN NOT NULL DEFAULT FALSE,
    nonce_b64 TEXT NOT NULL,
    ciphertext_b64 TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    UNIQUE (account_id, change_id)
);

CREATE INDEX IF NOT EXISTS idx_enc_changes_cursor
    ON encrypted_changes(account_id, server_seq);
CREATE INDEX IF NOT EXISTS idx_enc_changes_entity
    ON encrypted_changes(account_id, entity_type, entity_id);

CREATE TABLE IF NOT EXISTS encrypted_attachment_chunks (
    account_id TEXT NOT NULL REFERENCES sync_accounts(account_id) ON DELETE CASCADE,
    file_sha256 TEXT NOT NULL,
    chunk_index INTEGER NOT NULL,
    total_chunks INTEGER NOT NULL,
    nonce_b64 TEXT NOT NULL,
    ciphertext_b64 TEXT NOT NULL,
    cipher_sha256 TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
    PRIMARY KEY (account_id, file_sha256, chunk_index)
);

-- Privacy-safe security audit log (strictly metadata only: no payloads/titles/PII)
CREATE TABLE IF NOT EXISTS sync_audit_log (
    id BIGSERIAL PRIMARY KEY,
    account_id TEXT NOT NULL,
    device_id TEXT NULL,
    event_type TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);
