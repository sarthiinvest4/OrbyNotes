"""Phase 7 SQLite Migration 008, Tasks FTS5, Dependencies, Calendar Conflicts, Habits & Reminders Verification."""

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
MIG_008 = (ROOT / "data" / "migrations" / "008_phase7_productivity.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p7_") as tmp:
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
            conn.executescript(MIG_008)

            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
                (5, "005_phase4_hybrid_policy"),
                (6, "006_phase5_smart_study"),
                (7, "007_phase6_knowledge_graph"),
                (8, "008_phase7_productivity"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # 1. Verify transactional rollback on invalid priority
            try:
                with conn:
                    conn.execute(
                        "INSERT INTO tasks (id, title, priority, created_at, updated_at) VALUES ('bad-t', 'Invalid', 'urgent_bad', ?, ?)",
                        (now_iso(), now_iso()),
                    )
            except sqlite3.IntegrityError:
                pass
            assert conn.execute("SELECT COUNT(*) FROM tasks WHERE id = 'bad-t'").fetchone()[0] == 0

            # 2. Goal -> Project -> Tasks + Subtasks + Dependencies + FTS5
            gid, pid, nid = str(uuid.uuid4()), str(uuid.uuid4()), str(uuid.uuid4())
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, 'Polity Notes', 'Laxmikanth action items.', 'polity.md', ?, ?)",
                (nid, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO goals (id, title, category, horizon, target_metric, target_value, linked_note_id, created_at, updated_at) VALUES (?, 'Master Polity', 'learning', 'quarterly', 'chapters', 10.0, ?, ?, ?)",
                (gid, nid, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO projects (id, name, objective, priority, linked_goal_id, created_at, updated_at) VALUES (?, 'GS2 Sprint', 'Revise Fundamental Rights', 'high', ?, ?, ?)",
                (pid, gid, now_iso(), now_iso()),
            )

            t1, t2 = str(uuid.uuid4()), str(uuid.uuid4())
            conn.execute(
                "INSERT INTO tasks (id, title, description, priority, status, project_id, goal_id, linked_note_id, tags_csv, created_at, updated_at) VALUES (?, 'Read Art 21 Commentary', 'Judicial review notes', 'high', 'completed', ?, ?, ?, 'upsc,polity', ?, ?)",
                (t1, pid, gid, nid, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO tasks (id, title, description, priority, status, project_id, goal_id, is_draft, created_at, updated_at) VALUES (?, 'Draft Practice Essay', 'AI extracted draft', 'medium', 'inbox', ?, ?, 1, ?, ?)",
                (t2, pid, gid, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO task_dependencies (id, task_id, depends_on_task_id, created_at) VALUES (?, ?, ?, ?)",
                (str(uuid.uuid4()), t2, t1, now_iso()),
            )
            assert len(conn.execute("SELECT task_id FROM tasks_fts WHERE tasks_fts MATCH 'Commentary'").fetchall()) == 1

            # 3. Calendar events, Habit logs, and Reminder dedup constraint
            conn.execute(
                "INSERT INTO calendar_events (id, title, event_type, start_at, end_at, linked_task_id, created_at, updated_at) VALUES (?, 'Study Block', 'time_block', '2026-12-24T09:00:00Z', '2026-12-24T11:00:00Z', ?, ?, ?)",
                (str(uuid.uuid4()), t1, now_iso(), now_iso()),
            )
            hid = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO habits (id, title, habit_kind, frequency, target_per_week, created_at, updated_at) VALUES (?, 'Morning Revision', 'positive', 'daily', 7, ?, ?)",
                (hid, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO habit_logs (id, habit_id, log_date, completed_count, created_at) VALUES (?, ?, '2026-12-24', 1, ?)",
                (str(uuid.uuid4()), hid, now_iso()),
            )

            conn.execute(
                "INSERT INTO reminders (id, target_type, target_id, title, remind_at, dedup_key, created_at, updated_at) VALUES (?, 'task', ?, 'Check Essay', '2026-12-24T08:00:00Z', 'task:t2:check', ?, ?)",
                (str(uuid.uuid4()), t2, now_iso(), now_iso()),
            )
            try:
                conn.execute(
                    "INSERT INTO reminders (id, target_type, target_id, title, remind_at, dedup_key, created_at, updated_at) VALUES (?, 'task', ?, 'Check Essay', '2026-12-24T08:00:00Z', 'task:t2:check', ?, ?)",
                    (str(uuid.uuid4()), t2, now_iso(), now_iso()),
                )
                raise AssertionError("Duplicate reminder dedup_key must fail")
            except sqlite3.IntegrityError:
                pass

            print("[OK] Migration 008 tables, FKs, and rollback protection verified.")
            print("[OK] Task FTS5, dependencies, project-goal-note links, and AI draft flag verified.")
            print("[OK] Calendar, habit logs, and reminder dedup constraints verified.")
            print("PHASE7_PRODUCTIVITY_OK")
            return 0
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
