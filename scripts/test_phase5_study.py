"""Phase 5 SQLite Migration 006, FTS5 Flashcards, Syllabus Links, Quiz Integrity, Session & FSRS Checks."""

from __future__ import annotations

import hashlib
import sqlite3
import tempfile
import uuid
from datetime import datetime, timedelta, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCHEMA_SQL = (ROOT / "data" / "schema.sql").read_text(encoding="utf-8")
MIG_001 = (ROOT / "data" / "migrations" / "001_phase1_core_notes.sql").read_text(encoding="utf-8")
MIG_002 = (ROOT / "data" / "migrations" / "002_phase2_documents_ocr.sql").read_text(encoding="utf-8")
MIG_003 = (ROOT / "data" / "migrations" / "003_phase3_voice_notes.sql").read_text(encoding="utf-8")
MIG_004 = (ROOT / "data" / "migrations" / "004_phase4_rag_knowledge.sql").read_text(encoding="utf-8")
MIG_005 = (ROOT / "data" / "migrations" / "005_phase4_hybrid_policy.sql").read_text(encoding="utf-8")
MIG_006 = (ROOT / "data" / "migrations" / "006_phase5_smart_study.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def dup_hash(front: str, back: str) -> str:
    nf = " ".join(front.split()).lower()
    nb = " ".join(back.split()).lower()
    return hashlib.sha256(f"{nf}\n---\n{nb}".encode("utf-8")).hexdigest()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p5_") as tmp:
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

            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
                (5, "005_phase4_hybrid_policy"),
                (6, "006_phase5_smart_study"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # 1. Verify transactional rollback safety on constraint violation
            try:
                with conn:
                    conn.execute(
                        "INSERT INTO subjects (id, exam_template, name, created_at, updated_at) VALUES ('s-bad', 'UPSC', 'Temp', ?, ?)",
                        (now_iso(), now_iso()),
                    )
                    conn.execute(
                        "INSERT INTO syllabus_nodes (id, subject_id, level_type, title, created_at, updated_at) VALUES ('n-bad', 's-bad', 'invalid_lvl', 'Bad', ?, ?)",
                        (now_iso(), now_iso()),
                    )
            except sqlite3.IntegrityError:
                pass
            assert conn.execute("SELECT COUNT(*) FROM subjects WHERE id = 's-bad'").fetchone()[0] == 0

            # 2. Seed subject, syllabus hierarchy, note, and syllabus link
            subj_id = str(uuid.uuid4())
            node_id = str(uuid.uuid4())
            note_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO subjects (id, exam_template, name, description, created_at, updated_at) VALUES (?, 'UPSC', 'Indian Polity', 'GS2', ?, ?)",
                (subj_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO syllabus_nodes (id, subject_id, parent_id, level_type, title, created_at, updated_at) VALUES (?, ?, NULL, 'topic', 'Fundamental Rights', ?, ?)",
                (node_id, subj_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO notes (id, title, content, file_path, created_at, updated_at) VALUES (?, 'Article 21 Note', 'Right to Life and Personal Liberty.', 'art21.md', ?, ?)",
                (note_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO syllabus_links (id, syllabus_node_id, entity_type, entity_id, created_at) VALUES (?, ?, 'note', ?, ?)",
                (str(uuid.uuid4()), node_id, note_id, now_iso()),
            )

            # 3. Flashcard CRUD, Hindi + Math content, duplicate hash, and FTS5 sync
            c1 = str(uuid.uuid4())
            h1 = dup_hash("मौलिक अधिकार क्या हैं? ($E=mc^2$)", "संविधान के भाग III में अनुच्छेद 12-35")
            conn.execute(
                """INSERT INTO flashcards
                   (id, subject_id, syllabus_node_id, front, back, explanation, card_type, language, tags_csv,
                    source_type, source_id, is_draft, duplicate_hash, due_at, created_at, updated_at)
                   VALUES (?, ?, ?, 'मौलिक अधिकार क्या हैं? ($E=mc^2$)', 'संविधान के भाग III में अनुच्छेद 12-35', 'Article 21', 'basic', 'hi', 'polity,upsc',
                    'note', ?, 0, ?, ?, ?, ?)""",
                (c1, subj_id, node_id, note_id, h1, now_iso(), now_iso(), now_iso()),
            )
            fts_hits = conn.execute(
                "SELECT card_id FROM flashcards_fts WHERE flashcards_fts MATCH 'Article'"
            ).fetchall()
            assert len(fts_hits) == 1 and fts_hits[0][0] == c1

            # Check duplicate detection parity
            assert h1 == dup_hash("  मौलिक अधिकार क्या हैं?  ($E=mc^2$) ", "संविधान के भाग III में अनुच्छेद 12-35")

            # 4. Study session + FSRS review history + quiz citation & scoring integrity
            sess_id = str(uuid.uuid4())
            t_start = datetime.now(timezone.utc)
            conn.execute(
                """INSERT INTO study_sessions (id, subject_id, syllabus_node_id, goal_text, status, started_at, active_seconds, completed_reviews, created_at, updated_at)
                   VALUES (?, ?, ?, 'Revise Rights', 'completed', ?, 300, 1, ?, ?)""",
                (sess_id, subj_id, node_id, t_start.isoformat(), now_iso(), now_iso()),
            )
            conn.execute(
                """INSERT INTO flashcard_review_history
                   (id, card_id, session_id, rating, reviewed_at, elapsed_days, scheduled_days,
                    prev_state, next_state, prev_stability, next_stability, prev_difficulty, next_difficulty, timezone_offset_mins)
                   VALUES (?, ?, ?, 'good', ?, 0.0, 2.0, 'new', 'review', 0.0, 2.4, 5.0, 4.93, 330)""",
                (str(uuid.uuid4()), c1, sess_id, (t_start + timedelta(minutes=2)).isoformat()),
            )

            quiz_id = str(uuid.uuid4())
            q1 = str(uuid.uuid4())
            q2 = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO quizzes (id, title, subject_id, difficulty, language, created_at, updated_at) VALUES (?, 'Polity Check', ?, 'medium', 'en', ?, ?)",
                (quiz_id, subj_id, now_iso(), now_iso()),
            )
            conn.execute(
                """INSERT INTO quiz_questions
                   (id, quiz_id, question_index, question_type, question_text, options_json, correct_answer, explanation,
                    source_type, source_id, source_title, source_excerpt, verified_against_source)
                   VALUES (?, ?, 0, 'mcq', 'Which Article protects Life & Liberty?', '[\"Article 14\",\"Article 21\",\"Article 32\",\"Article 19\"]', 'Article 21', 'Protected by Art 21', 'note', ?, 'Article 21 Note', 'Right to Life and Personal Liberty.', 1)""",
                (q1, quiz_id, note_id),
            )
            conn.execute(
                """INSERT INTO quiz_questions
                   (id, quiz_id, question_index, question_type, question_text, options_json, correct_answer, explanation,
                    source_type, source_id, source_title, source_excerpt, verified_against_source)
                   VALUES (?, ?, 1, 'true_false', 'Article 21 is in Part III.', '[\"True\",\"False\"]', 'True', 'Part III Fundamental Rights', 'note', ?, 'Article 21 Note', 'Fundamental Rights', 1)""",
                (q2, quiz_id, note_id),
            )

            att_id = str(uuid.uuid4())
            conn.execute(
                "INSERT INTO quiz_attempts (id, quiz_id, status, score, total_questions, correct_count, incorrect_count, duration_seconds, started_at, completed_at) VALUES (?, ?, 'completed', 50.0, 2, 1, 1, 45, ?, ?)",
                (att_id, quiz_id, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO quiz_answers (id, attempt_id, question_id, user_answer, is_correct, answered_at) VALUES (?, ?, ?, 'Article 21', 1, ?)",
                (str(uuid.uuid4()), att_id, q1, now_iso()),
            )
            conn.execute(
                "INSERT INTO quiz_answers (id, attempt_id, question_id, user_answer, is_correct, answered_at) VALUES (?, ?, ?, 'False', 0, ?)",
                (str(uuid.uuid4()), att_id, q2, now_iso()),
            )

            acc = conn.execute(
                "SELECT AVG(CAST(is_correct AS REAL)) * 100.0 FROM quiz_answers WHERE attempt_id = ?",
                (att_id,),
            ).fetchone()[0]
            assert abs(acc - 50.0) < 0.01

            print("[OK] Migration 006 tables, foreign keys, and transactional rollback verified.")
            print("[OK] Hindi + Math flashcard FTS5 indexing & duplicate hash verified.")
            print("[OK] Syllabus linking, FSRS review logging, and quiz accuracy/provenance verified.")
            print("PHASE5_STUDY_ENGINE_OK")
            return 0
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
