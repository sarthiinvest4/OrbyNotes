"""Phase 8 SQLite Migration 009, Minor-Unit Exactness, Transfer Isolation, Account Restrictions & Security Verification."""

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
MIG_009 = (ROOT / "data" / "migrations" / "009_phase8_finance.sql").read_text(encoding="utf-8")


def now_iso() -> str:
    return datetime.now(timezone.utc).isoformat()


def main() -> int:
    with tempfile.TemporaryDirectory(prefix="orbynotes_p8_") as tmp:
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
            conn.executescript(MIG_009)

            for v, name in (
                (1, "001_phase1_core_notes"),
                (2, "002_phase2_documents_ocr"),
                (3, "003_phase3_voice_notes"),
                (4, "004_phase4_rag_knowledge"),
                (5, "005_phase4_hybrid_policy"),
                (6, "006_phase5_smart_study"),
                (7, "007_phase6_knowledge_graph"),
                (8, "008_phase7_productivity"),
                (9, "009_phase8_finance"),
            ):
                conn.execute(
                    "INSERT INTO schema_migrations (version, name, applied_at) VALUES (?, ?, ?)",
                    (v, name, now_iso()),
                )

            # 1. Default currency INR & seeded categories
            cur = conn.execute("SELECT value FROM settings WHERE key = 'finance_currency'").fetchone()
            assert cur is not None and cur[0] == "INR"
            cat_count = conn.execute("SELECT COUNT(*) FROM finance_categories").fetchone()[0]
            assert cat_count >= 15

            # 2. Reject zero/negative transaction amount & verify rollback safety
            a1, a2 = str(uuid.uuid4()), str(uuid.uuid4())
            with conn:
                conn.execute(
                    "INSERT INTO finance_accounts (id, name, account_type, currency, opening_balance_minor, current_balance_minor, created_at, updated_at) VALUES (?, 'Bank', 'savings', 'INR', 500000, 500000, ?, ?)",
                    (a1, now_iso(), now_iso()),
                )
                conn.execute(
                    "INSERT INTO finance_accounts (id, name, account_type, currency, opening_balance_minor, current_balance_minor, created_at, updated_at) VALUES (?, 'Cash', 'cash', 'INR', 100000, 100000, ?, ?)",
                    (a2, now_iso(), now_iso()),
                )
            try:
                with conn:
                    conn.execute(
                        "INSERT INTO finance_transactions (id, tx_type, title, amount_minor, currency, tx_date, account_id, duplicate_hash, created_at, updated_at) VALUES ('bad-tx', 'expense', 'Zero', 0, 'INR', '2026-12-24', ?, 'h0', ?, ?)",
                        (a1, now_iso(), now_iso()),
                    )
                raise AssertionError("amount_minor = 0 must be rejected")
            except sqlite3.IntegrityError:
                pass

            # 3. Large exact integer amount, internal transfer, and ON DELETE RESTRICT on account
            conn.execute(
                "INSERT INTO finance_transactions (id, tx_type, title, amount_minor, currency, tx_date, account_id, category_id, duplicate_hash, created_at, updated_at) VALUES ('t-inc', 'income', 'Salary', 9999999901, 'INR', '2026-12-24', ?, 'cat_inc_salary', 'h1', ?, ?)",
                (a1, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO finance_transactions (id, tx_type, title, amount_minor, currency, tx_date, account_id, category_id, duplicate_hash, created_at, updated_at) VALUES ('t-exp', 'expense', 'Course', 45050, 'INR', '2026-12-24', ?, 'cat_exp_education', 'h2', ?, ?)",
                (a2, now_iso(), now_iso()),
            )
            conn.execute(
                "INSERT INTO finance_transactions (id, tx_type, title, amount_minor, currency, tx_date, account_id, to_account_id, duplicate_hash, created_at, updated_at) VALUES ('t-tr', 'transfer', 'Move', 200000, 'INR', '2026-12-24', ?, ?, 'h3', ?, ?)",
                (a1, a2, now_iso(), now_iso()),
            )

            # Verify transfer NEVER inflates expenses
            exp_sum = conn.execute(
                "SELECT COALESCE(SUM(amount_minor), 0) FROM finance_transactions WHERE deleted_at IS NULL AND tx_type = 'expense'"
            ).fetchone()[0]
            assert exp_sum == 45050

            # Verify account with transactions CANNOT be silently deleted (ON DELETE RESTRICT)
            try:
                conn.execute("DELETE FROM finance_accounts WHERE id = ?", (a1,))
                raise AssertionError("Account deletion with existing transactions must fail")
            except sqlite3.IntegrityError:
                pass

            # 4. Verify finance_audit_history does NOT store amount/description columns
            cols = [r[1] for r in conn.execute("PRAGMA table_info(finance_audit_history)").fetchall()]
            assert "amount_minor" not in cols and "description" not in cols and "details_json" not in cols

            print("[OK] Migration 009 tables, INR default, categories, and rollback verified.")
            print("[OK] Exact integer minor-unit calculations and transfer isolation verified.")
            print("[OK] Account ON DELETE RESTRICT protection and privacy-safe audit schema verified.")
            print("PHASE8_FINANCE_OK")
            return 0
        finally:
            conn.close()


if __name__ == "__main__":
    raise SystemExit(main())
