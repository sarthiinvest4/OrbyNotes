-- OrbyNotes Migration 002: Phase 2 Document Scanner & OCR Engine
-- Preserves all Phase 0 and Phase 1 tables and user notes.

CREATE TABLE IF NOT EXISTS documents (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    original_file_path TEXT NOT NULL,
    document_type TEXT NOT NULL, -- 'image' | 'pdf' | 'camera'
    page_count INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_documents_updated_at ON documents(updated_at DESC);

CREATE TABLE IF NOT EXISTS document_pages (
    id TEXT PRIMARY KEY,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_number INTEGER NOT NULL,
    original_image_path TEXT NOT NULL,
    processed_image_path TEXT NULL,
    thumbnail_path TEXT NULL,
    rotation INTEGER NOT NULL DEFAULT 0,
    enhancement_mode TEXT NOT NULL DEFAULT 'original',
    crop_json TEXT NULL,
    width INTEGER NOT NULL DEFAULT 0,
    height INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_document_pages_doc_id ON document_pages(document_id, page_number);

CREATE TABLE IF NOT EXISTS ocr_results (
    id TEXT PRIMARY KEY,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    page_id TEXT NOT NULL UNIQUE REFERENCES document_pages(id) ON DELETE CASCADE,
    extracted_text TEXT NOT NULL DEFAULT '',
    corrected_text TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'eng+hin',
    confidence REAL NULL,
    processing_status TEXT NOT NULL DEFAULT 'pending', -- 'pending' | 'completed' | 'pdf_text' | 'empty' | 'error'
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_ocr_results_doc_id ON ocr_results(document_id);

CREATE TABLE IF NOT EXISTS note_documents (
    note_id TEXT NOT NULL REFERENCES notes(id) ON DELETE CASCADE,
    document_id TEXT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    PRIMARY KEY (note_id, document_id)
);

CREATE INDEX IF NOT EXISTS idx_note_documents_doc_id ON note_documents(document_id);

-- Dedicated FTS5 index for OCR / extracted document text (kept separate from manual note content)
CREATE VIRTUAL TABLE IF NOT EXISTS ocr_fts USING fts5(
    page_id UNINDEXED,
    document_id UNINDEXED,
    title,
    ocr_text,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS ocr_results_ai AFTER INSERT ON ocr_results BEGIN
    INSERT INTO ocr_fts(page_id, document_id, title, ocr_text)
    VALUES (
        new.page_id,
        new.document_id,
        COALESCE((SELECT d.title FROM documents d WHERE d.id = new.document_id), ''),
        CASE WHEN TRIM(new.corrected_text) != '' THEN new.corrected_text ELSE new.extracted_text END
    );
END;

CREATE TRIGGER IF NOT EXISTS ocr_results_ad AFTER DELETE ON ocr_results BEGIN
    DELETE FROM ocr_fts WHERE page_id = old.page_id;
END;

CREATE TRIGGER IF NOT EXISTS ocr_results_au AFTER UPDATE ON ocr_results BEGIN
    DELETE FROM ocr_fts WHERE page_id = old.page_id;
    INSERT INTO ocr_fts(page_id, document_id, title, ocr_text)
    VALUES (
        new.page_id,
        new.document_id,
        COALESCE((SELECT d.title FROM documents d WHERE d.id = new.document_id), ''),
        CASE WHEN TRIM(new.corrected_text) != '' THEN new.corrected_text ELSE new.extracted_text END
    );
END;
