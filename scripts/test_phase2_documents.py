"""Phase 2 SQLite Migration 002 & OCR FTS5 search verification."""

from __future__ import annotations

import sqlite3
import tempfile
import uuid
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_SQL = (ROOT / "data" / "schema.sql").read_text(encoding="utf-8")
MIG_001 = (ROOT / "data" / "migrations" / "001_phase1_core_notes.sql").read_text(encoding="utf-8")
MIG_002 = (ROOT / "data" / "migrations" / "002_phase2_documents_ocr.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p2_") as tmp:
        db_path = Path(tmp) / "orbynotes.db"
        conn = sqlite3.connect(db_path)
        try:
            conn.execute("PRAGMA foreign_keys = ON;")

            # Apply Phase 0 + Phase 1 first
            conn.executescript(SCHEMA_SQL)
            conn.executescript(MIG_001)
            for stmt in (
                "ALTER TABLE notes ADD COLUMN folder_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL",
                "ALTER TABLE notes ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0",
                "ALTER TABLE notes ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0",
                "ALTER TABLE notes ADD COLUMN word_count INTEGER NOT NULL DEFAULT 0",
            ):
                conn.execute(stmt)
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '001_phase1_core_notes', ?)",
                (now_iso(),),
            )

            note_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, 'Manual Study Note', 'Manual content only.', 'manual.md', ?, ?)",
                (note_id, now_iso(), now_iso()),
            )

            # Apply Phase 2 Migration 002
            conn.executescript(MIG_002)
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (2, '002_phase2_documents_ocr', ?)",
                (now_iso(),),
            )
            conn.commit()

            # Verify Phase 0/1 note preserved
            n_row = conn.execute("SELECT title FROM notes WHERE id = ?", (note_id,)).fetchone()
            assert n_row == ("Manual Study Note",)
            print("[OK] Migration 002 preserved existing notes intact.")

            # Insert multipage scanned document + OCR results + note link
            doc_id = str(uuid.uuid4())
            p1_id = str(uuid.uuid4())
            p2_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO documents (id, title, original_file_path, document_type, page_count, created_at, updated_at) VALUES (?, 'NCERT Polity Scan', 'pdf/ncert.pdf', 'pdf', 2, ?, ?)",
                (doc_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO document_pages (id, document_id, page_number, original_image_path, created_at) VALUES (?, ?, 1, 'originals/p1.png', ?)",
                (p1_id, doc_id, now_iso()),
            )
            conn.execute(
                "INSERT INTO document_pages (id, document_id, page_number, original_image_path, created_at) VALUES (?, ?, 2, 'originals/p2.png', ?)",
                (p2_id, doc_id, now_iso()),
            )
            conn.execute(
                "INSERT INTO ocr_results (id, document_id, page_id, extracted_text, corrected_text, language, confidence, processing_status, created_at, updated_at) VALUES (?, ?, ?, 'Article 21 Protection of life and personal liberty', '', 'eng+hin', 91.4, 'completed', ?, ?)",
                (str(uuid.uuid4()), doc_id, p1_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO ocr_results (id, document_id, page_id, extracted_text, corrected_text, language, confidence, processing_status, created_at, updated_at) VALUES (?, ?, ?, 'अनुच्छेद 21 जीवन और व्यक्तिगत स्वतंत्रता', '', 'eng+hin', 88.0, 'completed', ?, ?)",
                (str(uuid.uuid4()), doc_id, p2_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO note_documents (note_id, document_id, created_at) VALUES (?, ?, ?)",
                (note_id, doc_id, now_iso()),
            )
            conn.commit()

            # Verify OCR text searchable via ocr_fts, separate from manual notes_fts
            ocr_hits = conn.execute(
                "SELECT d.title, snippet(ocr_fts, 3, '<mark>', '</mark>', '...', 12) FROM ocr_fts JOIN documents d ON d.id = ocr_fts.document_id WHERE ocr_fts MATCH '\"liberty\"'"
            ).fetchall()
            assert len(ocr_hits) == 1 and ocr_hits[0][0] == "NCERT Polity Scan"
            manual_hits = conn.execute("SELECT rowid FROM notes_fts WHERE notes_fts MATCH '\"liberty\"'").fetchall()
            assert len(manual_hits) == 0, "OCR text leaked into manual notes_fts!"
            print("[OK] OCR FTS5 search isolated from manual note content.")

            # Verify corrected_text update syncs ocr_fts trigger while preserving extracted_text
            conn.execute(
                "UPDATE ocr_results SET corrected_text = 'Article 21 Constitutional Guarantee', updated_at = ? WHERE page_id = ?",
                (now_iso(), p1_id),
            )
            conn.commit()
            corr_hits = conn.execute("SELECT page_id FROM ocr_fts WHERE ocr_fts MATCH '\"Guarantee\"'").fetchall()
            assert len(corr_hits) == 1
            raw_kept = conn.execute("SELECT extracted_text FROM ocr_results WHERE page_id = ?", (p1_id,)).fetchone()[0]
            assert "personal liberty" in raw_kept
            print("[OK] OCR correction updated ocr_fts while preserving original extracted_text.")
        finally:
            conn.close()

    print("[PASS] Phase 2 SQLite & OCR FTS5 verification passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
