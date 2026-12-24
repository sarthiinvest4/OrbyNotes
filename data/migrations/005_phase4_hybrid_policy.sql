-- OrbyNotes Migration 005: Phase 4 Hybrid Knowledge Policy & External Provenance
-- Internet search remains disabled by default; external knowledge is isolated and tracked.

INSERT OR IGNORE INTO settings (key, value, updated_at)
VALUES ('internet_research_enabled', 'false', datetime('now'));

CREATE TABLE IF NOT EXISTS external_knowledge_imports (
    id TEXT PRIMARY KEY,
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    url TEXT NOT NULL,
    publisher_domain TEXT NOT NULL,
    published_at TEXT NULL,
    accessed_at TEXT NOT NULL,
    query_used TEXT NOT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ext_imports_note_id ON external_knowledge_imports(note_id);
CREATE INDEX IF NOT EXISTS idx_ext_imports_accessed ON external_knowledge_imports(accessed_at DESC);
