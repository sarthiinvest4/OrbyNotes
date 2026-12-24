"""Phase 3 SQLite Migration 003 & Transcript FTS5 search verification."""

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
MIG_003 = (ROOT / "data" / "migrations" / "003_phase3_voice_notes.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p3_") as tmp:
        db_path = Path(tmp) / "orbynotes.db"
        conn = sqlite3.connect(db_path)
        try:
            conn.execute("PRAGMA foreign_keys = ON;")

            # Apply Phase 0 + 1 + 2
            conn.executescript(SCHEMA_SQL)
            conn.executescript(MIG_001)
            for stmt in (
                "ALTER TABLE notes ADD COLUMN folder_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL",
                "ALTER TABLE notes ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0",
                "ALTER TABLE notes ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0",
                "ALTER TABLE notes ADD COLUMN word_count INTEGER NOT NULL DEFAULT 0",
            ):
                conn.execute(stmt)
            conn.executescript(MIG_002)
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '001_phase1_core_notes', ?)",
                (now_iso(),),
            )
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (2, '002_phase2_documents_ocr', ?)",
                (now_iso(),),
            )

            note_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, 'Existing Study Note', 'Body', 'existing.md', ?, ?)",
                (note_id, now_iso(), now_iso()),
            )

            # Apply Phase 3 Migration 003
            conn.executescript(MIG_003)
            conn.execute(
                "INSERT INTO schema_migrations (version, name, applied_at) VALUES (3, '003_phase3_voice_notes', ?)",
                (now_iso(),),
            )
            conn.commit()

            assert conn.execute("SELECT title FROM notes WHERE id = ?", (note_id,)).fetchone() == ("Existing Study Note",)
            print("[OK] Migration 003 preserved existing Phase 0-2 notes intact.")

            rec_id = str(uuid.uuid4())
            job_id = str(uuid.uuid4())
            seg1_id = str(uuid.uuid4())
            seg2_id = str(uuid.uuid4())

            conn.execute(
                "INSERT INTO recordings (id, title, file_path, audio_format, sample_rate, channels, duration_ms, file_size, created_at, updated_at) VALUES (?, 'Polity Lecture', 'recordings/rec_1.wav', 'wav', 16000, 1, 24000, 768044, ?, ?)",
                (rec_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO transcription_jobs (id, recording_id, model_name, language, status, started_at, completed_at) VALUES (?, ?, 'ggml-tiny.bin', 'auto', 'completed', ?, ?)",
                (job_id, rec_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO transcript_segments (id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at) VALUES (?, ?, ?, 0, 12000, 'Fundamental duties are in Article 51A.', 'Fundamental duties are in Article 51A.', 'en', ?, ?)",
                (seg1_id, rec_id, job_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO transcript_segments (id, recording_id, job_id, start_ms, end_ms, original_text, corrected_text, language, created_at, updated_at) VALUES (?, ?, ?, 12000, 24000, 'मूल कर्तव्य संविधान के भाग 4क में हैं।', 'मूल कर्तव्य संविधान के भाग 4क में हैं।', 'hi', ?, ?)",
                (seg2_id, rec_id, job_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO note_recordings (note_id, recording_id, created_at) VALUES (?, ?, ?)",
                (note_id, rec_id, now_iso()),
            )
            conn.commit()

            # Search English segment & verify start_ms timestamp returned
            en_hits = conn.execute(
                "SELECT r.title, CAST(transcript_fts.start_ms AS INTEGER), snippet(transcript_fts, 4, '<mark>', '</mark>', '...', 12) FROM transcript_fts JOIN recordings r ON r.id = transcript_fts.recording_id WHERE transcript_fts MATCH '\"Article\"'"
            ).fetchall()
            assert len(en_hits) == 1 and en_hits[0][0] == "Polity Lecture" and en_hits[0][1] == 0
            print("[OK] Transcript FTS5 English query returned segment with start_ms=0.")

            # Edit segment 2 and verify both original and corrected text remain searchable
            conn.execute(
                "UPDATE transcript_segments SET corrected_text = 'Swaran Singh Committee recommended fundamental duties.', updated_at = ? WHERE id = ?",
                (now_iso(), seg2_id),
            )
            conn.commit()
            corr_hits = conn.execute(
                "SELECT CAST(start_ms AS INTEGER) FROM transcript_fts WHERE transcript_fts MATCH '\"Swaran\"'"
            ).fetchall()
            assert len(corr_hits) == 1 and corr_hits[0][0] == 12000
            orig_kept = conn.execute("SELECT original_text FROM transcript_segments WHERE id = ?", (seg2_id,)).fetchone()[0]
            assert "मूल कर्तव्य" in orig_kept
            print("[OK] Segment edit updated transcript_fts (start_ms=12000) while preserving original Hindi text.")
        finally:
            conn.close()

    print("[PASS] Phase 3 SQLite & Transcript FTS5 verification passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
