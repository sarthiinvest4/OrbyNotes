-- OrbyNotes Migration 004: Phase 4 Local AI & RAG Knowledge Engine
-- Preserves all Phase 0, Phase 1, Phase 2, and Phase 3 tables and data.

CREATE TABLE IF NOT EXISTS knowledge_sources (
    id TEXT PRIMARY KEY,
    source_type TEXT NOT NULL, -- 'note' | 'pdf' | 'ocr' | 'voice'
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    content_hash TEXT NOT NULL,
    indexing_status TEXT NOT NULL DEFAULT 'pending', -- 'pending' | 'indexed' | 'failed' | 'stale'
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(source_type, source_id)
);

CREATE INDEX IF NOT EXISTS idx_ks_type_status ON knowledge_sources(source_type, indexing_status);

CREATE TABLE IF NOT EXISTS knowledge_chunks (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES knowledge_sources(id) ON DELETE CASCADE,
    chunk_index INTEGER NOT NULL,
    content TEXT NOT NULL,
    metadata_json TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(source_id, chunk_index)
);

CREATE INDEX IF NOT EXISTS idx_kc_source_id ON knowledge_chunks(source_id, chunk_index);

CREATE TABLE IF NOT EXISTS embeddings (
    id TEXT PRIMARY KEY,
    chunk_id TEXT NOT NULL UNIQUE REFERENCES knowledge_chunks(id) ON DELETE CASCADE,
    model_name TEXT NOT NULL,
    model_version TEXT NOT NULL,
    dimensions INTEGER NOT NULL,
    embedding_data BLOB NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_emb_model_dim ON embeddings(model_name, dimensions);

CREATE TABLE IF NOT EXISTS conversations (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_conv_updated ON conversations(updated_at DESC);

CREATE TABLE IF NOT EXISTS chat_messages (
    id TEXT PRIMARY KEY,
    conversation_id TEXT NOT NULL REFERENCES conversations(id) ON DELETE CASCADE,
    role TEXT NOT NULL, -- 'user' | 'assistant'
    content TEXT NOT NULL,
    citations_json TEXT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_chat_msg_conv ON chat_messages(conversation_id, created_at ASC);

CREATE TABLE IF NOT EXISTS indexing_jobs (
    id TEXT PRIMARY KEY,
    source_id TEXT NOT NULL REFERENCES knowledge_sources(id) ON DELETE CASCADE,
    status TEXT NOT NULL, -- 'running' | 'completed' | 'failed' | 'paused'
    error_message TEXT NULL,
    started_at TEXT NOT NULL,
    completed_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_idx_jobs_source ON indexing_jobs(source_id, started_at DESC);

-- Unified FTS5 index over all knowledge chunks for Hybrid Search (FTS5 + Vector)
CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
    chunk_id UNINDEXED,
    source_row_id UNINDEXED,
    title,
    content,
    metadata_text,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS knowledge_chunks_ai AFTER INSERT ON knowledge_chunks BEGIN
    INSERT INTO chunks_fts(chunk_id, source_row_id, title, content, metadata_text)
    VALUES (
        new.id,
        new.source_id,
        COALESCE((SELECT ks.title FROM knowledge_sources ks WHERE ks.id = new.source_id), ''),
        new.content,
        new.metadata_json
    );
END;

CREATE TRIGGER IF NOT EXISTS knowledge_chunks_ad AFTER DELETE ON knowledge_chunks BEGIN
    DELETE FROM chunks_fts WHERE chunk_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS knowledge_chunks_au AFTER UPDATE ON knowledge_chunks BEGIN
    DELETE FROM chunks_fts WHERE chunk_id = old.id;
    INSERT INTO chunks_fts(chunk_id, source_row_id, title, content, metadata_text)
    VALUES (
        new.id,
        new.source_id,
        COALESCE((SELECT ks.title FROM knowledge_sources ks WHERE ks.id = new.source_id), ''),
        new.content,
        new.metadata_json
    );
END;
