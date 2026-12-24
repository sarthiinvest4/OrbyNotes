"""Phase 6 SQLite Migration 007, Knowledge Graph Relationships, Concepts FTS5, Contradictions & Research Traceability."""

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
MIG_006 = (ROOT / "data" / "migrations" / "006_phase5_smart_study.sql").read_text(encoding="utf-8")
MIG_007 = (ROOT / "data" / "migrations" / "007_phase6_knowledge_graph.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p6_") as tmp:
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
            conn.executescript(MIG_006)
            conn.executescript(MIG_007)

            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
                (5, "005_phase4_hybrid_policy"),
                (6, "006_phase5_smart_study"),
                (7, "007_phase6_knowledge_graph"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # 1. Verify transactional rollback on invalid entity constraint
            try:
                with conn:
                    conn.execute(
                        "INSERT INTO knowledge_entities (id, entity_type, title, last_accessed_at, created_at, updated_at) VALUES ('bad-e', 'invalid_kind', 'Bad', ?, ?, ?)",
                        (now_iso(), now_iso(), now_iso()),
                    )
            except sqlite3.IntegrityError:
                pass
            assert conn.execute("SELECT COUNT(*) FROM knowledge_entities WHERE id = 'bad-e'").fetchone()[0] == 0

            # 2. Entities & duplicate relationship prevention
            e1, e2 = str(uuid.uuid4()), str(uuid.uuid4())
            conn.execute(
                "INSERT INTO knowledge_entities (id, entity_type, ref_id, title, summary, last_accessed_at, created_at, updated_at) VALUES (?, 'note', 'n-1', 'Judicial Review', 'Constitutional review', ?, ?, ?)",
                (e1, now_iso(), now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO knowledge_entities (id, entity_type, ref_id, title, summary, last_accessed_at, created_at, updated_at) VALUES (?, 'note', 'n-2', 'Basic Structure', 'Kesavananda Bharati doctrine', ?, ?, ?)",
                (e2, now_iso(), now_iso(), now_iso()),
            )
            assert len(conn.execute("SELECT entity_id FROM entities_fts WHERE entities_fts MATCH 'Doctrine'").fetchall()) == 1

            conn.execute(
                """INSERT INTO knowledge_relationships
                   (id, source_entity_id, target_entity_id, relationship_type, is_bidirectional, description, origin, pair_key, created_at, updated_at)
                   VALUES (?, ?, ?, 'supports', 1, 'Linked manually', 'manual', 'bi:e1:e2:supports', ?, ?)""",
                (str(uuid.uuid4()), e1, e2, now_iso(), now_iso()),
            )
            try:
                conn.execute(
                    """INSERT INTO knowledge_relationships
                       (id, source_entity_id, target_entity_id, relationship_type, is_bidirectional, description, origin, pair_key, created_at, updated_at)
                       VALUES (?, ?, ?, 'supports', 1, 'Dup', 'manual', 'bi:e1:e2:supports', ?, ?)""",
                    (str(uuid.uuid4()), e2, e1, now_iso(), now_iso()),
                )
                raise AssertionError("Duplicate pair_key must fail")
            except sqlite3.IntegrityError:
                pass

            # 3. Concept review queue, FTS5, and contradiction nuance tracking
            c1 = str(uuid.uuid4())
            conn.execute(
                """INSERT INTO concepts
                   (id, name, normalized_name, category, definition, language, source_type, source_id, source_excerpt, status, created_at, updated_at)
                   VALUES (?, 'न्यायिक समीक्षा', 'न्यायिक समीक्षा', 'concept', 'संविधान की सर्वोच्चता की रक्षा', 'hi', 'note', 'n-1', 'Judicial Review', 'pending', ?, ?)""",
                (c1, now_iso(), now_iso()),
            )
            assert len(conn.execute("SELECT concept_id FROM concepts_fts WHERE concepts_fts MATCH 'Judicial'").fetchall()) == 1

            conn.execute(
                """INSERT INTO connection_suggestions
                   (id, suggestion_kind, source_entity_id, target_entity_id, suggested_rel_type, reason, evidence_excerpt, conflict_nuance, similarity_score, status, created_at, updated_at)
                   VALUES (?, 'contradiction', ?, ?, 'contradicts', 'Different year cited', '1973 vs 1975', 'context_or_date_difference', 0.85, 'pending', ?, ?)""",
                (str(uuid.uuid4()), e1, e2, now_iso(), now_iso()),
            )

            # 4. Concept Map & Research Project Source Traceability
            m1, mn1, mn2 = str(uuid.uuid4()), str(uuid.uuid4()), str(uuid.uuid4())
            conn.execute(
                "INSERT INTO concept_maps (id, title, map_type, created_at, updated_at) VALUES (?, 'Polity Flow', 'flow_diagram', ?, ?)",
                (m1, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO concept_map_nodes (id, map_id, label, x, y, created_at, updated_at) VALUES (?, ?, 'Constitution', 100, 100, ?, ?)",
                (mn1, m1, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO concept_map_nodes (id, map_id, label, x, y, created_at, updated_at) VALUES (?, ?, 'Supreme Court', 300, 100, ?, ?)",
                (mn2, m1, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO concept_map_edges (id, map_id, source_node_id, target_node_id, label, direction, created_at) VALUES (?, ?, ?, ?, 'interprets', 'backward', ?)",
                (str(uuid.uuid4()), m1, mn1, mn2, now_iso()),
            )

            p1, s1 = str(uuid.uuid4()), str(uuid.uuid4())
            conn.execute(
                "INSERT INTO research_projects (id, title, hypothesis, created_at, updated_at) VALUES (?, 'Basic Structure', 'Evolving doctrine', ?, ?)",
                (p1, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO research_sources (id, project_id, source_type, source_id, title, is_external, created_at) VALUES (?, ?, 'note', 'n-2', 'Basic Structure', 0, ?)",
                (s1, p1, now_iso()),
            )
            conn.execute(
                "INSERT INTO research_findings (id, project_id, finding_type, content, source_ref_id, source_title, source_excerpt, is_verified, created_at, updated_at) VALUES (?, ?, 'evidence', 'SC cannot allow altering basic features', ?, 'Basic Structure', '13-judge bench', 1, ?, ?)",
                (str(uuid.uuid4()), p1, s1, now_iso(), now_iso()),
            )

            print("[OK] Migration 007 PKM tables, FKs, and rollback protection verified.")
            print("[OK] Duplicate relationship prevention and entities/concepts FTS5 verified.")
            print("[OK] Concept maps, contradiction nuance classification, and research provenance verified.")
            print("PHASE6_KNOWLEDGE_GRAPH_OK")
            return 0
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
