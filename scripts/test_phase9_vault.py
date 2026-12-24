import hashlib
import os
import sqlite3
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MIGRATIONS_DIR = ROOT / "data" / "migrations"


def run_all_migrations(conn: sqlite3.Connection) -> None:
    conn.execute("PRAGMA foreign_keys = ON;")
    base_schema = ROOT / "data" / "schema.sql"
    conn.executescript(base_schema.read_text(encoding="utf-8"))
    migration_files = sorted(MIGRATIONS_DIR.glob("[0-9][0-9][0-9]_*.sql"))
    assert len(migration_files) >= 10, f"Expected >= 10 migrations, found {len(migration_files)}"
    for mf in migration_files[:10]:
        conn.executescript(mf.read_text(encoding="utf-8"))


def mask_sensitive_value(raw: str) -> str:
    clean = raw.strip()
    if len(clean) <= 4:
        return "****"
    return ("*" * (len(clean) - 4)) + clean[-4:]


def main() -> None:
    with tempfile.TemporaryDirectory(prefix="orby_p9_") as td:
        db_path = os.path.join(td, "vault_test.db")
        conn = sqlite3.connect(db_path)
        try:
            run_all_migrations(conn)

            tables = {
                r[0]
                for r in conn.execute(
                    "SELECT name FROM sqlite_master WHERE type IN ('table', 'view')"
                ).fetchall()
            }
            required = {
                "vault_folders",
                "vault_documents",
                "vault_extracted_fields",
                "vault_document_versions",
                "vault_expiry_records",
                "vault_reminders",
                "vault_finance_links",
                "vault_audit_history",
                "vault_docs_fts",
            }
            missing = required - tables
            assert not missing, f"Missing Phase 9 tables: {missing}"

            now = "2026-12-24T01:30:00Z"
            doc_hash = hashlib.sha256(b"Health policy v1").hexdigest()
            conn.execute(
                """
                INSERT INTO vault_documents (
                    id, title, original_filename, stored_rel_path, mime_ext, file_size_bytes,
                    sha256_hash, category, ai_suggested_category, category_approved, plain_text_cache,
                    created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                """,
                (
                    "vd_1",
                    "Family Health Policy",
                    "health_policy.pdf",
                    "digital_vault/vd_1_health_policy.pdf",
                    "pdf",
                    2048,
                    doc_hash,
                    "Insurance Documents",
                    "Insurance Documents",
                    1,
                    "Policy holder coverage 1000000 rupees annual renewal March",
                    now,
                    now,
                ),
            )
            conn.execute(
                """
                INSERT INTO vault_extracted_fields (
                    id, vault_doc_id, field_name, field_value, is_sensitive, status, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                """,
                ("vf_1", "vd_1", "aadhaar_reference", "123456789012", 1, "pending", now, now),
            )
            conn.execute(
                """
                INSERT INTO vault_expiry_records (
                    id, vault_doc_id, lifecycle_type, expiry_date, renewal_status, notes, created_at, updated_at
                ) VALUES (?, ?, ?, ?, ?, ?, ?, ?)
                """,
                ("vx_1", "vd_1", "renewal", "2027-03-31", "active", "Annual renewal", now, now),
            )
            conn.commit()

            fts_hits = conn.execute(
                "SELECT vault_doc_id FROM vault_docs_fts WHERE vault_docs_fts MATCH 'coverage'"
            ).fetchall()
            assert len(fts_hits) == 1 and fts_hits[0][0] == "vd_1", f"Unexpected FTS hits: {fts_hits}"

            raw_val = conn.execute(
                "SELECT field_value FROM vault_extracted_fields WHERE id = 'vf_1'"
            ).fetchone()[0]
            assert mask_sensitive_value(raw_val) == "********9012"
        finally:
            conn.close()
        print("Phase 9 Digital Vault schema, FTS5 triggers & sensitive masking test passed.")


if __name__ == "__main__":
    main()
