"""Phase 4 Hybrid Knowledge Policy SQLite Migration 005 & Provenance Isolation Verification."""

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
MIG_004 = (ROOT / "data" / "migrations" / "004_phase4_rag_knowledge.sql").read_text(encoding="utf-8")
MIG_005 = (ROOT / "data" / "migrations" / "005_phase4_hybrid_policy.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p4_hybrid_") as tmp:
        db_path = Path(tmp) / "orbynotes.db"
        conn = sqlite3.connect(db_path)
        try:
            conn.execute("PRAGMA foreign_keys = ON;")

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
            conn.executescript(MIG_003)
            conn.executescript(MIG_004)
            conn.executescript(MIG_005)
            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
                (5, "005_phase4_hybrid_policy"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # 1. Verify internet search disabled by default
            row = conn.execute(
                "SELECT value FROM settings WHERE key = 'internet_research_enabled'"
            ).fetchone()
            assert row is not None and row[0] == "false", f"Expected 'false', got {row}"

            # 2. Seed an existing private note (must never be overwritten by external imports)
            priv_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                (priv_id, "Private Polity Note", "My own Article 21 summary.", "private-polity.md", now_iso(), now_iso()),
            )

            # 3. Simulate explicit user-confirmed import of an external web result
            ext_note_1 = str(uuid.uuid4())
            imp_id_1 = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                (
                    ext_note_1,
                    "[Web] Article 21 — Unverified External Source",
                    "Source URL: https://en.wikipedia.org/wiki/Article_21",
                    f"web-article-21-{ext_note_1[:8]}.md",
                    now_iso(),
                    now_iso(),
                ),
            )
            conn.execute(
                """INSERT INTO external_knowledge_imports
                   (id, note_id, title, url, publisher_domain, published_at, accessed_at, query_used, created_at)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)""",
                (
                    imp_id_1,
                    ext_note_1,
                    "Article 21",
                    "https://en.wikipedia.org/wiki/Article_21",
                    "en.wikipedia.org",
                    "2025-01-01T00:00:00Z",
                    now_iso(),
                    "Article 21 Constitution",
                    now_iso(),
                ),
            )

            # Verify external import did NOT auto-ingest into Private Knowledge Base (`knowledge_sources`)
            ks_count = conn.execute(
                "SELECT COUNT(*) FROM knowledge_sources WHERE source_id = ?",
                (ext_note_1,),
            ).fetchone()[0]
            assert ks_count == 0, "External web import must never auto-enter knowledge_sources"

            # 4. Importing same URL again creates a separate note (no overwrite)
            ext_note_2 = str(uuid.uuid4())
            imp_id_2 = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, ?, ?, ?, ?, ?)",
                (
                    ext_note_2,
                    "[Web] Article 21 (Copy 2)",
                    "Second explicit import.",
                    f"web-article-21-{ext_note_2[:8]}.md",
                    now_iso(),
                    now_iso(),
                ),
            )
            conn.execute(
                """INSERT INTO external_knowledge_imports
                   (id, note_id, title, url, publisher_domain, published_at, accessed_at, query_used, created_at)
                   VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)""",
                (
                    imp_id_2,
                    ext_note_2,
                    "Article 21",
                    "https://en.wikipedia.org/wiki/Article_21",
                    "en.wikipedia.org",
                    None,
                    now_iso(),
                    "Article 21 Constitution",
                    now_iso(),
                ),
            )

            # 5. Delete imported external knowledge without affecting private note
            conn.execute("DELETE FROM notes WHERE id = ?", (ext_note_1,))
            rem_imp = conn.execute("SELECT COUNT(*) FROM external_knowledge_imports").fetchone()[0]
            assert rem_imp == 1, f"Expected 1 remaining external import due to ON DELETE CASCADE, got {rem_imp}"

            priv_check = conn.execute("SELECT content FROM notes WHERE id = ?", (priv_id,)).fetchone()
            assert priv_check is not None and priv_check[0] == "My own Article 21 summary."

            print("PHASE4_HYBRID_POLICY_OK")
            return 0
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
