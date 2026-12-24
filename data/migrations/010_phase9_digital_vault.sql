-- OrbyNotes Migration 010: Phase 9 AI Document Intelligence & Personal Digital Vault
-- Reuses Phase 2 documents/OCR tables cleanly and preserves all Phase 0-8 data.

CREATE TABLE IF NOT EXISTS vault_folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    parent_id TEXT NULL REFERENCES vault_folders(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS vault_documents (
    id TEXT PRIMARY KEY,
    linked_document_id TEXT NULL REFERENCES documents(id) ON DELETE SET NULL,
    folder_id TEXT NULL REFERENCES vault_folders(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    original_filename TEXT NOT NULL,
    stored_rel_path TEXT NOT NULL,
    mime_ext TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    sha256_hash TEXT NOT NULL,
    category TEXT NOT NULL DEFAULT 'Uncategorized',
    ai_suggested_category TEXT NULL,
    category_approved INTEGER NOT NULL DEFAULT 1,
    description TEXT NOT NULL DEFAULT '',
    plain_text_cache TEXT NOT NULL DEFAULT '',
    is_favorite INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NULL,
    active_version_num INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_vdoc_sha256 ON vault_documents(sha256_hash, deleted_at);
CREATE INDEX IF NOT EXISTS idx_vdoc_cat ON vault_documents(category, deleted_at, is_archived);
CREATE INDEX IF NOT EXISTS idx_vdoc_folder ON vault_documents(folder_id, deleted_at);

CREATE TABLE IF NOT EXISTS vault_tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS vault_document_tags (
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES vault_tags(id) ON DELETE CASCADE,
    PRIMARY KEY (vault_doc_id, tag_id)
);

CREATE TABLE IF NOT EXISTS vault_metadata (
    id TEXT PRIMARY KEY,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    meta_key TEXT NOT NULL,
    meta_value TEXT NOT NULL,
    is_sensitive INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    UNIQUE(vault_doc_id, meta_key)
);

CREATE TABLE IF NOT EXISTS vault_extracted_fields (
    id TEXT PRIMARY KEY,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    field_name TEXT NOT NULL,
    field_value TEXT NOT NULL,
    confidence REAL NULL,
    page_number INTEGER NULL,
    is_sensitive INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'approved', 'corrected', 'rejected')),
    source_excerpt TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_vef_doc ON vault_extracted_fields(vault_doc_id, status);

CREATE TABLE IF NOT EXISTS vault_document_versions (
    id TEXT PRIMARY KEY,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    version_num INTEGER NOT NULL,
    stored_rel_path TEXT NOT NULL,
    sha256_hash TEXT NOT NULL,
    file_size_bytes INTEGER NOT NULL DEFAULT 0,
    extracted_text_snapshot TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(vault_doc_id, version_num)
);

CREATE TABLE IF NOT EXISTS vault_expiry_records (
    id TEXT PRIMARY KEY,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    lifecycle_type TEXT NOT NULL DEFAULT 'expiry' CHECK(lifecycle_type IN (
        'expiry', 'renewal', 'warranty', 'insurance', 'certificate', 'subscription', 'custom'
    )),
    expiry_date TEXT NOT NULL, -- YYYY-MM-DD
    renewal_status TEXT NOT NULL DEFAULT 'active' CHECK(renewal_status IN ('active', 'renewed', 'expired')),
    renewed_at TEXT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_vexp_date ON vault_expiry_records(expiry_date, renewal_status);

CREATE TABLE IF NOT EXISTS vault_reminders (
    id TEXT PRIMARY KEY,
    expiry_id TEXT NOT NULL REFERENCES vault_expiry_records(id) ON DELETE CASCADE,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    days_before INTEGER NOT NULL,
    remind_on_date TEXT NOT NULL, -- YYYY-MM-DD
    status TEXT NOT NULL DEFAULT 'scheduled' CHECK(status IN ('scheduled', 'snoozed', 'dismissed')),
    dedup_key TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS vault_finance_links (
    id TEXT PRIMARY KEY,
    vault_doc_id TEXT NOT NULL REFERENCES vault_documents(id) ON DELETE CASCADE,
    tx_id TEXT NULL REFERENCES finance_transactions(id) ON DELETE CASCADE,
    debt_id TEXT NULL REFERENCES debts(id) ON DELETE CASCADE,
    account_id TEXT NULL REFERENCES finance_accounts(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL
);

-- Privacy-safe audit log (never logs document contents or personal identifiers)
CREATE TABLE IF NOT EXISTS vault_audit_history (
    id TEXT PRIMARY KEY,
    action_type TEXT NOT NULL,
    vault_doc_id TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE VIRTUAL TABLE IF NOT EXISTS vault_docs_fts USING fts5(
    vault_doc_id UNINDEXED,
    title,
    filename,
    category,
    description,
    ocr_and_text,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS vdoc_ai AFTER INSERT ON vault_documents BEGIN
    INSERT INTO vault_docs_fts(vault_doc_id, title, filename, category, description, ocr_and_text)
    VALUES (new.id, new.title, new.original_filename, new.category, new.description, new.plain_text_cache);
END;

CREATE TRIGGER IF NOT EXISTS vdoc_ad AFTER DELETE ON vault_documents BEGIN
    DELETE FROM vault_docs_fts WHERE vault_doc_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS vdoc_au AFTER UPDATE ON vault_documents BEGIN
    DELETE FROM vault_docs_fts WHERE vault_doc_id = old.id;
    INSERT INTO vault_docs_fts(vault_doc_id, title, filename, category, description, ocr_and_text)
    VALUES (new.id, new.title, new.original_filename, new.category, new.description, new.plain_text_cache);
END;
