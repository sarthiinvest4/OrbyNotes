use chrono::Utc;
use rusqlite::Connection;

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("PRAGMA table_info failed: {e}"))?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("Column scan failed: {e}"))?;
    for col in cols {
        if col.map_err(|e| format!("Column decode failed: {e}"))? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

pub fn run_migrations(conn: &mut Connection) -> Result<(), String> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            version INTEGER PRIMARY KEY,
            name TEXT NOT NULL,
            applied_at TEXT NOT NULL
        );",
    )
    .map_err(|e| format!("Failed creating schema_migrations: {e}"))?;

    let applied_v1: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    if applied_v1 > 0 {
        return run_migration_v2(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 001 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/001_phase1_core_notes.sql"))
        .map_err(|e| format!("Migration 001 base tables failed: {e}"))?;

    // Safe additive ALTER TABLE preserving all Phase 0 notes
    if !has_column(&tx, "notes", "folder_id")? {
        tx.execute(
            "ALTER TABLE notes ADD COLUMN folder_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL",
            [],
        )
        .map_err(|e| format!("Failed adding notes.folder_id: {e}"))?;
    }
    if !has_column(&tx, "notes", "is_favorite")? {
        tx.execute(
            "ALTER TABLE notes ADD COLUMN is_favorite INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Failed adding notes.is_favorite: {e}"))?;
    }
    if !has_column(&tx, "notes", "is_archived")? {
        tx.execute(
            "ALTER TABLE notes ADD COLUMN is_archived INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Failed adding notes.is_archived: {e}"))?;
    }
    if !has_column(&tx, "notes", "word_count")? {
        tx.execute(
            "ALTER TABLE notes ADD COLUMN word_count INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(|e| format!("Failed adding notes.word_count: {e}"))?;
    }

    tx.execute_batch(
        "
        CREATE INDEX IF NOT EXISTS idx_notes_folder_id ON notes(folder_id);
        CREATE INDEX IF NOT EXISTS idx_notes_favorite ON notes(is_favorite);
        CREATE INDEX IF NOT EXISTS idx_notes_archived ON notes(is_archived);
        UPDATE notes SET word_count = CASE
            WHEN TRIM(content) = '' THEN 0
            ELSE LENGTH(TRIM(content)) - LENGTH(REPLACE(TRIM(content), ' ', '')) + 1
        END
        WHERE word_count = 0 AND TRIM(content) != '';
        ",
    )
    .map_err(|e| format!("Failed creating Phase 1 indexes: {e}"))?;

    // Rebuild FTS5 index safely so pre-existing Phase 0 rows are guaranteed indexed
    tx.execute("INSERT INTO notes_fts(notes_fts) VALUES('rebuild')", [])
        .map_err(|e| format!("Failed rebuilding FTS5 index: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (1, '001_phase1_core_notes', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 001: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 001: {e}"))?;

    run_migration_v2(conn)
}

pub fn run_migration_v2(conn: &mut Connection) -> Result<(), String> {
    let applied_v2: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 2",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v2 > 0 {
        return run_migration_v3(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 002 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/002_phase2_documents_ocr.sql"))
        .map_err(|e| format!("Migration 002 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (2, '002_phase2_documents_ocr', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 002: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 002: {e}"))?;

    run_migration_v3(conn)
}

pub fn run_migration_v3(conn: &mut Connection) -> Result<(), String> {
    let applied_v3: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 3",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v3 > 0 {
        return run_migration_v4(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 003 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/003_phase3_voice_notes.sql"))
        .map_err(|e| format!("Migration 003 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (3, '003_phase3_voice_notes', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 003: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 003: {e}"))?;

    run_migration_v4(conn)
}

pub fn run_migration_v4(conn: &mut Connection) -> Result<(), String> {
    let applied_v4: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 4",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v4 > 0 {
        return run_migration_v5(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 004 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/004_phase4_rag_knowledge.sql"))
        .map_err(|e| format!("Migration 004 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (4, '004_phase4_rag_knowledge', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 004: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 004: {e}"))?;

    run_migration_v5(conn)
}

pub fn run_migration_v5(conn: &mut Connection) -> Result<(), String> {
    let applied_v5: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 5",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v5 > 0 {
        return run_migration_v6(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 005 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/005_phase4_hybrid_policy.sql"))
        .map_err(|e| format!("Migration 005 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (5, '005_phase4_hybrid_policy', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 005: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 005: {e}"))?;

    run_migration_v6(conn)
}

pub fn run_migration_v6(conn: &mut Connection) -> Result<(), String> {
    let applied_v6: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 6",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v6 > 0 {
        return run_migration_v7(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 006 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/006_phase5_smart_study.sql"))
        .map_err(|e| format!("Migration 006 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (6, '006_phase5_smart_study', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 006: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 006: {e}"))?;

    run_migration_v7(conn)
}

pub fn run_migration_v7(conn: &mut Connection) -> Result<(), String> {
    let applied_v7: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 7",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v7 > 0 {
        return run_migration_v8(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 007 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/007_phase6_knowledge_graph.sql"))
        .map_err(|e| format!("Migration 007 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (7, '007_phase6_knowledge_graph', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 007: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 007: {e}"))?;

    run_migration_v8(conn)
}

pub fn run_migration_v8(conn: &mut Connection) -> Result<(), String> {
    let applied_v8: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 8",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v8 > 0 {
        return run_migration_v9(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 008 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/008_phase7_productivity.sql"))
        .map_err(|e| format!("Migration 008 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (8, '008_phase7_productivity', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 008: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 008: {e}"))?;

    run_migration_v9(conn)
}

pub fn run_migration_v9(conn: &mut Connection) -> Result<(), String> {
    let applied_v9: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 9",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v9 > 0 {
        return run_migration_v10(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 009 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/009_phase8_finance.sql"))
        .map_err(|e| format!("Migration 009 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (9, '009_phase8_finance', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 009: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 009: {e}"))?;

    run_migration_v10(conn)
}

pub fn run_migration_v10(conn: &mut Connection) -> Result<(), String> {
    let applied_v10: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 10",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v10 > 0 {
        return run_migration_v11(conn);
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 010 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/010_phase9_digital_vault.sql"))
        .map_err(|e| format!("Migration 010 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (10, '010_phase9_digital_vault', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 010: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 010: {e}"))?;

    run_migration_v11(conn)
}

pub fn run_migration_v11(conn: &mut Connection) -> Result<(), String> {
    let applied_v11: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM schema_migrations WHERE version = 11",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if applied_v11 > 0 {
        return Ok(());
    }

    let tx = conn
        .transaction()
        .map_err(|e| format!("Failed starting migration 011 transaction: {e}"))?;

    tx.execute_batch(include_str!("../../data/migrations/011_e2ee_sync.sql"))
        .map_err(|e| format!("Migration 011 tables failed: {e}"))?;

    tx.execute(
        "INSERT INTO schema_migrations (version, name, applied_at) VALUES (11, '011_e2ee_sync', ?1)",
        [Utc::now().to_rfc3339()],
    )
    .map_err(|e| format!("Failed recording migration 011: {e}"))?;

    tx.commit()
        .map_err(|e| format!("Failed committing migration 011: {e}"))?;

    Ok(())
}
