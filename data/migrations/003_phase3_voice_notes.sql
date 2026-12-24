-- OrbyNotes Migration 003: Phase 3 Voice Notes & Local Transcription Engine
-- Preserves all Phase 0, Phase 1, and Phase 2 tables and data.

CREATE TABLE IF NOT EXISTS recordings (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    file_path TEXT NOT NULL UNIQUE,
    audio_format TEXT NOT NULL DEFAULT 'wav',
    sample_rate INTEGER NOT NULL DEFAULT 16000,
    channels INTEGER NOT NULL DEFAULT 1,
    duration_ms INTEGER NOT NULL DEFAULT 0,
    file_size INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deleted_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_recordings_updated_at ON recordings(updated_at DESC);
CREATE INDEX IF NOT EXISTS idx_recordings_deleted_at ON recordings(deleted_at);

CREATE TABLE IF NOT EXISTS transcription_jobs (
    id TEXT PRIMARY KEY,
    recording_id TEXT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
    model_name TEXT NOT NULL,
    language TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'queued', -- 'running' | 'completed' | 'cancelled' | 'error'
    error_message TEXT NULL,
    started_at TEXT NOT NULL,
    completed_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_transcription_jobs_rec ON transcription_jobs(recording_id, started_at DESC);

CREATE TABLE IF NOT EXISTS transcript_segments (
    id TEXT PRIMARY KEY,
    recording_id TEXT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
    job_id TEXT NULL REFERENCES transcription_jobs(id) ON DELETE SET NULL,
    start_ms INTEGER NOT NULL,
    end_ms INTEGER NOT NULL,
    original_text TEXT NOT NULL DEFAULT '',
    corrected_text TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'auto',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_transcript_segments_rec ON transcript_segments(recording_id, start_ms ASC);

CREATE TABLE IF NOT EXISTS note_recordings (
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    recording_id TEXT NOT NULL REFERENCES recordings(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (note_id, recording_id)
);

CREATE INDEX IF NOT EXISTS idx_note_recordings_rec ON note_recordings(recording_id);

-- FTS5 index for searching recording titles and original/corrected transcripts
CREATE VIRTUAL TABLE IF NOT EXISTS transcript_fts USING fts5(
    segment_id UNINDEXED,
    recording_id UNINDEXED,
    start_ms UNINDEXED,
    title,
    transcript_text,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS transcript_segments_ai AFTER INSERT ON transcript_segments BEGIN
    INSERT INTO transcript_fts(segment_id, recording_id, start_ms, title, transcript_text)
    VALUES (
        new.id,
        new.recording_id,
        CAST(new.start_ms AS TEXT),
        COALESCE((SELECT r.title FROM recordings r WHERE r.id = new.recording_id AND r.deleted_at IS NULL), ''),
        TRIM(new.original_text || ' ' || CASE WHEN new.corrected_text != new.original_text THEN new.corrected_text ELSE '' END)
    );
END;

CREATE TRIGGER IF NOT EXISTS transcript_segments_ad AFTER DELETE ON transcript_segments BEGIN
    DELETE FROM transcript_fts WHERE segment_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS transcript_segments_au AFTER UPDATE ON transcript_segments BEGIN
    DELETE FROM transcript_fts WHERE segment_id = old.id;
    INSERT INTO transcript_fts(segment_id, recording_id, start_ms, title, transcript_text)
    VALUES (
        new.id,
        new.recording_id,
        CAST(new.start_ms AS TEXT),
        COALESCE((SELECT r.title FROM recordings r WHERE r.id = new.recording_id AND r.deleted_at IS NULL), ''),
        TRIM(new.original_text || ' ' || CASE WHEN new.corrected_text != new.original_text THEN new.corrected_text ELSE '' END)
    );
END;

CREATE TRIGGER IF NOT EXISTS recordings_au_title AFTER UPDATE OF title, deleted_at ON recordings BEGIN
    DELETE FROM transcript_fts WHERE recording_id = old.id;
    INSERT INTO transcript_fts(segment_id, recording_id, start_ms, title, transcript_text)
    SELECT ts.id, ts.recording_id, CAST(ts.start_ms AS TEXT), new.title,
           TRIM(ts.original_text || ' ' || CASE WHEN ts.corrected_text != ts.original_text THEN ts.corrected_text ELSE '' END)
    FROM transcript_segments ts
    WHERE ts.recording_id = new.id AND new.deleted_at IS NULL;
END;
