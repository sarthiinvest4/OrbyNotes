"""Phase 1 SQLite migration, data-preservation, and 120-note FTS5 benchmark verification."""

from __future__ import annotations

import sqlite3
import tempfile
import time
import uuid
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_SQL = (ROOT / "data" / "schema.sql").read_text(encoding="utf-8")
MIGRATION_001 = (ROOT / "data" / "migrations" / "001_phase1_core_notes.sql").read_text(
    encoding="utf-8"
)


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def apply_phase1_migration(conn: sqlite3.Connection) -> None:
    conn.executescript(MIGRATION_001)
    cols = {r[1] for r in conn.execute("PRAGMA table_info(notes)").fetchall()}
    if "folder_id" not in cols:
        conn.execute("ALTER TABLE notes ADD COLUMN folder_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL")
    if "is_favorite" not in cols:
        conn.execute("ALTER TABLE notes ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0")
    if "is_archived" not in cols:
        conn.execute("ALTER TABLE notes ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0")
    if "word_count" not in cols:
        conn.execute("ALTER TABLE notes ADD COLUMN word_count INTEGER NOT NULL DEFAULT 0")
    conn.execute("INSERT INTO notes_fts(notes_fts) VALUES('rebuild')")
    conn.execute(
        "INSERT OR IGNORE INTO schema_migrations (version, name, applied_at) VALUES (1, '001_phase1_core_notes', ?)",
        (now_iso(),),
    )
    conn.commit()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p1_") as tmp:
        db_path = Path(tmp) / "orbynotes.db"
        conn = sqlite3.connect(db_path)
        conn.execute("PRAGMA foreign_keys = ON;")

        # 1. Seed Phase 0 schema + existing Phase 0 note
        conn.executescript(SCHEMA_SQL)
        p0_id = str(uuid.uuid4())
        conn.execute(
            "INSERT INTO notes (id, title, content, file_path, created_at, updated_at, deleted_at) VALUES (?, ?, ?, ?, ?, ?, NULL)",
            (p0_id, "Phase 0 Seed", "Original Phase 0 content.", "phase0-seed.md", now_iso(), now_iso()),
        )
        conn.commit()

        # 2. Run Phase 1 migration and confirm Phase 0 note survived intact
        apply_phase1_migration(conn)
        row = conn.execute("SELECT title, content, is_favorite, is_archived FROM notes WHERE id = ?", (p0_id,)).fetchone()
        assert row == ("Phase 0 Seed", "Original Phase 0 content.", 0, 0), f"Phase 0 data altered: {row}"
        print("[OK] Migration 001 preserved Phase 0 note intact.")

        # 3. Folders, tags, favorites, archive, trash
        fid = str(uuid.uuid4())
        conn.execute("INSERT INTO folders (id, name, parent_id, created_at, updated_at) VALUES (?, 'UPSC', NULL, ?, ?)", (fid, now_iso(), now_iso()))
        conn.execute("UPDATE notes SET folder_id = ?, is_favorite = 1 WHERE id = ?", (fid, p0_id))
        tid = str(uuid.uuid4())
        conn.execute("INSERT INTO tags (id, name, created_at) VALUES (?, 'polity', ?)", (tid, now_iso()))
        conn.execute("INSERT INTO note_tags (note_id, tag_id) VALUES (?, ?)", (p0_id, tid))
        conn.commit()

        # 4. Seed 120 sample notes and measure FTS5 search latency
        for i in range(120):
            nid = str(uuid.uuid4())
            title = f"Lecture Note {i}"
            body = (
                "Monetary Policy Committee repo rate inflation framework."
                if i == 73
                else f"Offline study material number {i} covering Indian history and science."
            )
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, folder_id, is_favorite, is_archived, word_count, created_at, updated_at, deleted_at) VALUES (?, ?, ?, ?, ?, 0, 0, ?, ?, ?, NULL)",
                (nid, title, body, f"lecture-note-{i}.md", fid if i % 2 == 0 else None, len(body.split()), now_iso(), now_iso()),
            )
        conn.commit()

        t0 = time.perf_counter()
        hits = conn.execute(
            """
            SELECT n.id, n.title, snippet(notes_fts, 1, '<mark>', '</mark>', '...', 16), bm25(notes_fts, 3.0, 1.0)
            FROM notes_fts
            JOIN notes n ON n.rowid = notes_fts.rowid
            WHERE notes_fts MATCH '"Monetary Policy"' AND n.deleted_at IS NULL
            ORDER BY bm25(notes_fts, 3.0, 1.0)
            LIMIT 20
            """
        ).fetchall()
        elapsed_ms = (time.perf_counter() - t0) * 1000.0
        assert len(hits) == 1 and hits[0][1] == "Lecture Note 73", f"Unexpected FTS5 hits: {hits}"
        assert elapsed_ms < 1000.0, f"FTS5 search exceeded 1s: {elapsed_ms:.2f}ms"
        print(f"[OK] 121-note FTS5 exact-phrase search completed in {elapsed_ms:.2f} ms (< 1000 ms target).")

        # Title-only search check
        title_hits = conn.execute(
            "SELECT n.title FROM notes_fts JOIN notes n ON n.rowid = notes_fts.rowid WHERE notes_fts MATCH 'title : \"Lecture Note 73\"'"
        ).fetchall()
        assert len(title_hits) == 1
        print("[OK] Title-only FTS5 query matched cleanly.")

        conn.close()

    print("[PASS] Phase 1 SQLite migration & FTS5 benchmark verification passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
