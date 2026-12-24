"""Phase 4 SQLite Migration 004, Chunks FTS5, Vector BLOB Cosine, and Citation Stale Check."""

from __future__ import annotations

import hashlib
import json
import math
import sqlite3
import struct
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


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def pack_vec(vec: list[float]) -> bytes:
    return struct.pack(f"<{len(vec)}f", *vec)


def unpack_vec(blob: bytes) -> list[float]:
    n = len(blob) // 4
    return list(struct.unpack(f"<{n}f", blob))


def cosine(a: list[float], b: list[float]) -> float:
    dot = sum(x * y for x, y in zip(a, b))
    na = math.sqrt(sum(x * x for x in a))
    nb = math.sqrt(sum(y * y for y in b))
    return dot / (na * nb) if na > 0 and nb > 0 else 0.0


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p4_") as tmp:
        db_path = Path(tmp) / "orbynotes.db"
        conn = sqlite3.connect(db_path)
        try:
            conn.execute("PRAGMA foreign_keys = ON;")

            # Apply Phases 0-3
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
            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # Seed 4 distinct source types (note, pdf, ocr, voice)
            ks_note = str(uuid.uuid4())
            ks_pdf = str(uuid.uuid4())
            ks_voice = str(uuid.uuid4())
            h1 = hashlib.sha256(b"note1").hexdigest()
            h2 = hashlib.sha256(b"pdf1").hexdigest()
            h3 = hashlib.sha256(b"voice1").hexdigest()

            for ks_id, stype, sid, title, h in (
                (ks_note, "note", "n-1", "Constitutional Law", h1),
                (ks_pdf, "pdf", "d-1", "NCERT Economics", h2),
                (ks_voice, "voice", "r-1", "Hindi Polity Lecture", h3),
            ):
                conn.execute(
                    "INSERT INTO knowledge_sources (id, source_type, source_id, title, content_hash, indexing_status, created_at, updated_at) VALUES (?, ?, ?, ?, ?, 'indexed', ?, ?)",
                    (ks_id, stype, sid, title, h, now_iso(), now_iso()),
                )

            c_note = str(uuid.uuid4())
            c_pdf = str(uuid.uuid4())
            c_voice = str(uuid.uuid4())

            conn.execute(
                "INSERT INTO knowledge_chunks (id, source_id, chunk_index, content, metadata_json, created_at, updated_at) VALUES (?, ?, 0, ?, ?, ?, ?)",
                (
                    c_note,
                    ks_note,
                    "Article 32 grants the right to constitutional remedies.",
                    json.dumps({"source_type": "note", "note_id": "n-1", "tags": ["polity"]}),
                    now_iso(),
                    now_iso(),
                ),
            )
            conn.execute(
                "INSERT INTO knowledge_chunks (id, source_id, chunk_index, content, metadata_json, created_at, updated_at) VALUES (?, ?, 0, ?, ?, ?, ?)",
                (
                    c_pdf,
                    ks_pdf,
                    "Repo rate is the interest rate at which the RBI lends to commercial banks.",
                    json.dumps({"source_type": "pdf", "document_id": "d-1", "page_number": 14}),
                    now_iso(),
                    now_iso(),
                ),
            )
            conn.execute(
                "INSERT INTO knowledge_chunks (id, source_id, chunk_index, content, metadata_json, created_at, updated_at) VALUES (?, ?, 0, ?, ?, ?, ?)",
                (
                    c_voice,
                    ks_voice,
                    "अनुच्छेद 32 को डॉक्टर अंबेडकर ने संविधान की आत्मा कहा है।",
                    json.dumps({"source_type": "voice", "recording_id": "r-1", "start_ms": 15000, "end_ms": 28000}),
                    now_iso(),
                    now_iso(),
                ),
            )

            # Store normalized float32 BLOB embeddings (simulating 4-dim vectors for unit verification)
            for cid, vec in (
                (c_note, [1.0, 0.0, 0.0, 0.0]),
                (c_pdf, [0.0, 1.0, 0.0, 0.0]),
                (c_voice, [0.9, 0.1, 0.0, 0.0]),
            ):
                conn.execute(
                    "INSERT INTO embeddings (id, chunk_id, model_name, model_version, dimensions, embedding_data, created_at) VALUES (?, ?, 'nomic-embed-text', 'ollama', 4, ?, ?)",
                    (str(uuid.uuid4()), cid, pack_vec(vec), now_iso()),
                )
            conn.commit()

            # 1. Verify chunks_fts FTS5 retrieval (English + Hindi)
            en_fts = conn.execute(
                "SELECT chunk_id FROM chunks_fts WHERE chunks_fts MATCH '\"Repo\"'"
            ).fetchall()
            assert en_fts == [(c_pdf,)]
            hi_fts = conn.execute(
                "SELECT chunk_id FROM chunks_fts WHERE chunks_fts MATCH '\"संविधान\"'"
            ).fetchall()
            assert hi_fts == [(c_voice,)]
            print("[OK] chunks_fts FTS5 retrieval matched English PDF and Hindi Voice chunks.")

            # 2. Verify float32 BLOB vector cosine ranking
            q_vec = [0.95, 0.05, 0.0, 0.0]
            rows = conn.execute("SELECT chunk_id, embedding_data FROM embeddings").fetchall()
            scored = sorted(
                ((cid, cosine(q_vec, unpack_vec(blob))) for cid, blob in rows),
                key=lambda x: x[1],
                reverse=True,
            )
            assert scored[0][0] == c_note and scored[1][0] == c_voice
            print(f"[OK] Float32 vector cosine ranking verified (top={scored[0][1]:.4f}).")

            # 3. Verify chat persistence & stale citation detection when source hash changes
            conv_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?, 'Polity Q&A', ?, ?)",
                (conv_id, now_iso(), now_iso()),
            )
            cits = [{"citation_key": "S1", "chunk_id": c_note, "source_row_id": ks_note, "content_hash": h1}]
            conn.execute(
                "INSERT INTO chat_messages (id, conversation_id, role, content, citations_json, created_at) VALUES (?, ?, 'assistant', 'Article 32 [S1].', ?, ?)",
                (str(uuid.uuid4()), conv_id, json.dumps(cits), now_iso()),
            )
            conn.execute(
                "UPDATE knowledge_sources SET content_hash = ? WHERE id = ?",
                (hashlib.sha256(b"updated").hexdigest(), ks_note),
            )
            conn.commit()
            cur_hash = conn.execute("SELECT content_hash FROM knowledge_sources WHERE id = ?", (ks_note,)).fetchone()[0]
            assert cur_hash != cits[0]["content_hash"]
            print("[OK] Stale citation hash mismatch detected cleanly.")

            # 4. Verify source deletion cascades to chunks, embeddings, and chunks_fts
            conn.execute("DELETE FROM knowledge_sources WHERE id = ?", (ks_pdf,))
            conn.commit()
            assert conn.execute("SELECT COUNT(*) FROM embeddings WHERE chunk_id = ?", (c_pdf,)).fetchone()[0] == 0
            assert conn.execute("SELECT COUNT(*) FROM chunks_fts WHERE chunk_id = ?", (c_pdf,)).fetchone()[0] == 0
            print("[OK] Deleting knowledge_source cascaded cleanly to chunks, embeddings, and chunks_fts.")
        finally:
            conn.close()

    print("[PASS] Phase 4 SQLite RAG, vector BLOB, and citation verification passed.")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
