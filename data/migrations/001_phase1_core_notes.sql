-- OrbyNotes Migration 001: Phase 1 Core Notes Engine
-- Safe, additive migration preserving all Phase 0 notes, settings, and app_metadata.

CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    applied_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS folders (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    parent_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(parent_id, name)
);

CREATE INDEX IF NOT EXISTS idx_folders_parent_id ON folders(parent_id);

CREATE TABLE IF NOT EXISTS tags (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL UNIQUE COLLATE NOCASE,
    created_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS note_tags (
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    tag_id TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (note_id, tag_id)
);

CREATE INDEX IF NOT EXISTS idx_note_tags_tag_id ON note_tags(tag_id);

CREATE TABLE IF NOT EXISTS note_links (
    id TEXT PRIMARY KEY,
    source_note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    target_note_id TEXT NULL REFERENCES notes(id) ON DELETE SET NULL,
    target_title TEXT NOT NULL,
    is_broken INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    UNIQUE(source_note_id, target_title)
);

CREATE INDEX IF NOT EXISTS idx_note_links_target_id ON note_links(target_note_id);
CREATE INDEX IF NOT EXISTS idx_note_links_target_title ON note_links(target_title COLLATE NOCASE);

CREATE TABLE IF NOT EXISTS recent_searches (
    id TEXT PRIMARY KEY,
    query TEXT NOT NULL UNIQUE,
    searched_at TEXT NOT NULL
);
