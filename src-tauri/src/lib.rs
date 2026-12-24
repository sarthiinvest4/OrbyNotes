mod audio_engine;
mod backup_io;
mod documents_engine;
mod finance_ai;
mod finance_engine;
mod hybrid_research;
mod image_cv;
mod knowledge_ai;
mod knowledge_graph;
mod migrations;
mod notes_engine;
mod ocr_engine;
mod productivity_ai;
mod productivity_engine;
mod rag_engine;
mod rag_indexer;
mod srs_fsrs;
mod study_ai;
mod study_engine;
mod sync_client;
mod sync_crypto;
mod vault_ai;
mod vault_engine;

use audio_engine::{
    AudioDirs, RecordingDetail, RecordingRecord, TranscriptSearchHit,
    TranscriptionStatusSnapshot, WhisperModelInfo,
};
use finance_ai::FinanceAiInsightResponse;
use finance_engine::{
    CreateTransactionInput, CsvImportReport, CsvPreviewRow, DebtRecord, FinanceAccountRecord,
    FinanceBudgetRecord, FinanceCategoryRecord, FinanceDashboardData, FinanceLockStatus,
    FinanceTransactionRecord, RecurringRuleRecord, SavingsGoalRecord, TransactionFilter,
};
use hybrid_research::{
    ExternalKnowledgeImportRecord, ExternalWebResult, HybridResearchResponse, InternetPolicyStatus,
};
use knowledge_graph::{
    ConceptMapDetail, ConceptMapRecord, ConceptRecord, ConnectionSuggestionRecord, GraphSubgraph,
    KnowledgeEntityRecord, KnowledgeExplorerSnapshot, KnowledgeRelationshipRecord,
    ResearchProjectDetail, ResearchProjectRecord,
};
use productivity_ai::DailyAiPlanSuggestion;
use productivity_engine::{
    CalendarEventRecord, CreateTaskInput, DailyPlanRecord, DailyPlannerView, FocusSessionRecord,
    GoalRecord, HabitRecord, ProductivityDashboardData, ProjectDetail, ProjectRecord,
    ReminderRecord, TaskRecord, TaskSearchFilter,
};
use rag_engine::{
    ChatMessageRecord, ConversationRecord, HybridSearchParams, HybridSearchResponse,
    RagAnswerResponse, RetrievedSourceChunk,
};
use study_ai::StudySourceInput;
use study_engine::{
    BulkCreateFlashcardsReport, CreateFlashcardInput, FlashcardRecord, FlashcardSearchFilter,
    QuizAnswerRecord, QuizAttemptRecord, QuizDetail, QuizRecord, RevisionMaterialRecord,
    StudyAnalyticsData, StudyDashboardData, StudyGoalRecord, StudySessionRecord, SubjectRecord,
    SyllabusLinkRecord, SyllabusNodeRecord,
};
use sync_client::{
    SyncConflictRecord, SyncDeviceItem, SyncRunReport, SyncSetupResult, SyncStatusSummary,
};
use vault_ai::VaultAiAnswerResponse;
use vault_engine::{
    VaultBackupManifest, VaultDocumentDetail, VaultDocumentRecord, VaultExpiryRecord,
    VaultFolderRecord, VaultReminderRecord, VaultSearchFilter, VaultVersionDiff,
};
use rag_indexer::{
    ChunkConfig, IndexRunReport, IndexingStatusSummary, KnowledgeSourceItem,
};
use backup_io::{
    BackupManifest, BackupSummary, ExportReport, ImportMarkdownInput, ImportReport,
};
use chrono::Utc;
use documents_engine::{
    DocumentDetail, DocumentDirs, DocumentPageView, DocumentRecord, OcrSearchHit,
};
use image_cv::{DocumentDetectResult, PageProcessOptions};
use notes_engine::{
    FolderRecord, NoteRecord, NoteRelationships, NoteSummaryItem, RecentSearchItem, SaveNoteResponse,
    SearchHit, TagRecord,
};
use ocr_engine::{OcrExtractionResult, OcrStatus};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{Manager, State};
use uuid::Uuid;

const DEFAULT_OLLAMA_URL: &str = "http://127.0.0.1:11434";
const DEFAULT_LLM_MODEL: &str = "llama3.2:3b";
const DEFAULT_EMBED_MODEL: &str = "nomic-embed-text";

struct AppState {
    base_dir: PathBuf,
    db_path: PathBuf,
    vault_dir: PathBuf,
    backups_dir: PathBuf,
    models_dir: PathBuf,
    receipts_dir: PathBuf,
    vault_files_dir: PathBuf,
    doc_dirs: DocumentDirs,
    audio_dirs: AudioDirs,
    ocr_cancel_flag: AtomicBool,
    whisper_in_flight: AtomicBool,
    whisper_cancel_flag: AtomicBool,
    whisper_active_recording: Mutex<Option<String>>,
    whisper_last_error: Mutex<Option<String>>,
    rag_indexing_running: AtomicBool,
    rag_indexing_paused: AtomicBool,
    rag_indexing_cancel: AtomicBool,
    rag_generation_cancel: AtomicBool,
    db_verified: bool,
    db_error: Option<String>,
    db_lock: Mutex<()>,
}

#[derive(Debug, Serialize)]
pub struct SystemStatus {
    pub app_name: String,
    pub offline_mode: bool,
    pub sqlite_operational: bool,
    pub sqlite_error: Option<String>,
    pub note_count: i64,
    pub vault_dir: String,
    pub db_path: String,
}

#[derive(Debug, Serialize)]
pub struct RenameNoteResponse {
    pub note: NoteRecord,
    pub updated_linking_notes: usize,
}

#[derive(Debug, Serialize)]
pub struct OllamaStatus {
    pub running: bool,
    pub endpoint: String,
    pub llm_model: String,
    pub llm_available: bool,
    pub embed_model: String,
    pub embed_available: bool,
    pub installed_models: Vec<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct OllamaChatResult {
    pub model: String,
    pub response: String,
}

#[derive(Debug, Serialize)]
pub struct OllamaEmbedResult {
    pub model: String,
    pub dimensions: usize,
    pub sample: Vec<f64>,
}

#[derive(Debug, Serialize)]
pub struct WhisperStatus {
    pub available: bool,
    pub executable_path: Option<String>,
    pub model_path: Option<String>,
    pub multilingual_ready: bool,
    pub supported_languages: Vec<String>,
    pub error: Option<String>,
    pub install_instructions: String,
}

fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

fn resolve_workspace_dirs(app: &tauri::AppHandle) -> (PathBuf, PathBuf, PathBuf, PathBuf, PathBuf) {
    let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cfg!(debug_assertions) {
        let dev_candidates = [cwd.clone(), cwd.join(".."), cwd.join("../..")];
        for candidate in dev_candidates {
            let data_schema = candidate.join("data").join("schema.sql");
            let vault_dir = candidate.join("vault");
            if data_schema.exists() && vault_dir.exists() {
                let root = fs::canonicalize(&candidate).unwrap_or(candidate);
                return (
                    root.clone(),
                    root.join("data").join("orbynotes.db"),
                    root.join("vault"),
                    root.join("backups"),
                    root.join("models"),
                );
            }
        }
    }

    let base = app
        .path()
        .app_local_data_dir()
        .unwrap_or_else(|_| cwd.join("orbynotes_data"));
    (
        base.clone(),
        base.join("data").join("orbynotes.db"),
        base.join("vault"),
        base.join("backups"),
        base.join("models"),
    )
}

fn init_and_verify_sqlite(db_path: &Path, vault_dir: &Path) -> Result<(), String> {
    if let Some(parent) = db_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed creating data dir: {e}"))?;
    }
    fs::create_dir_all(vault_dir).map_err(|e| format!("Failed creating vault dir: {e}"))?;

    let mut conn = Connection::open(db_path).map_err(|e| format!("SQLite open failed: {e}"))?;
    conn.execute_batch(include_str!("../../data/schema.sql"))
        .map_err(|e| format!("Base schema initialization failed: {e}"))?;

    migrations::run_migrations(&mut conn)?;

    let ts = now_iso();
    conn.execute(
        "INSERT OR REPLACE INTO app_metadata (key, value, updated_at) VALUES ('phase1_boot_check', 'ok', ?1)",
        params![ts],
    )
    .map_err(|e| format!("SQLite write check failed: {e}"))?;

    let verified: String = conn
        .query_row(
            "SELECT value FROM app_metadata WHERE key = 'phase1_boot_check'",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("SQLite read check failed: {e}"))?;

    if verified != "ok" {
        return Err("SQLite read/write verification mismatch".to_string());
    }

    conn.execute(
        "INSERT OR IGNORE INTO settings (key, value, updated_at) VALUES ('offline_mode', 'true', ?1)",
        params![now_iso()],
    )
    .map_err(|e| format!("Settings seed failed: {e}"))?;

    let count: i64 = conn
        .query_row("SELECT COUNT(*) FROM notes", [], |r| r.get(0))
        .unwrap_or(0);
    if count == 0 {
        let welcome_path = vault_dir.join("Welcome.md");
        if welcome_path.exists() {
            if let Ok(content) = fs::read_to_string(&welcome_path) {
                let now = now_iso();
                let words = notes_engine::compute_word_count(&content);
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO notes (id, title, content, file_path, folder_id, is_favorite, is_archived, word_count, created_at, updated_at, deleted_at)
                     VALUES (?1, 'Welcome to OrbyNotes', ?2, 'Welcome.md', NULL, 0, 0, ?3, ?4, ?4, NULL)",
                    params![Uuid::new_v4().to_string(), content, words, now],
                );
            }
        }
    }

    Ok(())
}

fn open_db(state: &AppState) -> Result<Connection, String> {
    if !state.db_verified {
        return Err(state
            .db_error
            .clone()
            .unwrap_or_else(|| "SQLite database is not initialized".to_string()));
    }
    let conn =
        Connection::open(&state.db_path).map_err(|e| format!("Database connection failed: {e}"))?;
    let _ = conn.execute("PRAGMA foreign_keys = ON;", []);
    Ok(conn)
}

fn validated_local_ollama_url() -> Result<String, String> {
    let raw =
        std::env::var("ORBYNOTES_OLLAMA_URL").unwrap_or_else(|_| DEFAULT_OLLAMA_URL.to_string());
    let trimmed = raw.trim().trim_end_matches('/').to_string();
    let allowed = trimmed.starts_with("http://127.0.0.1") || trimmed.starts_with("http://localhost");
    if !allowed {
        return Err("Security policy restricts Ollama endpoint to localhost/127.0.0.1".to_string());
    }
    Ok(trimmed)
}

fn model_matches(installed: &[String], required: &str) -> bool {
    installed.iter().any(|m| {
        m == required || m == &format!("{required}:latest") || m.starts_with(&format!("{required}:"))
    })
}

fn find_executable(candidates: &[&str], extra_paths: &[PathBuf]) -> Option<PathBuf> {
    for p in extra_paths {
        if p.is_file() {
            return Some(p.clone());
        }
    }
    for name in candidates {
        let checker = if cfg!(windows) { "where" } else { "which" };
        if let Ok(out) = Command::new(checker).arg(name).output() {
            if out.status.success() {
                let stdout = String::from_utf8_lossy(&out.stdout);
                if let Some(first_line) = stdout.lines().next() {
                    let trimmed = first_line.trim();
                    if !trimmed.is_empty() {
                        return Some(PathBuf::from(trimmed));
                    }
                }
            }
        }
    }
    None
}

#[tauri::command]
fn get_system_status(state: State<AppState>) -> SystemStatus {
    let note_count = if state.db_verified {
        let _guard = state.db_lock.lock().ok();
        Connection::open(&state.db_path)
            .ok()
            .and_then(|conn| {
                conn.query_row(
                    "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL AND is_archived = 0",
                    [],
                    |r| r.get(0),
                )
                .ok()
            })
            .unwrap_or(0)
    } else {
        0
    };

    SystemStatus {
        app_name: "OrbyNotes".to_string(),
        offline_mode: true,
        sqlite_operational: state.db_verified,
        sqlite_error: state.db_error.clone(),
        note_count,
        vault_dir: state.vault_dir.to_string_lossy().to_string(),
        db_path: state.db_path.to_string_lossy().to_string(),
    }
}

#[tauri::command]
fn list_notes(state: State<AppState>) -> Result<Vec<NoteRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::list_notes_filtered(&conn, "all", None, None, "updated_at", "desc", 200, 0)
}

#[tauri::command]
fn query_notes(
    state: State<AppState>,
    filter: String,
    folder_id: Option<String>,
    tag_name: Option<String>,
    sort_by: Option<String>,
    sort_dir: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
) -> Result<Vec<NoteRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::list_notes_filtered(
        &conn,
        &filter,
        folder_id.as_deref(),
        tag_name.as_deref(),
        sort_by.as_deref().unwrap_or("updated_at"),
        sort_dir.as_deref().unwrap_or("desc"),
        limit.unwrap_or(100),
        offset.unwrap_or(0),
    )
}

#[tauri::command]
fn get_note(state: State<AppState>, id: String) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::get_note_by_id(&conn, &id)
}

#[tauri::command]
fn save_note(
    state: State<AppState>,
    id: Option<String>,
    title: String,
    content: String,
    folder_id: Option<String>,
    tags: Option<Vec<String>>,
    target_filename: Option<String>,
    confirm_overwrite: Option<bool>,
) -> Result<SaveNoteResponse, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::save_note_record(
        &conn,
        &state.vault_dir,
        id.as_deref(),
        &title,
        &content,
        folder_id.as_deref(),
        tags,
        target_filename.as_deref(),
        confirm_overwrite.unwrap_or(false),
    )
}

#[tauri::command]
fn rename_note(
    state: State<AppState>,
    id: String,
    new_title: String,
) -> Result<RenameNoteResponse, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let (note, updated_linking_notes) =
        notes_engine::rename_note_and_propagate_links(&conn, &state.vault_dir, &id, &new_title)?;
    Ok(RenameNoteResponse {
        note,
        updated_linking_notes,
    })
}

#[tauri::command]
fn delete_note(state: State<AppState>, id: String) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let changed = conn
        .execute(
            "UPDATE notes SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now_iso(), id.trim()],
        )
        .map_err(|e| format!("Failed moving note to Trash: {e}"))?;
    if changed == 0 {
        return Err("Note not found".to_string());
    }
    Ok(())
}

#[tauri::command]
fn restore_note(state: State<AppState>, id: String) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let changed = conn
        .execute(
            "UPDATE notes SET deleted_at = NULL, is_archived = 0, updated_at = ?1 WHERE id = ?2",
            params![now_iso(), id.trim()],
        )
        .map_err(|e| format!("Failed restoring note: {e}"))?;
    if changed == 0 {
        return Err("Note not found".to_string());
    }
    notes_engine::get_note_by_id(&conn, &id)
}

#[tauri::command]
fn permanent_delete_note(
    state: State<AppState>,
    id: String,
    confirm_delete: bool,
) -> Result<(), String> {
    if !confirm_delete {
        return Err("Permanent deletion requires explicit user confirmation".to_string());
    }
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let note = notes_engine::get_note_by_id(&conn, &id)?;
    let abs_path = notes_engine::resolve_inside_dir(&state.vault_dir, Path::new(&note.file_path))?;
    conn.execute("DELETE FROM notes WHERE id = ?1", params![note.id])
        .map_err(|e| format!("Failed permanently deleting note: {e}"))?;
    if abs_path.is_file() {
        let _ = fs::remove_file(&abs_path);
    }
    Ok(())
}

#[tauri::command]
fn toggle_favorite(state: State<AppState>, id: String) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let changed = conn
        .execute(
            "UPDATE notes SET is_favorite = CASE WHEN is_favorite = 1 THEN 0 ELSE 1 END, updated_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
            params![now_iso(), id.trim()],
        )
        .map_err(|e| format!("Failed updating favorite: {e}"))?;
    if changed == 0 {
        return Err("Note not found".to_string());
    }
    notes_engine::get_note_by_id(&conn, &id)
}

#[tauri::command]
fn set_archived(state: State<AppState>, id: String, archived: bool) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let changed = conn
        .execute(
            "UPDATE notes SET is_archived = ?1, updated_at = ?2 WHERE id = ?3 AND deleted_at IS NULL",
            params![if archived { 1 } else { 0 }, now_iso(), id.trim()],
        )
        .map_err(|e| format!("Failed updating archive status: {e}"))?;
    if changed == 0 {
        return Err("Note not found".to_string());
    }
    notes_engine::get_note_by_id(&conn, &id)
}

#[tauri::command]
fn move_note_to_folder(
    state: State<AppState>,
    note_id: String,
    folder_id: Option<String>,
) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let clean_fid = folder_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    if let Some(fid) = clean_fid {
        let exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM folders WHERE id = ?1",
                params![fid],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if exists == 0 {
            return Err("Target folder not found".to_string());
        }
    }
    let changed = conn
        .execute(
            "UPDATE notes SET folder_id = ?1, updated_at = ?2 WHERE id = ?3",
            params![clean_fid, now_iso(), note_id.trim()],
        )
        .map_err(|e| format!("Failed moving note: {e}"))?;
    if changed == 0 {
        return Err("Note not found".to_string());
    }
    notes_engine::get_note_by_id(&conn, &note_id)
}

#[tauri::command]
fn list_folders(state: State<AppState>) -> Result<Vec<FolderRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::list_folders(&conn)
}

#[tauri::command]
fn create_folder(
    state: State<AppState>,
    name: String,
    parent_id: Option<String>,
) -> Result<FolderRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::create_folder(&conn, &name, parent_id.as_deref())
}

#[tauri::command]
fn rename_folder(
    state: State<AppState>,
    folder_id: String,
    new_name: String,
) -> Result<FolderRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::rename_folder(&conn, &folder_id, &new_name)
}

#[tauri::command]
fn delete_folder(
    state: State<AppState>,
    folder_id: String,
    move_notes_to_folder_id: Option<String>,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::delete_folder_safely(&conn, &folder_id, move_notes_to_folder_id.as_deref(), confirm)
}

#[tauri::command]
fn list_tags(state: State<AppState>, search: Option<String>) -> Result<Vec<TagRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::list_tags(&conn, search.as_deref())
}

#[tauri::command]
fn assign_tag_to_note(
    state: State<AppState>,
    note_id: String,
    tag_name: String,
) -> Result<NoteRecord, String> {
    let clean_tag = tag_name.trim().trim_start_matches('#').trim();
    if clean_tag.is_empty() {
        return Err("Tag name cannot be empty".to_string());
    }
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let note = notes_engine::get_note_by_id(&conn, &note_id)?;
    let mut tags = note.tags;
    tags.push(clean_tag.to_string());
    notes_engine::sync_note_tags(&conn, &note.id, &tags)?;
    notes_engine::get_note_by_id(&conn, &note.id)
}

#[tauri::command]
fn remove_tag_from_note(
    state: State<AppState>,
    note_id: String,
    tag_name: String,
) -> Result<NoteRecord, String> {
    let clean_tag = tag_name.trim().trim_start_matches('#').trim();
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let note = notes_engine::get_note_by_id(&conn, &note_id)?;
    let remaining: Vec<String> = note
        .tags
        .into_iter()
        .filter(|t| !t.eq_ignore_ascii_case(clean_tag))
        .collect();
    notes_engine::sync_note_tags(&conn, &note.id, &remaining)?;
    notes_engine::get_note_by_id(&conn, &note.id)
}

#[tauri::command]
fn search_notes(
    state: State<AppState>,
    query: String,
    title_only: Option<bool>,
    exact_phrase: Option<bool>,
    tag_filter: Option<String>,
    folder_filter: Option<String>,
    limit: Option<i64>,
) -> Result<Vec<SearchHit>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::search_notes_fts(
        &conn,
        &query,
        title_only.unwrap_or(false),
        exact_phrase.unwrap_or(false),
        tag_filter.as_deref(),
        folder_filter.as_deref(),
        limit.unwrap_or(50),
        true,
    )
}

#[tauri::command]
fn list_recent_searches(state: State<AppState>) -> Result<Vec<RecentSearchItem>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let mut stmt = conn
        .prepare("SELECT id, query, searched_at FROM recent_searches ORDER BY searched_at DESC LIMIT 12")
        .map_err(|e| format!("Recent searches query failed: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(RecentSearchItem {
                id: r.get(0)?,
                query: r.get(1)?,
                searched_at: r.get(2)?,
            })
        })
        .map_err(|e| format!("Recent searches map failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

#[tauri::command]
fn clear_recent_searches(state: State<AppState>) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    conn.execute("DELETE FROM recent_searches", [])
        .map_err(|e| format!("Failed clearing recent searches: {e}"))?;
    Ok(())
}

#[tauri::command]
fn get_note_relationships(
    state: State<AppState>,
    note_id: String,
) -> Result<NoteRelationships, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::get_note_relationships(&conn, &note_id)
}

#[tauri::command]
fn list_orphan_notes(state: State<AppState>) -> Result<Vec<NoteSummaryItem>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    notes_engine::list_orphan_notes(&conn)
}

#[tauri::command]
fn autocomplete_note_titles(
    state: State<AppState>,
    prefix: String,
) -> Result<Vec<NoteSummaryItem>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let pat = format!("%{}%", prefix.trim());
    let mut stmt = conn
        .prepare(
            "SELECT id, title, file_path
             FROM notes
             WHERE deleted_at IS NULL AND title LIKE ?1
             ORDER BY updated_at DESC
             LIMIT 10",
        )
        .map_err(|e| format!("Autocomplete query failed: {e}"))?;
    let rows = stmt
        .query_map(params![pat], |r| {
            Ok(NoteSummaryItem {
                id: r.get(0)?,
                title: r.get(1)?,
                file_path: r.get(2)?,
                reason: "Title match".to_string(),
            })
        })
        .map_err(|e| format!("Autocomplete map failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

#[tauri::command]
fn create_backup(state: State<AppState>) -> Result<BackupManifest, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    if !state.db_verified {
        return Err("SQLite database is unavailable".to_string());
    }
    backup_io::create_backup(&state.db_path, &state.vault_dir, &state.backups_dir)
}

#[tauri::command]
fn list_backups(state: State<AppState>) -> Result<Vec<BackupSummary>, String> {
    backup_io::list_backups(&state.backups_dir)
}

#[tauri::command]
fn verify_backup(state: State<AppState>, backup_name: String) -> Result<BackupManifest, String> {
    backup_io::verify_backup_dir(&state.backups_dir, &backup_name)
}

#[tauri::command]
fn restore_backup(
    state: State<AppState>,
    backup_name: String,
    confirm_restore: bool,
) -> Result<BackupManifest, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    backup_io::restore_backup(
        &state.db_path,
        &state.vault_dir,
        &state.backups_dir,
        &backup_name,
        confirm_restore,
    )
}

#[tauri::command]
fn import_markdown_files(
    state: State<AppState>,
    files: Vec<ImportMarkdownInput>,
) -> Result<ImportReport, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    Ok(backup_io::import_markdown_files(
        &conn,
        &state.vault_dir,
        files,
    ))
}

#[tauri::command]
fn export_notes(
    state: State<AppState>,
    note_ids: Option<Vec<String>>,
) -> Result<ExportReport, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    backup_io::export_notes(&conn, &state.backups_dir, note_ids)
}

#[tauri::command]
async fn check_ollama_status() -> OllamaStatus {
    let endpoint = match validated_local_ollama_url() {
        Ok(u) => u,
        Err(err) => {
            return OllamaStatus {
                running: false,
                endpoint: DEFAULT_OLLAMA_URL.to_string(),
                llm_model: DEFAULT_LLM_MODEL.to_string(),
                llm_available: false,
                embed_model: DEFAULT_EMBED_MODEL.to_string(),
                embed_available: false,
                installed_models: vec![],
                error: Some(err),
            };
        }
    };

    let client = match reqwest::Client::builder()
        .timeout(Duration::from_secs(3))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return OllamaStatus {
                running: false,
                endpoint,
                llm_model: DEFAULT_LLM_MODEL.to_string(),
                llm_available: false,
                embed_model: DEFAULT_EMBED_MODEL.to_string(),
                embed_available: false,
                installed_models: vec![],
                error: Some(format!("HTTP client error: {e}")),
            };
        }
    };

    match client.get(format!("{endpoint}/api/tags")).send().await {
        Ok(resp) if resp.status().is_success() => {
            let body: serde_json::Value = resp.json().await.unwrap_or_default();
            let models: Vec<String> = body["models"]
                .as_array()
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m["name"].as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default();

            let llm_ok = model_matches(&models, DEFAULT_LLM_MODEL);
            let embed_ok = model_matches(&models, DEFAULT_EMBED_MODEL);
            let mut missing = Vec::new();
            if !llm_ok {
                missing.push(DEFAULT_LLM_MODEL);
            }
            if !embed_ok {
                missing.push(DEFAULT_EMBED_MODEL);
            }

            OllamaStatus {
                running: true,
                endpoint,
                llm_model: DEFAULT_LLM_MODEL.to_string(),
                llm_available: llm_ok,
                embed_model: DEFAULT_EMBED_MODEL.to_string(),
                embed_available: embed_ok,
                installed_models: models,
                error: if missing.is_empty() {
                    None
                } else {
                    Some(format!("Missing local models: {}", missing.join(", ")))
                },
            }
        }
        Ok(resp) => OllamaStatus {
            running: false,
            endpoint,
            llm_model: DEFAULT_LLM_MODEL.to_string(),
            llm_available: false,
            embed_model: DEFAULT_EMBED_MODEL.to_string(),
            embed_available: false,
            installed_models: vec![],
            error: Some(format!("Ollama returned HTTP {}", resp.status())),
        },
        Err(_) => OllamaStatus {
            running: false,
            endpoint,
            llm_model: DEFAULT_LLM_MODEL.to_string(),
            llm_available: false,
            embed_model: DEFAULT_EMBED_MODEL.to_string(),
            embed_available: false,
            installed_models: vec![],
            error: Some("Ollama service is not running at http://127.0.0.1:11434".to_string()),
        },
    }
}

#[tauri::command]
async fn ollama_chat(prompt: String, model: Option<String>) -> Result<OllamaChatResult, String> {
    let trimmed = prompt.trim();
    if trimmed.is_empty() {
        return Err("Prompt cannot be empty".to_string());
    }
    if trimmed.len() > 8000 {
        return Err("Prompt exceeds 8000 character limit".to_string());
    }

    let endpoint = validated_local_ollama_url()?;
    let target_model = model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_LLM_MODEL)
        .to_string();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(60))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let payload = serde_json::json!({
        "model": target_model,
        "messages": [
            { "role": "user", "content": trimmed }
        ],
        "stream": false
    });

    let resp = client
        .post(format!("{endpoint}/api/chat"))
        .json(&payload)
        .send()
        .await
        .map_err(|_| "Cannot connect to local Ollama at http://127.0.0.1:11434".to_string())?;

    if !resp.status().is_success() {
        let status = resp.status();
        let detail = resp.text().await.unwrap_or_default();
        return Err(format!("Ollama chat failed ({status}): {detail}"));
    }

    let json: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid JSON response from Ollama: {e}"))?;
    let reply = json["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim()
        .to_string();
    if reply.is_empty() {
        return Err("Ollama returned an empty response".to_string());
    }

    Ok(OllamaChatResult {
        model: target_model,
        response: reply,
    })
}

#[tauri::command]
async fn ollama_embed(text: String, model: Option<String>) -> Result<OllamaEmbedResult, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("Input text cannot be empty".to_string());
    }
    if trimmed.len() > 8000 {
        return Err("Input text exceeds 8000 character limit".to_string());
    }

    let endpoint = validated_local_ollama_url()?;
    let target_model = model
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_EMBED_MODEL)
        .to_string();

    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let resp = client
        .post(format!("{endpoint}/api/embed"))
        .json(&serde_json::json!({ "model": target_model, "input": trimmed }))
        .send()
        .await
        .map_err(|_| "Cannot connect to local Ollama at http://127.0.0.1:11434".to_string())?;

    if !resp.status().is_success() {
        return Err(format!("Ollama embed failed ({})", resp.status()));
    }

    let body: serde_json::Value = resp
        .json()
        .await
        .map_err(|e| format!("Invalid embed JSON: {e}"))?;
    let vec: Vec<f64> = body["embeddings"][0]
        .as_array()
        .map(|arr| arr.iter().filter_map(|v| v.as_f64()).collect())
        .unwrap_or_default();

    if vec.is_empty() {
        return Err("Ollama returned an empty embedding vector".to_string());
    }

    Ok(OllamaEmbedResult {
        model: target_model,
        dimensions: vec.len(),
        sample: vec.into_iter().take(6).collect(),
    })
}

fn detect_whisper_internal(models_dir: &Path) -> WhisperStatus {
    let custom_bin = std::env::var("ORBYNOTES_WHISPER_BIN").ok().map(PathBuf::from);
    let mut extra_bins = Vec::new();
    if let Some(b) = custom_bin {
        extra_bins.push(b);
    }
    extra_bins.push(models_dir.join("whisper-cli.exe"));
    extra_bins.push(models_dir.join("whisper-cli"));
    extra_bins.push(models_dir.join("main.exe"));

    let exe = find_executable(&["whisper-cli", "whisper-cpp", "whisper"], &extra_bins);

    let custom_model = std::env::var("ORBYNOTES_WHISPER_MODEL").ok().map(PathBuf::from);
    let mut model_candidates = Vec::new();
    if let Some(m) = custom_model {
        model_candidates.push(m);
    }
    model_candidates.push(models_dir.join("ggml-tiny.bin"));
    model_candidates.push(models_dir.join("ggml-base.bin"));
    model_candidates.push(models_dir.join("whisper").join("ggml-base.bin"));

    let model = model_candidates.into_iter().find(|p| p.is_file());
    let install_instructions = "Build whisper.cpp (`whisper-cli`) and place multilingual `ggml-tiny.bin` (8GB RAM recommended) or `ggml-base.bin` in `OrbyNotes/models/`.".to_string();

    let (available, err) = match (&exe, &model) {
        (Some(_), Some(_)) => (true, None),
        (None, None) => (
            false,
            Some("whisper.cpp executable and multilingual model not found.".to_string()),
        ),
        (None, Some(_)) => (
            false,
            Some("whisper.cpp executable (whisper-cli) not found on PATH.".to_string()),
        ),
        (Some(_), None) => (
            false,
            Some("Multilingual Whisper model (ggml-tiny.bin / ggml-base.bin) not found.".to_string()),
        ),
    };

    WhisperStatus {
        available,
        executable_path: exe.map(|p| p.to_string_lossy().to_string()),
        model_path: model.map(|p| p.to_string_lossy().to_string()),
        multilingual_ready: available,
        supported_languages: vec!["en".to_string(), "hi".to_string()],
        error: err,
        install_instructions,
    }
}

#[tauri::command]
fn check_whisper_status(state: State<AppState>) -> WhisperStatus {
    detect_whisper_internal(&state.models_dir)
}

#[tauri::command]
fn transcribe_audio_file(
    state: State<AppState>,
    relative_audio_path: String,
    language: Option<String>,
) -> Result<String, String> {
    let status = detect_whisper_internal(&state.models_dir);
    if !status.available {
        return Err(status
            .error
            .unwrap_or_else(|| "Whisper.cpp is unavailable".to_string()));
    }
    let exe = status.executable_path.ok_or("Missing whisper executable")?;
    let model = status.model_path.ok_or("Missing whisper model")?;

    let lang = match language.as_deref().unwrap_or("auto") {
        "en" => "en",
        "hi" => "hi",
        "auto" => "auto",
        _ => return Err("Unsupported language; allowed: en, hi, auto".to_string()),
    };

    let audio_path =
        notes_engine::resolve_inside_dir(&state.vault_dir, Path::new(relative_audio_path.trim()))?;
    if !audio_path.is_file() {
        return Err("Audio file not found inside vault directory".to_string());
    }

    let output = Command::new(&exe)
        .arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&audio_path)
        .arg("-l")
        .arg(lang)
        .arg("-nt")
        .output()
        .map_err(|e| format!("Failed executing whisper.cpp: {e}"))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(format!("whisper.cpp exited with error: {stderr}"));
    }

    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if text.is_empty() {
        return Err("whisper.cpp produced empty transcription output".to_string());
    }
    Ok(text)
}

#[derive(Debug, Serialize)]
pub struct BatchOcrSummary {
    pub document_id: String,
    pub processed_pages: usize,
    pub cancelled: bool,
    pub total_time_ms: u128,
}

#[tauri::command]
fn check_ocr_status() -> OcrStatus {
    ocr_engine::detect_ocr_status()
}

#[tauri::command]
fn get_ocr_languages() -> Vec<String> {
    ocr_engine::detect_ocr_status().languages
}

#[tauri::command]
fn extract_text_from_image(
    state: State<AppState>,
    page_id: String,
    language: Option<String>,
    psm: Option<u8>,
) -> Result<OcrExtractionResult, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::run_ocr_for_page(
        &conn,
        &state.doc_dirs,
        &page_id,
        language.as_deref().unwrap_or("eng+hin"),
        psm.unwrap_or(6),
    )
}

#[tauri::command]
fn extract_text_from_pdf_page(
    state: State<AppState>,
    document_id: String,
    page_number: i64,
    png_base64: String,
    extracted_pdf_text: Option<String>,
    force_ocr: Option<bool>,
    language: Option<String>,
    psm: Option<u8>,
) -> Result<DocumentPageView, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;

    let usable_text = extracted_pdf_text
        .as_deref()
        .map(str::trim)
        .filter(|t| t.len() >= 20 && !force_ocr.unwrap_or(false));

    let page = documents_engine::upsert_pdf_page_render(
        &conn,
        &state.doc_dirs,
        &document_id,
        page_number,
        &png_base64,
        usable_text,
    )?;

    if usable_text.is_none() {
        let _ = documents_engine::run_ocr_for_page(
            &conn,
            &state.doc_dirs,
            &page.id,
            language.as_deref().unwrap_or("eng+hin"),
            psm.unwrap_or(6),
        )?;
    }

    let detail = documents_engine::get_document_detail(&conn, &document_id)?;
    detail
        .pages
        .into_iter()
        .find(|p| p.id == page.id)
        .ok_or_else(|| "PDF page missing after OCR".to_string())
}

#[tauri::command]
fn process_document_ocr(
    state: State<AppState>,
    document_id: String,
    page_ids: Option<Vec<String>>,
    language: Option<String>,
    psm: Option<u8>,
) -> Result<BatchOcrSummary, String> {
    state.ocr_cancel_flag.store(false, Ordering::SeqCst);
    let t0 = std::time::Instant::now();
    let lang = language.as_deref().unwrap_or("eng+hin");
    let mode = psm.unwrap_or(6);

    let target_ids: Vec<String> = {
        let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
        let conn = open_db(&state)?;
        let detail = documents_engine::get_document_detail(&conn, &document_id)?;
        match page_ids {
            Some(list) if !list.is_empty() => list,
            _ => detail.pages.into_iter().map(|p| p.id).collect(),
        }
    };

    let mut processed = 0usize;
    let mut cancelled = false;
    for pid in target_ids {
        if state.ocr_cancel_flag.load(Ordering::SeqCst) {
            cancelled = true;
            break;
        }
        let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
        let conn = open_db(&state)?;
        documents_engine::run_ocr_for_page(&conn, &state.doc_dirs, &pid, lang, mode)?;
        processed += 1;
    }

    Ok(BatchOcrSummary {
        document_id,
        processed_pages: processed,
        cancelled,
        total_time_ms: t0.elapsed().as_millis(),
    })
}

#[tauri::command]
fn cancel_ocr_processing(state: State<AppState>) {
    state.ocr_cancel_flag.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn list_documents(state: State<AppState>) -> Result<Vec<DocumentRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::list_documents(&conn)
}

#[tauri::command]
fn get_document_detail(state: State<AppState>, document_id: String) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::get_document_detail(&conn, &document_id)
}

#[tauri::command]
fn import_document_images(
    state: State<AppState>,
    paths: Vec<String>,
    title: Option<String>,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::import_image_paths(&conn, &state.doc_dirs, paths, title.as_deref())
}

#[tauri::command]
fn import_image_bytes(
    state: State<AppState>,
    document_id: Option<String>,
    title: Option<String>,
    filename: String,
    base64_data: String,
    doc_type: String,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::import_image_bytes(
        &conn,
        &state.doc_dirs,
        document_id.as_deref(),
        title.as_deref(),
        &filename,
        &base64_data,
        &doc_type,
    )
}

#[tauri::command]
fn import_pdf_document(
    state: State<AppState>,
    path: String,
    page_count: Option<i64>,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::import_pdf_path(&conn, &state.doc_dirs, &path, page_count.unwrap_or(0))
}

#[tauri::command]
fn import_pdf_bytes(
    state: State<AppState>,
    filename: String,
    base64_data: String,
    page_count: Option<i64>,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::import_pdf_bytes(
        &conn,
        &state.doc_dirs,
        &filename,
        &base64_data,
        page_count.unwrap_or(0),
    )
}

#[tauri::command]
fn upsert_pdf_page_render(
    state: State<AppState>,
    document_id: String,
    page_number: i64,
    png_base64: String,
    extracted_pdf_text: Option<String>,
) -> Result<DocumentPageView, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::upsert_pdf_page_render(
        &conn,
        &state.doc_dirs,
        &document_id,
        page_number,
        &png_base64,
        extracted_pdf_text.as_deref(),
    )
}

#[tauri::command]
fn detect_document_corners(
    state: State<AppState>,
    page_id: String,
) -> Result<DocumentDetectResult, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let orig_rel: String = conn
        .query_row(
            "SELECT original_image_path FROM document_pages WHERE id = ?1",
            params![page_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| "Page not found".to_string())?;
    let abs = notes_engine::resolve_inside_dir(&state.doc_dirs.root, Path::new(&orig_rel))?;
    image_cv::detect_document_bounds(&abs)
}

#[tauri::command]
fn apply_page_processing(
    state: State<AppState>,
    page_id: String,
    options: PageProcessOptions,
) -> Result<DocumentPageView, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::apply_page_processing(&conn, &state.doc_dirs, &page_id, &options)
}

#[tauri::command]
fn remove_document_page(
    state: State<AppState>,
    document_id: String,
    page_id: String,
    confirm: bool,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::remove_page(&conn, &document_id, &page_id, confirm)
}

#[tauri::command]
fn reorder_document_pages(
    state: State<AppState>,
    document_id: String,
    ordered_page_ids: Vec<String>,
) -> Result<DocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::reorder_pages(&conn, &document_id, ordered_page_ids)
}

#[tauri::command]
fn retake_document_page(
    state: State<AppState>,
    page_id: String,
    png_base64: String,
) -> Result<DocumentPageView, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::retake_page_image(&conn, &state.doc_dirs, &page_id, &png_base64)
}

#[tauri::command]
fn save_ocr_correction(
    state: State<AppState>,
    page_id: String,
    corrected_text: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::save_ocr_correction(&conn, &page_id, &corrected_text)
}

#[tauri::command]
fn save_ocr_as_note(
    state: State<AppState>,
    document_id: String,
    note_title: Option<String>,
) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::save_ocr_as_new_note(&conn, &state.vault_dir, &document_id, note_title.as_deref())
}

#[tauri::command]
fn append_ocr_to_note(
    state: State<AppState>,
    document_id: String,
    note_id: String,
    confirm_append: bool,
) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::append_ocr_to_existing_note(
        &conn,
        &state.vault_dir,
        &document_id,
        &note_id,
        confirm_append,
    )
}

#[tauri::command]
fn link_document_to_note(
    state: State<AppState>,
    note_id: String,
    document_id: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::link_document_to_note(&conn, &note_id, &document_id)
}

#[tauri::command]
fn get_note_linked_documents(
    state: State<AppState>,
    note_id: String,
) -> Result<Vec<DocumentRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let mut stmt = conn
        .prepare(
            "SELECT d.id, d.title, d.original_file_path, d.document_type, d.page_count, d.created_at, d.updated_at
             FROM documents d
             JOIN note_documents nd ON nd.document_id = d.id
             WHERE nd.note_id = ?1
             ORDER BY d.updated_at DESC",
        )
        .map_err(|e| format!("Linked docs query failed: {e}"))?;
    let rows = stmt
        .query_map(params![note_id.trim()], |r| {
            Ok(DocumentRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                original_file_path: r.get(2)?,
                document_type: r.get(3)?,
                page_count: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| format!("Linked docs map failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

#[tauri::command]
fn search_ocr_documents(
    state: State<AppState>,
    query: String,
    limit: Option<i64>,
) -> Result<Vec<OcrSearchHit>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::search_ocr_documents(&conn, &query, limit.unwrap_or(30))
}

#[tauri::command]
fn read_document_image(
    state: State<AppState>,
    page_id: String,
    variant: String,
) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::read_page_image_data_url(&conn, &state.doc_dirs, &page_id, &variant)
}

#[tauri::command]
fn read_document_pdf(state: State<AppState>, document_id: String) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    documents_engine::read_pdf_base64(&conn, &state.doc_dirs, &document_id)
}

#[tauri::command]
fn get_available_whisper_models(state: State<AppState>) -> Vec<WhisperModelInfo> {
    audio_engine::get_available_whisper_models(&state.models_dir)
}

#[tauri::command]
fn get_transcription_status(state: State<AppState>) -> TranscriptionStatusSnapshot {
    let running = state.whisper_in_flight.load(Ordering::SeqCst);
    let active_recording_id = state
        .whisper_active_recording
        .lock()
        .ok()
        .and_then(|g| g.clone());
    let last_error = state
        .whisper_last_error
        .lock()
        .ok()
        .and_then(|g| g.clone());
    TranscriptionStatusSnapshot {
        running,
        active_recording_id,
        active_job_id: None,
        last_error,
    }
}

#[tauri::command]
fn cancel_transcription(state: State<AppState>) {
    state.whisper_cancel_flag.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn save_recording_wav(
    state: State<AppState>,
    title: Option<String>,
    wav_base64: String,
    duration_ms: Option<i64>,
) -> Result<RecordingDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::save_recording_wav(
        &conn,
        &state.audio_dirs,
        title.as_deref(),
        &wav_base64,
        duration_ms,
    )
}

#[tauri::command]
fn save_temp_recovery_wav(state: State<AppState>, wav_base64: String) -> Result<(), String> {
    let raw_b64 = wav_base64.split(',').next_back().unwrap_or(&wav_base64);
    let bytes = base64::Engine::decode(&base64::engine::general_purpose::STANDARD, raw_b64.trim())
        .map_err(|e| format!("Invalid temp audio payload: {e}"))?;
    let tmp_file = state.audio_dirs.temp.join("active_recovery.wav");
    fs::write(&tmp_file, bytes).map_err(|e| format!("Failed writing temp recovery WAV: {e}"))?;
    Ok(())
}

#[tauri::command]
fn clear_temp_recovery_wav(state: State<AppState>) {
    let tmp_file = state.audio_dirs.temp.join("active_recovery.wav");
    if tmp_file.is_file() {
        let _ = fs::remove_file(tmp_file);
    }
}

#[tauri::command]
fn list_recordings(state: State<AppState>) -> Result<Vec<RecordingRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::list_recordings(&conn)
}

#[tauri::command]
fn get_recording_detail(
    state: State<AppState>,
    recording_id: String,
) -> Result<RecordingDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::get_recording_detail(&conn, &recording_id)
}

#[tauri::command]
fn rename_recording(
    state: State<AppState>,
    recording_id: String,
    new_title: String,
) -> Result<RecordingRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::rename_recording(&conn, &recording_id, &new_title)
}

#[tauri::command]
fn delete_recording(
    state: State<AppState>,
    recording_id: String,
    confirm_delete: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::delete_recording(&conn, &recording_id, confirm_delete)
}

#[tauri::command]
fn read_recording_audio(state: State<AppState>, recording_id: String) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::read_recording_data_url(&conn, &state.audio_dirs, &recording_id)
}

#[tauri::command]
fn transcribe_audio(
    state: State<AppState>,
    recording_id: String,
    language: Option<String>,
    model_name: Option<String>,
    confirm_replace_edits: Option<bool>,
) -> Result<RecordingDetail, String> {
    if state
        .whisper_in_flight
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Another local transcription job is already running (limited to 1 concurrent job for 8GB RAM).".to_string());
    }
    state.whisper_cancel_flag.store(false, Ordering::SeqCst);
    if let Ok(mut g) = state.whisper_active_recording.lock() {
        *g = Some(recording_id.clone());
    }
    if let Ok(mut g) = state.whisper_last_error.lock() {
        *g = None;
    }

    let status = detect_whisper_internal(&state.models_dir);
    let result = if let Some(exe) = status.executable_path {
        let _guard = state.db_lock.lock().map_err(|_| "Database lock error");
        match _guard {
            Ok(_) => match open_db(&state) {
                Ok(conn) => audio_engine::run_whisper_transcription(
                    &conn,
                    &state.audio_dirs,
                    &state.models_dir,
                    &exe,
                    &recording_id,
                    language.as_deref().unwrap_or("auto"),
                    model_name.as_deref(),
                    confirm_replace_edits.unwrap_or(false),
                    &state.whisper_cancel_flag,
                ),
                Err(e) => Err(e),
            },
            Err(e) => Err(e.to_string()),
        }
    } else {
        Err(status
            .error
            .unwrap_or_else(|| "whisper-cli executable not found".to_string()))
    };

    state.whisper_in_flight.store(false, Ordering::SeqCst);
    if let Ok(mut g) = state.whisper_active_recording.lock() {
        *g = None;
    }
    if let Err(ref err) = result {
        if let Ok(mut g) = state.whisper_last_error.lock() {
            *g = Some(err.clone());
        }
    }
    result
}

#[tauri::command]
fn update_transcript_segment(
    state: State<AppState>,
    segment_id: String,
    corrected_text: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::update_transcript_segment(&conn, &segment_id, &corrected_text)
}

#[tauri::command]
fn merge_transcript_segments(
    state: State<AppState>,
    recording_id: String,
    first_segment_id: String,
    second_segment_id: String,
) -> Result<RecordingDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::merge_transcript_segments(
        &conn,
        &recording_id,
        &first_segment_id,
        &second_segment_id,
    )
}

#[tauri::command]
fn split_transcript_segment(
    state: State<AppState>,
    segment_id: String,
    split_char_index: usize,
) -> Result<RecordingDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::split_transcript_segment(&conn, &segment_id, split_char_index)
}

#[tauri::command]
fn save_transcript_as_note(
    state: State<AppState>,
    recording_id: String,
    note_title: Option<String>,
    summary_draft: Option<String>,
) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::save_transcript_as_note(
        &conn,
        &state.vault_dir,
        &recording_id,
        note_title.as_deref(),
        summary_draft.as_deref(),
    )
}

#[tauri::command]
fn append_transcript_to_note(
    state: State<AppState>,
    recording_id: String,
    note_id: String,
    summary_draft: Option<String>,
    confirm_append: bool,
) -> Result<NoteRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::append_transcript_to_note(
        &conn,
        &state.vault_dir,
        &recording_id,
        &note_id,
        summary_draft.as_deref(),
        confirm_append,
    )
}

#[tauri::command]
fn link_recording_to_note(
    state: State<AppState>,
    note_id: String,
    recording_id: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::link_recording_to_note(&conn, &note_id, &recording_id)
}

#[tauri::command]
fn get_note_linked_recordings(
    state: State<AppState>,
    note_id: String,
) -> Result<Vec<RecordingRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.title, r.file_path, r.audio_format, r.sample_rate, r.channels, r.duration_ms, r.file_size, r.created_at, r.updated_at, r.deleted_at
             FROM recordings r
             JOIN note_recordings nr ON nr.recording_id = r.id
             WHERE nr.note_id = ?1 AND r.deleted_at IS NULL
             ORDER BY r.updated_at DESC",
        )
        .map_err(|e| format!("Linked recordings query failed: {e}"))?;
    let rows = stmt
        .query_map(params![note_id.trim()], |r| {
            Ok(RecordingRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                file_path: r.get(2)?,
                audio_format: r.get(3)?,
                sample_rate: r.get(4)?,
                channels: r.get(5)?,
                duration_ms: r.get(6)?,
                file_size: r.get(7)?,
                created_at: r.get(8)?,
                updated_at: r.get(9)?,
                deleted_at: r.get(10)?,
            })
        })
        .map_err(|e| format!("Linked recordings map failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

#[tauri::command]
fn search_transcripts(
    state: State<AppState>,
    query: String,
    limit: Option<i64>,
) -> Result<Vec<TranscriptSearchHit>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    audio_engine::search_transcripts(&conn, &query, limit.unwrap_or(30))
}

#[tauri::command]
async fn ai_assist_transcript(
    state: State<'_, AppState>,
    recording_id: String,
    task: String,
) -> Result<OllamaChatResult, String> {
    // 8GB RAM Rule: never run Whisper and Ollama simultaneously
    if state.whisper_in_flight.load(Ordering::SeqCst) {
        return Err("Cannot run local Ollama while Whisper transcription is active (8GB RAM protection). Wait or cancel transcription first.".to_string());
    }

    let transcript_text: String = {
        let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
        let conn = open_db(&state)?;
        let detail = audio_engine::get_recording_detail(&conn, &recording_id)?;
        detail
            .segments
            .iter()
            .map(|s| {
                let txt = if s.corrected_text.trim().is_empty() {
                    s.original_text.trim()
                } else {
                    s.corrected_text.trim()
                };
                format!("[{}] {}", audio_engine::format_timestamp_mmss(s.start_ms), txt)
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    if transcript_text.trim().is_empty() {
        return Err("Transcript is empty. Transcribe or add segments first.".to_string());
    }

    let instruction = match task.as_str() {
        "summarize" => "Provide a concise, well-structured summary of this voice transcript.",
        "key_points" => "Extract the key points as concise Markdown bullet points.",
        "action_items" => "Extract concrete action items / follow-up tasks as a Markdown checklist (- [ ]).",
        "revision_notes" => "Convert this transcript into clean student revision notes with headings and bullet points.",
        "qa_pairs" => "Generate 5 study Question-Answer pairs strictly grounded in this transcript.",
        "structured_notes" => "Convert this lecture transcript into structured Markdown study notes.",
        _ => return Err("Unsupported AI voice assistant task".to_string()),
    };

    let clipped: String = transcript_text.chars().take(6500).collect();
    let prompt = format!(
        "{instruction}\nUse ONLY facts present in the transcript below.\n\nTRANSCRIPT:\n{clipped}"
    );
    ollama_chat(prompt, None).await
}

fn check_8gb_ai_concurrency(state: &AppState) -> Result<(), String> {
    if state.whisper_in_flight.load(Ordering::SeqCst) {
        return Err("Whisper transcription is currently running. To protect 8GB RAM, wait or cancel transcription before running Ollama.".to_string());
    }
    Ok(())
}

#[tauri::command]
fn get_indexing_status(state: State<AppState>) -> Result<IndexingStatusSummary, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    rag_indexer::get_indexing_status(
        &conn,
        DEFAULT_EMBED_MODEL,
        state.rag_indexing_paused.load(Ordering::SeqCst),
        state.rag_indexing_running.load(Ordering::SeqCst),
    )
}

#[tauri::command]
fn list_knowledge_sources(state: State<AppState>) -> Result<Vec<KnowledgeSourceItem>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    rag_indexer::list_knowledge_sources(&conn)
}

#[tauri::command]
async fn index_knowledge_base(
    state: State<'_, AppState>,
    target_source_id: Option<String>,
    retry_failed_only: Option<bool>,
    chunk_size_tokens: Option<usize>,
    chunk_overlap_tokens: Option<usize>,
) -> Result<IndexRunReport, String> {
    check_8gb_ai_concurrency(&state)?;
    if state
        .rag_indexing_running
        .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
        .is_err()
    {
        return Err("Knowledge indexing is already running.".to_string());
    }
    state.rag_indexing_paused.store(false, Ordering::SeqCst);
    state.rag_indexing_cancel.store(false, Ordering::SeqCst);

    let endpoint = validated_local_ollama_url()?;
    let config = ChunkConfig {
        chunk_size_tokens: chunk_size_tokens.unwrap_or(480),
        chunk_overlap_tokens: chunk_overlap_tokens.unwrap_or(64),
    };

    let res = rag_indexer::run_incremental_indexing(
        &state.db_path,
        &endpoint,
        DEFAULT_EMBED_MODEL,
        &config,
        target_source_id.as_deref(),
        retry_failed_only.unwrap_or(false),
        &state.rag_indexing_paused,
        &state.rag_indexing_cancel,
    )
    .await;

    state.rag_indexing_running.store(false, Ordering::SeqCst);
    res
}

#[tauri::command]
fn pause_indexing(state: State<AppState>) {
    state.rag_indexing_paused.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn resume_indexing(state: State<AppState>) {
    state.rag_indexing_paused.store(false, Ordering::SeqCst);
}

#[tauri::command]
fn cancel_indexing(state: State<AppState>) {
    state.rag_indexing_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
fn remove_deleted_from_index(state: State<AppState>) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    rag_indexer::remove_deleted_sources_from_index(&conn)
}

#[tauri::command]
fn rebuild_knowledge_index(
    state: State<AppState>,
    confirm_rebuild: bool,
) -> Result<(), String> {
    if !confirm_rebuild {
        return Err("REBUILD_CONFIRMATION_REQUIRED: Confirm before clearing and rebuilding the knowledge index.".to_string());
    }
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    conn.execute("DELETE FROM knowledge_sources", [])
        .map_err(|e| format!("Failed clearing knowledge_sources: {e}"))?;
    Ok(())
}

#[tauri::command]
async fn search_knowledge_base(
    state: State<'_, AppState>,
    params: HybridSearchParams,
) -> Result<HybridSearchResponse, String> {
    let endpoint = validated_local_ollama_url()?;
    rag_engine::execute_hybrid_search(&state.db_path, &endpoint, DEFAULT_EMBED_MODEL, &params).await
}

#[tauri::command]
async fn retrieve_sources(
    state: State<'_, AppState>,
    query: String,
    top_k: Option<usize>,
) -> Result<Vec<RetrievedSourceChunk>, String> {
    let endpoint = validated_local_ollama_url()?;
    let params = HybridSearchParams {
        query,
        mode: "hybrid".to_string(),
        source_type: None,
        folder: None,
        tag: None,
        top_k: top_k.unwrap_or(5),
        semantic_weight: 1.2,
        keyword_weight: 1.0,
        min_score: 0.2,
    };
    let resp = rag_engine::execute_hybrid_search(&state.db_path, &endpoint, DEFAULT_EMBED_MODEL, &params).await?;
    Ok(resp.results)
}

#[tauri::command]
async fn ask_knowledge_base(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    question: String,
    mode: Option<String>,
    source_type: Option<String>,
    folder: Option<String>,
    tag: Option<String>,
    top_k: Option<usize>,
    semantic_weight: Option<f64>,
    keyword_weight: Option<f64>,
    min_score: Option<f64>,
) -> Result<RagAnswerResponse, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;

    let search_params = HybridSearchParams {
        query: question.clone(),
        mode: mode.unwrap_or_else(|| "hybrid".to_string()),
        source_type,
        folder,
        tag,
        top_k: top_k.unwrap_or(5),
        semantic_weight: semantic_weight.unwrap_or(1.2),
        keyword_weight: keyword_weight.unwrap_or(1.0),
        min_score: min_score.unwrap_or(0.22),
    };

    rag_engine::ask_knowledge_base(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        DEFAULT_EMBED_MODEL,
        conversation_id.as_deref(),
        &question,
        &search_params,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
fn cancel_rag_generation(state: State<AppState>) {
    state.rag_generation_cancel.store(true, Ordering::SeqCst);
}

#[tauri::command]
async fn summarize_source(
    state: State<'_, AppState>,
    source_id: String,
) -> Result<String, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    rag_engine::run_knowledge_tool(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        "summarize",
        vec![source_id],
        None,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn summarize_collection(
    state: State<'_, AppState>,
    source_ids: Vec<String>,
) -> Result<String, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    rag_engine::run_knowledge_tool(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        "compare",
        source_ids,
        None,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn run_knowledge_tool(
    state: State<'_, AppState>,
    task: String,
    source_ids: Vec<String>,
    target_language: Option<String>,
) -> Result<String, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    rag_engine::run_knowledge_tool(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &task,
        source_ids,
        target_language.as_deref(),
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn get_related_content(
    state: State<'_, AppState>,
    source_id: String,
    top_k: Option<usize>,
) -> Result<Vec<RetrievedSourceChunk>, String> {
    let endpoint = validated_local_ollama_url()?;
    let title_and_excerpt: Option<(String, String)> = {
        let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
        let conn = open_db(&state)?;
        conn.query_row(
            "SELECT ks.title, COALESCE((SELECT kc.content FROM knowledge_chunks kc WHERE kc.source_id = ks.id ORDER BY kc.chunk_index LIMIT 1), '')
             FROM knowledge_sources ks WHERE ks.source_id = ?1 OR ks.id = ?1 LIMIT 1",
            params![source_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .ok()
    };

    let Some((title, excerpt)) = title_and_excerpt else {
        return Ok(Vec::new());
    };

    let query_text: String = format!("{title} {}", excerpt.chars().take(300).collect::<String>());
    let search_params = HybridSearchParams {
        query: query_text,
        mode: "hybrid".to_string(),
        source_type: None,
        folder: None,
        tag: None,
        top_k: top_k.unwrap_or(6) + 2,
        semantic_weight: 1.5,
        keyword_weight: 0.6,
        min_score: 0.25,
    };
    let resp = rag_engine::execute_hybrid_search(&state.db_path, &endpoint, DEFAULT_EMBED_MODEL, &search_params).await?;
    Ok(resp
        .results
        .into_iter()
        .filter(|r| r.source_id != source_id && r.source_row_id != source_id)
        .take(top_k.unwrap_or(5))
        .collect())
}

#[tauri::command]
fn list_conversations(state: State<AppState>) -> Result<Vec<ConversationRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    rag_engine::list_conversations(&conn)
}

#[tauri::command]
fn create_conversation(
    state: State<AppState>,
    title: Option<String>,
) -> Result<ConversationRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let clean_title = title
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("New Conversation")
        .to_string();
    conn.execute(
        "INSERT INTO conversations (id, title, created_at, updated_at) VALUES (?1, ?2, ?3, ?3)",
        params![id, clean_title, now],
    )
    .map_err(|e| format!("Failed creating conversation: {e}"))?;
    Ok(ConversationRecord {
        id,
        title: clean_title,
        created_at: now.clone(),
        updated_at: now,
    })
}

#[tauri::command]
fn rename_conversation(
    state: State<AppState>,
    conversation_id: String,
    new_title: String,
) -> Result<(), String> {
    let clean = new_title.trim();
    if clean.is_empty() {
        return Err("Conversation title cannot be empty".to_string());
    }
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    conn.execute(
        "UPDATE conversations SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![clean, now_iso(), conversation_id.trim()],
    )
    .map_err(|e| format!("Failed renaming conversation: {e}"))?;
    Ok(())
}

#[tauri::command]
fn delete_conversation(
    state: State<AppState>,
    conversation_id: String,
    confirm: bool,
) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a conversation requires confirmation".to_string());
    }
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    conn.execute(
        "DELETE FROM conversations WHERE id = ?1",
        params![conversation_id.trim()],
    )
    .map_err(|e| format!("Failed deleting conversation: {e}"))?;
    Ok(())
}

#[tauri::command]
fn list_chat_messages(
    state: State<AppState>,
    conversation_id: String,
) -> Result<Vec<ChatMessageRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    rag_engine::list_chat_messages_hydrated(&conn, &conversation_id)
}

#[tauri::command]
fn clear_conversation_messages(
    state: State<AppState>,
    conversation_id: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    conn.execute(
        "DELETE FROM chat_messages WHERE conversation_id = ?1",
        params![conversation_id.trim()],
    )
    .map_err(|e| format!("Failed clearing messages: {e}"))?;
    Ok(())
}

#[tauri::command]
fn get_internet_policy(state: State<AppState>) -> Result<InternetPolicyStatus, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    Ok(hybrid_research::get_internet_policy(&conn))
}

#[tauri::command]
fn set_internet_policy(
    state: State<AppState>,
    enabled: bool,
) -> Result<InternetPolicyStatus, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    hybrid_research::set_internet_policy(&conn, enabled)
}

#[tauri::command]
async fn run_hybrid_research(
    state: State<'_, AppState>,
    conversation_id: Option<String>,
    question: String,
    use_internet: bool,
    session_consent_granted: bool,
    mode: Option<String>,
    source_type: Option<String>,
    folder: Option<String>,
    tag: Option<String>,
    top_k: Option<usize>,
    semantic_weight: Option<f32>,
    keyword_weight: Option<f32>,
    min_score: Option<f32>,
) -> Result<HybridResearchResponse, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;

    let search_params = HybridSearchParams {
        query: question.clone(),
        mode: mode.unwrap_or_else(|| "hybrid".to_string()),
        source_type,
        folder,
        tag,
        top_k: top_k.unwrap_or(5),
        semantic_weight: semantic_weight.unwrap_or(1.2),
        keyword_weight: keyword_weight.unwrap_or(1.0),
        min_score: min_score.unwrap_or(0.22),
    };

    hybrid_research::run_hybrid_research(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        DEFAULT_EMBED_MODEL,
        conversation_id.as_deref(),
        &question,
        use_internet,
        session_consent_granted,
        &search_params,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
fn import_external_source_as_note(
    state: State<AppState>,
    result: ExternalWebResult,
    query_used: String,
    confirm_import: bool,
) -> Result<(NoteRecord, ExternalKnowledgeImportRecord), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    hybrid_research::import_external_source_as_note(
        &conn,
        &state.vault_dir,
        &result,
        &query_used,
        confirm_import,
    )
}

#[tauri::command]
fn list_imported_external_knowledge(
    state: State<AppState>,
) -> Result<Vec<ExternalKnowledgeImportRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    hybrid_research::list_imported_external_knowledge(&conn)
}

#[tauri::command]
fn delete_imported_external_knowledge(
    state: State<AppState>,
    import_id: String,
    confirm_delete: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    hybrid_research::delete_imported_external_knowledge(
        &conn,
        &state.vault_dir,
        &import_id,
        confirm_delete,
    )
}

// ================================ PHASE 5: SMART STUDY ENGINE ================================

#[tauri::command]
fn study_list_subjects(state: State<AppState>) -> Result<Vec<SubjectRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_subjects(&conn)
}

#[tauri::command]
fn study_create_subject(
    state: State<AppState>,
    exam_template: String,
    name: String,
    description: String,
    color: Option<String>,
) -> Result<SubjectRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::create_subject(&conn, &exam_template, &name, &description, color.as_deref())
}

#[tauri::command]
fn study_delete_subject(
    state: State<AppState>,
    subject_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::delete_subject(&conn, &subject_id, confirm)
}

#[tauri::command]
fn study_seed_syllabus_template(
    state: State<AppState>,
    template_name: String,
) -> Result<Vec<SubjectRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::seed_syllabus_template(&conn, &template_name)
}

#[tauri::command]
fn study_list_syllabus_nodes(
    state: State<AppState>,
    subject_id: Option<String>,
) -> Result<Vec<SyllabusNodeRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_syllabus_nodes(&conn, subject_id.as_deref())
}

#[tauri::command]
fn study_create_syllabus_node(
    state: State<AppState>,
    subject_id: String,
    parent_id: Option<String>,
    level_type: String,
    title: String,
    target_hours: Option<f64>,
) -> Result<SyllabusNodeRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::create_syllabus_node(
        &conn,
        &subject_id,
        parent_id.as_deref(),
        &level_type,
        &title,
        target_hours,
    )
}

#[tauri::command]
fn study_update_syllabus_node(
    state: State<AppState>,
    node_id: String,
    title: Option<String>,
    status: Option<String>,
    target_hours: Option<f64>,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::update_syllabus_node(&conn, &node_id, title.as_deref(), status.as_deref(), target_hours)
}

#[tauri::command]
fn study_delete_syllabus_node(
    state: State<AppState>,
    node_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::delete_syllabus_node(&conn, &node_id, confirm)
}

#[tauri::command]
fn study_import_syllabus_json(
    state: State<AppState>,
    raw_json: String,
) -> Result<SubjectRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::import_syllabus_json(&conn, &raw_json)
}

#[tauri::command]
fn study_link_entity(
    state: State<AppState>,
    syllabus_node_id: String,
    entity_type: String,
    entity_id: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::link_entity_to_syllabus(&conn, &syllabus_node_id, &entity_type, &entity_id)
}

#[tauri::command]
fn study_list_syllabus_links(
    state: State<AppState>,
    syllabus_node_id: String,
) -> Result<Vec<SyllabusLinkRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_syllabus_links(&conn, &syllabus_node_id)
}

#[tauri::command]
fn study_create_flashcard(
    state: State<AppState>,
    input: CreateFlashcardInput,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::create_flashcard(&conn, input)
}

#[tauri::command]
fn study_bulk_create_flashcards(
    state: State<AppState>,
    items: Vec<CreateFlashcardInput>,
) -> Result<BulkCreateFlashcardsReport, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::bulk_create_flashcards(&conn, items)
}

#[tauri::command]
fn study_approve_draft_flashcards(
    state: State<AppState>,
    card_ids: Vec<String>,
) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::approve_draft_flashcards(&conn, &card_ids)
}

#[tauri::command]
fn study_update_flashcard(
    state: State<AppState>,
    card_id: String,
    front: String,
    back: String,
    explanation: String,
    tags_csv: String,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    language: Option<String>,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::update_flashcard(
        &conn,
        &card_id,
        &front,
        &back,
        &explanation,
        &tags_csv,
        subject_id.as_deref(),
        syllabus_node_id.as_deref(),
        language.as_deref(),
    )
}

#[tauri::command]
fn study_set_flashcard_archived(
    state: State<AppState>,
    card_id: String,
    archived: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::set_flashcard_archived(&conn, &card_id, archived)
}

#[tauri::command]
fn study_delete_flashcard(
    state: State<AppState>,
    card_id: String,
    permanent: bool,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::delete_flashcard(&conn, &card_id, permanent, confirm)
}

#[tauri::command]
fn study_restore_flashcard(
    state: State<AppState>,
    card_id: String,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::restore_flashcard(&conn, &card_id)
}

#[tauri::command]
fn study_search_flashcards(
    state: State<AppState>,
    filter: FlashcardSearchFilter,
) -> Result<Vec<FlashcardRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::search_flashcards(&conn, &filter)
}

#[tauri::command]
fn study_export_flashcards_json(
    state: State<AppState>,
    subject_id: Option<String>,
) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::export_flashcards_json(&conn, subject_id.as_deref())
}

#[tauri::command]
fn study_import_flashcards_json(
    state: State<AppState>,
    raw_json: String,
    subject_id: Option<String>,
) -> Result<BulkCreateFlashcardsReport, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::import_flashcards_json(&conn, &raw_json, subject_id.as_deref())
}

#[tauri::command]
fn study_get_due_flashcards(
    state: State<AppState>,
    tz_offset_mins: i32,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    include_new: bool,
    limit: Option<usize>,
) -> Result<Vec<FlashcardRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::get_due_flashcards(
        &conn,
        tz_offset_mins,
        subject_id.as_deref(),
        syllabus_node_id.as_deref(),
        include_new,
        limit.unwrap_or(50),
    )
}

#[tauri::command]
fn study_review_flashcard(
    state: State<AppState>,
    card_id: String,
    rating: String,
    session_id: Option<String>,
    tz_offset_mins: i32,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    study_engine::review_flashcard(&mut conn, &card_id, &rating, session_id.as_deref(), tz_offset_mins)
}

#[tauri::command]
fn study_manual_reschedule_flashcard(
    state: State<AppState>,
    card_id: String,
    due_at_iso: String,
    new_state: Option<String>,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::manual_reschedule_flashcard(&conn, &card_id, &due_at_iso, new_state.as_deref())
}

#[tauri::command]
fn study_reset_flashcard_history(
    state: State<AppState>,
    card_id: String,
    confirm_reset: bool,
) -> Result<FlashcardRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    study_engine::reset_flashcard_history(&mut conn, &card_id, confirm_reset)
}

#[tauri::command]
fn study_get_open_session(state: State<AppState>) -> Result<Option<StudySessionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::get_open_study_session(&conn)
}

#[tauri::command]
fn study_start_session(
    state: State<AppState>,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    goal_text: Option<String>,
) -> Result<StudySessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::start_study_session(
        &conn,
        subject_id.as_deref(),
        syllabus_node_id.as_deref(),
        goal_text.as_deref(),
    )
}

#[tauri::command]
fn study_pause_session(state: State<AppState>, session_id: String) -> Result<StudySessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::pause_study_session_at(&conn, &session_id, Utc::now())
}

#[tauri::command]
fn study_resume_session(state: State<AppState>, session_id: String) -> Result<StudySessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::resume_study_session_at(&conn, &session_id, Utc::now())
}

#[tauri::command]
fn study_finish_session(
    state: State<AppState>,
    session_id: String,
    notes: Option<String>,
) -> Result<StudySessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::finish_study_session_at(&conn, &session_id, notes.as_deref(), Utc::now())
}

#[tauri::command]
fn study_update_session_notes(
    state: State<AppState>,
    session_id: String,
    notes: String,
) -> Result<StudySessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::update_study_session_notes(&conn, &session_id, &notes)
}

#[tauri::command]
fn study_list_sessions(state: State<AppState>, limit: Option<usize>) -> Result<Vec<StudySessionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_study_sessions(&conn, limit.unwrap_or(25))
}

#[tauri::command]
fn study_list_quizzes(state: State<AppState>) -> Result<Vec<QuizRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_quizzes(&conn)
}

#[tauri::command]
fn study_get_quiz_detail(state: State<AppState>, quiz_id: String) -> Result<QuizDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::get_quiz_detail(&conn, &quiz_id)
}

#[tauri::command]
fn study_start_quiz_attempt(
    state: State<AppState>,
    quiz_id: String,
) -> Result<QuizAttemptRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::start_quiz_attempt(&conn, &quiz_id)
}

#[tauri::command]
fn study_submit_quiz_answer(
    state: State<AppState>,
    attempt_id: String,
    question_id: String,
    user_answer: String,
    override_correct: Option<bool>,
) -> Result<QuizAnswerRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::submit_quiz_answer(&conn, &attempt_id, &question_id, &user_answer, override_correct)
}

#[tauri::command]
fn study_complete_quiz_attempt(
    state: State<AppState>,
    attempt_id: String,
    duration_seconds: i64,
) -> Result<QuizAttemptRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::complete_quiz_attempt(&conn, &attempt_id, duration_seconds)
}

#[tauri::command]
fn study_list_quiz_attempts(
    state: State<AppState>,
    quiz_id: Option<String>,
) -> Result<Vec<QuizAttemptRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_quiz_attempts(&conn, quiz_id.as_deref())
}

#[tauri::command]
fn study_list_attempt_answers(
    state: State<AppState>,
    attempt_id: String,
) -> Result<Vec<QuizAnswerRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_attempt_answers(&conn, &attempt_id)
}

#[tauri::command]
fn study_create_retake_incorrect_quiz(
    state: State<AppState>,
    attempt_id: String,
) -> Result<QuizDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    study_engine::create_retake_incorrect_quiz(&mut conn, &attempt_id)
}

#[tauri::command]
fn study_delete_quiz(
    state: State<AppState>,
    quiz_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::delete_quiz(&conn, &quiz_id, confirm)
}

#[tauri::command]
fn study_save_revision_material(
    state: State<AppState>,
    material_type: String,
    title: String,
    content: String,
    language: String,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    source_refs_json: Option<String>,
    is_draft: Option<bool>,
) -> Result<RevisionMaterialRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::save_revision_material(
        &conn,
        &material_type,
        &title,
        &content,
        &language,
        subject_id.as_deref(),
        syllabus_node_id.as_deref(),
        source_refs_json.as_deref().unwrap_or("[]"),
        is_draft.unwrap_or(true),
    )
}

#[tauri::command]
fn study_update_revision_material(
    state: State<AppState>,
    id: String,
    title: String,
    content: String,
    is_draft: Option<bool>,
    saved_note_id: Option<String>,
) -> Result<RevisionMaterialRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::update_revision_material(
        &conn,
        &id,
        &title,
        &content,
        is_draft,
        saved_note_id.as_deref(),
    )
}

#[tauri::command]
fn study_list_revision_materials(
    state: State<AppState>,
    subject_id: Option<String>,
) -> Result<Vec<RevisionMaterialRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_revision_materials(&conn, subject_id.as_deref())
}

#[tauri::command]
fn study_delete_revision_material(
    state: State<AppState>,
    id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::delete_revision_material(&conn, &id, confirm)
}

#[tauri::command]
fn study_upsert_goal(
    state: State<AppState>,
    subject_id: Option<String>,
    title: String,
    daily_review_target: i64,
    daily_minutes_target: i64,
    weekly_minutes_target: i64,
) -> Result<StudyGoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::upsert_study_goal(
        &conn,
        subject_id.as_deref(),
        &title,
        daily_review_target,
        daily_minutes_target,
        weekly_minutes_target,
    )
}

#[tauri::command]
fn study_list_goals(state: State<AppState>) -> Result<Vec<StudyGoalRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::list_study_goals(&conn)
}

#[tauri::command]
fn study_get_dashboard(
    state: State<AppState>,
    tz_offset_mins: i32,
) -> Result<StudyDashboardData, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::get_study_dashboard(&conn, tz_offset_mins)
}

#[tauri::command]
fn study_get_analytics(
    state: State<AppState>,
    tz_offset_mins: i32,
) -> Result<StudyAnalyticsData, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    study_engine::get_study_analytics(&conn, tz_offset_mins)
}

#[tauri::command]
async fn study_ai_generate_flashcards(
    state: State<'_, AppState>,
    sources: Vec<StudySourceInput>,
    folder_id: Option<String>,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    language: String,
    count: usize,
) -> Result<BulkCreateFlashcardsReport, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    study_ai::generate_ai_flashcards(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        sources,
        folder_id,
        subject_id,
        syllabus_node_id,
        &language,
        count,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn study_ai_generate_quiz(
    state: State<'_, AppState>,
    title: String,
    sources: Vec<StudySourceInput>,
    folder_id: Option<String>,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    question_types: Vec<String>,
    difficulty: String,
    language: String,
    count: usize,
    randomize_order: bool,
    randomize_options: bool,
    timer_seconds: Option<i64>,
    mode: String,
) -> Result<QuizDetail, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    study_ai::generate_ai_quiz(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &title,
        sources,
        folder_id,
        subject_id,
        syllabus_node_id,
        question_types,
        &difficulty,
        &language,
        count,
        randomize_order,
        randomize_options,
        timer_seconds,
        &mode,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn study_ai_generate_revision_material(
    state: State<'_, AppState>,
    material_type: String,
    title: String,
    sources: Vec<StudySourceInput>,
    folder_id: Option<String>,
    subject_id: Option<String>,
    syllabus_node_id: Option<String>,
    language: String,
) -> Result<RevisionMaterialRecord, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    study_ai::generate_ai_revision_material(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &material_type,
        &title,
        sources,
        folder_id,
        subject_id,
        syllabus_node_id,
        &language,
        &state.rag_generation_cancel,
    )
    .await
}

// ================================ PHASE 6: KNOWLEDGE GRAPH & PKM ================================

#[tauri::command]
fn kg_sync_workspace(state: State<AppState>) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::sync_entities_from_workspace(&conn)
}

#[tauri::command]
fn kg_get_neighborhood(
    state: State<AppState>,
    center_entity_id: Option<String>,
    depth: Option<usize>,
    entity_types: Option<Vec<String>>,
    relationship_types: Option<Vec<String>>,
    include_archived: Option<bool>,
    max_nodes: Option<usize>,
) -> Result<GraphSubgraph, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::get_graph_neighborhood(
        &conn,
        center_entity_id.as_deref(),
        depth.unwrap_or(2),
        &entity_types.unwrap_or_default(),
        &relationship_types.unwrap_or_default(),
        include_archived.unwrap_or(false),
        max_nodes.unwrap_or(80),
    )
}

#[tauri::command]
fn kg_get_entity(
    state: State<AppState>,
    entity_id: String,
) -> Result<KnowledgeEntityRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    let _ = knowledge_graph::touch_entity_accessed(&conn, &entity_id);
    knowledge_graph::get_entity_by_id(&conn, &entity_id)
}

#[tauri::command]
fn kg_create_relationship(
    state: State<AppState>,
    source_entity_id: String,
    target_entity_id: String,
    relationship_type: String,
    custom_label: Option<String>,
    is_bidirectional: bool,
    description: String,
) -> Result<KnowledgeRelationshipRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::create_relationship(
        &conn,
        &source_entity_id,
        &target_entity_id,
        &relationship_type,
        custom_label.as_deref(),
        is_bidirectional,
        &description,
        "manual",
    )
}

#[tauri::command]
fn kg_update_relationship(
    state: State<AppState>,
    rel_id: String,
    relationship_type: String,
    custom_label: Option<String>,
    is_bidirectional: bool,
    description: String,
) -> Result<KnowledgeRelationshipRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::update_relationship(
        &conn,
        &rel_id,
        &relationship_type,
        custom_label.as_deref(),
        is_bidirectional,
        &description,
    )
}

#[tauri::command]
fn kg_delete_relationship(
    state: State<AppState>,
    rel_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::delete_relationship(&conn, &rel_id, confirm)
}

#[tauri::command]
fn kg_explore_knowledge(
    state: State<AppState>,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<KnowledgeExplorerSnapshot, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::explore_knowledge(&conn, query.as_deref(), limit.unwrap_or(25))
}

#[tauri::command]
fn kg_list_concepts(
    state: State<AppState>,
    status_filter: Option<String>,
    query: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ConceptRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::list_concepts(&conn, status_filter.as_deref(), query.as_deref(), limit.unwrap_or(60))
}

#[tauri::command]
fn kg_review_concept(
    state: State<AppState>,
    concept_id: String,
    name: Option<String>,
    definition: Option<String>,
    category: Option<String>,
    decision: String,
) -> Result<ConceptRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::update_and_review_concept(
        &conn,
        &concept_id,
        name.as_deref(),
        definition.as_deref(),
        category.as_deref(),
        &decision,
    )
}

#[tauri::command]
fn kg_discover_connections(state: State<AppState>) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_ai::discover_smart_connections(&conn)
}

#[tauri::command]
fn kg_list_suggestions(
    state: State<AppState>,
    status_filter: Option<String>,
) -> Result<Vec<ConnectionSuggestionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_ai::list_connection_suggestions(&conn, status_filter.as_deref())
}

#[tauri::command]
fn kg_review_suggestion(
    state: State<AppState>,
    suggestion_id: String,
    decision: String,
    rel_type_override: Option<String>,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_ai::review_connection_suggestion(
        &conn,
        &suggestion_id,
        &decision,
        rel_type_override.as_deref(),
    )
}

#[tauri::command]
async fn kg_ai_extract_concepts(
    state: State<'_, AppState>,
    note_ids: Vec<String>,
    language: String,
) -> Result<Vec<ConceptRecord>, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    knowledge_ai::extract_concepts_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        note_ids,
        &language,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn kg_ai_analyze_contradiction(
    state: State<'_, AppState>,
    entity_a_id: String,
    entity_b_id: String,
) -> Result<ConnectionSuggestionRecord, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    knowledge_ai::analyze_contradictions_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &entity_a_id,
        &entity_b_id,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
fn kg_list_concept_maps(state: State<AppState>) -> Result<Vec<ConceptMapRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::list_concept_maps(&conn)
}

#[tauri::command]
fn kg_create_concept_map(
    state: State<AppState>,
    title: String,
    map_type: String,
    description: String,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::create_concept_map(&conn, &title, &map_type, &description)
}

#[tauri::command]
fn kg_get_concept_map_detail(
    state: State<AppState>,
    map_id: String,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::get_concept_map_detail(&conn, &map_id)
}

#[tauri::command]
fn kg_upsert_concept_map_node(
    state: State<AppState>,
    map_id: String,
    node_id: Option<String>,
    label: String,
    notes: String,
    group_label: Option<String>,
    color: String,
    x: f64,
    y: f64,
    linked_entity_id: Option<String>,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::upsert_concept_map_node(
        &conn,
        &map_id,
        node_id.as_deref(),
        &label,
        &notes,
        group_label.as_deref(),
        &color,
        x,
        y,
        linked_entity_id.as_deref(),
    )
}

#[tauri::command]
fn kg_delete_concept_map_node(
    state: State<AppState>,
    map_id: String,
    node_id: String,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::delete_concept_map_node(&conn, &map_id, &node_id)
}

#[tauri::command]
fn kg_create_concept_map_edge(
    state: State<AppState>,
    map_id: String,
    source_node_id: String,
    target_node_id: String,
    label: String,
    direction: String,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::create_concept_map_edge(
        &conn,
        &map_id,
        &source_node_id,
        &target_node_id,
        &label,
        &direction,
    )
}

#[tauri::command]
fn kg_delete_concept_map_edge(
    state: State<AppState>,
    map_id: String,
    edge_id: String,
) -> Result<ConceptMapDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::delete_concept_map_edge(&conn, &map_id, &edge_id)
}

#[tauri::command]
fn kg_list_research_projects(state: State<AppState>) -> Result<Vec<ResearchProjectRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::list_research_projects(&conn)
}

#[tauri::command]
fn kg_create_research_project(
    state: State<AppState>,
    title: String,
    description: String,
    hypothesis: String,
) -> Result<ResearchProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::create_research_project(&conn, &title, &description, &hypothesis)
}

#[tauri::command]
fn kg_get_research_project_detail(
    state: State<AppState>,
    project_id: String,
) -> Result<ResearchProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::get_research_project_detail(&conn, &project_id)
}

#[tauri::command]
fn kg_add_research_question(
    state: State<AppState>,
    project_id: String,
    question_text: String,
) -> Result<ResearchProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::add_research_question(&conn, &project_id, &question_text)
}

#[tauri::command]
fn kg_link_research_source(
    state: State<AppState>,
    project_id: String,
    source_type: String,
    source_id: String,
    title: String,
    is_external: bool,
    url: Option<String>,
    publisher_domain: Option<String>,
) -> Result<ResearchProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::link_research_source(
        &conn,
        &project_id,
        &source_type,
        &source_id,
        &title,
        is_external,
        url.as_deref(),
        publisher_domain.as_deref(),
    )
}

#[tauri::command]
fn kg_add_research_finding(
    state: State<AppState>,
    project_id: String,
    question_id: Option<String>,
    finding_type: String,
    content: String,
    source_ref_id: String,
    source_excerpt: String,
    is_verified: bool,
) -> Result<ResearchProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    knowledge_graph::add_research_finding(
        &conn,
        &project_id,
        question_id.as_deref(),
        &finding_type,
        &content,
        &source_ref_id,
        &source_excerpt,
        is_verified,
    )
}

#[tauri::command]
async fn kg_ai_generate_research_summary(
    state: State<'_, AppState>,
    project_id: String,
) -> Result<ResearchProjectDetail, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    knowledge_ai::generate_research_summary(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &project_id,
        &state.rag_generation_cancel,
    )
    .await
}

// ================================ PHASE 7: PRODUCTIVITY, TASKS, PROJECTS, GOALS & CALENDAR ================================

#[tauri::command]
fn prod_create_task(state: State<AppState>, input: CreateTaskInput) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_task(&conn, input)
}

#[tauri::command]
fn prod_update_task(
    state: State<AppState>,
    task_id: String,
    title: String,
    description: String,
    priority: String,
    due_date: Option<String>,
    estimated_mins: i64,
    tags_csv: String,
    project_id: Option<String>,
    goal_id: Option<String>,
    recurrence_rule: Option<String>,
) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::update_task(
        &conn,
        &task_id,
        &title,
        &description,
        &priority,
        due_date.as_deref(),
        estimated_mins,
        &tags_csv,
        project_id.as_deref(),
        goal_id.as_deref(),
        recurrence_rule.as_deref(),
    )
}

#[tauri::command]
fn prod_set_task_status(
    state: State<AppState>,
    task_id: String,
    new_status: String,
) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::set_task_status(&conn, &task_id, &new_status)
}

#[tauri::command]
fn prod_bulk_update_task_status(
    state: State<AppState>,
    task_ids: Vec<String>,
    new_status: String,
) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::bulk_update_task_status(&conn, &task_ids, &new_status)
}

#[tauri::command]
fn prod_approve_draft_task(state: State<AppState>, task_id: String) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::approve_draft_task(&conn, &task_id)
}

#[tauri::command]
fn prod_delete_task(
    state: State<AppState>,
    task_id: String,
    permanent: bool,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_task(&conn, &task_id, permanent, confirm)
}

#[tauri::command]
fn prod_add_subtask(
    state: State<AppState>,
    task_id: String,
    title: String,
) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::add_subtask(&conn, &task_id, &title)
}

#[tauri::command]
fn prod_toggle_subtask(state: State<AppState>, subtask_id: String) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::toggle_subtask(&conn, &subtask_id)
}

#[tauri::command]
fn prod_add_task_dependency(
    state: State<AppState>,
    task_id: String,
    depends_on_task_id: String,
) -> Result<TaskRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::add_task_dependency(&conn, &task_id, &depends_on_task_id)
}

#[tauri::command]
fn prod_search_tasks(
    state: State<AppState>,
    filter: TaskSearchFilter,
) -> Result<Vec<TaskRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::search_tasks(&conn, &filter)
}

#[tauri::command]
fn prod_create_project(
    state: State<AppState>,
    name: String,
    description: String,
    objective: String,
    target_date: Option<String>,
    priority: String,
    linked_goal_id: Option<String>,
    linked_research_project_id: Option<String>,
) -> Result<ProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_project(
        &conn,
        &name,
        &description,
        &objective,
        target_date.as_deref(),
        &priority,
        linked_goal_id.as_deref(),
        linked_research_project_id.as_deref(),
    )
}

#[tauri::command]
fn prod_list_projects(state: State<AppState>) -> Result<Vec<ProjectRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_projects(&conn)
}

#[tauri::command]
fn prod_get_project_detail(
    state: State<AppState>,
    project_id: String,
) -> Result<ProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::get_project_detail(&conn, &project_id)
}

#[tauri::command]
fn prod_add_project_milestone(
    state: State<AppState>,
    project_id: String,
    title: String,
    due_date: Option<String>,
) -> Result<ProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::add_project_milestone(&conn, &project_id, &title, due_date.as_deref())
}

#[tauri::command]
fn prod_toggle_project_milestone(
    state: State<AppState>,
    milestone_id: String,
) -> Result<ProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::toggle_project_milestone(&conn, &milestone_id)
}

#[tauri::command]
fn prod_link_project_entity(
    state: State<AppState>,
    project_id: String,
    entity_type: String,
    entity_id: String,
) -> Result<ProjectDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::link_project_entity(&conn, &project_id, &entity_type, &entity_id)
}

#[tauri::command]
fn prod_delete_project(
    state: State<AppState>,
    project_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_project(&conn, &project_id, confirm)
}

#[tauri::command]
fn prod_create_goal(
    state: State<AppState>,
    title: String,
    description: String,
    category: String,
    horizon: String,
    target_metric: String,
    target_value: f64,
    target_date: Option<String>,
    success_criteria: String,
    linked_note_id: Option<String>,
    linked_concept_id: Option<String>,
) -> Result<GoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_goal(
        &conn,
        &title,
        &description,
        &category,
        &horizon,
        &target_metric,
        target_value,
        target_date.as_deref(),
        &success_criteria,
        linked_note_id.as_deref(),
        linked_concept_id.as_deref(),
    )
}

#[tauri::command]
fn prod_list_goals(state: State<AppState>) -> Result<Vec<GoalRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_goals(&conn)
}

#[tauri::command]
fn prod_confirm_goal_completion(
    state: State<AppState>,
    goal_id: String,
    confirm_complete: bool,
) -> Result<GoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::confirm_goal_completion(&conn, &goal_id, confirm_complete)
}

#[tauri::command]
fn prod_add_goal_milestone(
    state: State<AppState>,
    goal_id: String,
    title: String,
    target_date: Option<String>,
) -> Result<GoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::add_goal_milestone(&conn, &goal_id, &title, target_date.as_deref())
}

#[tauri::command]
fn prod_toggle_goal_milestone(
    state: State<AppState>,
    milestone_id: String,
) -> Result<GoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::toggle_goal_milestone(&conn, &milestone_id)
}

#[tauri::command]
fn prod_update_goal_value(
    state: State<AppState>,
    goal_id: String,
    current_value: f64,
) -> Result<GoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::update_goal_value(&conn, &goal_id, current_value)
}

#[tauri::command]
fn prod_delete_goal(state: State<AppState>, goal_id: String, confirm: bool) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_goal(&conn, &goal_id, confirm)
}

#[tauri::command]
fn prod_create_calendar_event(
    state: State<AppState>,
    title: String,
    description: String,
    event_type: String,
    start_at: String,
    end_at: String,
    is_all_day: bool,
    recurrence_rule: Option<String>,
    tz_offset_mins: i32,
    linked_task_id: Option<String>,
    linked_project_id: Option<String>,
) -> Result<CalendarEventRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_calendar_event(
        &conn,
        &title,
        &description,
        &event_type,
        &start_at,
        &end_at,
        is_all_day,
        recurrence_rule.as_deref(),
        tz_offset_mins,
        linked_task_id.as_deref(),
        linked_project_id.as_deref(),
    )
}

#[tauri::command]
fn prod_reschedule_calendar_event(
    state: State<AppState>,
    event_id: String,
    new_start_at: String,
    new_end_at: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::reschedule_calendar_event(&conn, &event_id, &new_start_at, &new_end_at)
}

#[tauri::command]
fn prod_delete_calendar_event(
    state: State<AppState>,
    event_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_calendar_event(&conn, &event_id, confirm)
}

#[tauri::command]
fn prod_list_calendar_items(
    state: State<AppState>,
    range_start_iso: String,
    range_end_iso: String,
) -> Result<Vec<CalendarEventRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_calendar_items(&conn, &range_start_iso, &range_end_iso)
}

#[tauri::command]
fn prod_create_habit(
    state: State<AppState>,
    title: String,
    description: String,
    habit_kind: String,
    frequency: String,
    target_per_week: i64,
) -> Result<HabitRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_habit(&conn, &title, &description, &habit_kind, &frequency, target_per_week)
}

#[tauri::command]
fn prod_log_habit(
    state: State<AppState>,
    habit_id: String,
    log_date_local: String,
    delta: i64,
    notes: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::log_habit(&conn, &habit_id, &log_date_local, delta, &notes)
}

#[tauri::command]
fn prod_list_habits(
    state: State<AppState>,
    tz_offset_mins: i32,
) -> Result<Vec<HabitRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_habits(&conn, tz_offset_mins)
}

#[tauri::command]
fn prod_set_habit_status(
    state: State<AppState>,
    habit_id: String,
    status: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::set_habit_status(&conn, &habit_id, &status)
}

#[tauri::command]
fn prod_delete_habit(state: State<AppState>, habit_id: String, confirm: bool) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_habit(&conn, &habit_id, confirm)
}

#[tauri::command]
fn prod_create_reminder(
    state: State<AppState>,
    target_type: String,
    target_id: Option<String>,
    title: String,
    remind_at: String,
    tz_offset_mins: i32,
) -> Result<ReminderRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::create_reminder(
        &conn,
        &target_type,
        target_id.as_deref(),
        &title,
        &remind_at,
        tz_offset_mins,
    )
}

#[tauri::command]
fn prod_list_reminders(state: State<AppState>) -> Result<Vec<ReminderRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_reminders(&conn)
}

#[tauri::command]
fn prod_snooze_reminder(state: State<AppState>, id: String, mins: i64) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::snooze_reminder(&conn, &id, mins)
}

#[tauri::command]
fn prod_dismiss_reminder(state: State<AppState>, id: String) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::dismiss_reminder(&conn, &id)
}

#[tauri::command]
fn prod_delete_reminder(state: State<AppState>, id: String, confirm: bool) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::delete_reminder(&conn, &id, confirm)
}

#[tauri::command]
fn prod_get_open_focus_session(
    state: State<AppState>,
) -> Result<Option<FocusSessionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::get_open_focus_session(&conn)
}

#[tauri::command]
fn prod_start_focus_session(
    state: State<AppState>,
    title: String,
    task_id: Option<String>,
    project_id: Option<String>,
    goal_id: Option<String>,
) -> Result<FocusSessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::start_focus_session(
        &conn,
        &title,
        task_id.as_deref(),
        project_id.as_deref(),
        goal_id.as_deref(),
    )
}

#[tauri::command]
fn prod_pause_focus_session(
    state: State<AppState>,
    session_id: String,
) -> Result<FocusSessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::pause_focus_session(&conn, &session_id, Utc::now())
}

#[tauri::command]
fn prod_resume_focus_session(
    state: State<AppState>,
    session_id: String,
) -> Result<FocusSessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::resume_focus_session(&conn, &session_id, Utc::now())
}

#[tauri::command]
fn prod_finish_focus_session(
    state: State<AppState>,
    session_id: String,
    notes: String,
) -> Result<FocusSessionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::finish_focus_session(&conn, &session_id, &notes, Utc::now())
}

#[tauri::command]
fn prod_list_focus_sessions(
    state: State<AppState>,
    limit: Option<usize>,
) -> Result<Vec<FocusSessionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::list_focus_sessions(&conn, limit.unwrap_or(20))
}

#[tauri::command]
fn prod_get_daily_planner(
    state: State<AppState>,
    tz_offset_mins: i32,
) -> Result<DailyPlannerView, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::get_daily_planner(&conn, tz_offset_mins)
}

#[tauri::command]
fn prod_save_daily_plan(
    state: State<AppState>,
    plan_date: String,
    priorities: Vec<String>,
    time_blocks_json: String,
    eod_review: String,
    is_approved: bool,
) -> Result<DailyPlanRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::save_daily_plan(
        &conn,
        &plan_date,
        &priorities,
        &time_blocks_json,
        &eod_review,
        is_approved,
    )
}

#[tauri::command]
fn prod_carry_forward_tasks(
    state: State<AppState>,
    task_ids: Vec<String>,
    new_due_iso: String,
    confirm: bool,
) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::carry_forward_tasks(&conn, &task_ids, &new_due_iso, confirm)
}

#[tauri::command]
fn prod_get_dashboard(
    state: State<AppState>,
    tz_offset_mins: i32,
) -> Result<ProductivityDashboardData, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    productivity_engine::get_productivity_dashboard(&conn, tz_offset_mins)
}

#[tauri::command]
async fn prod_ai_suggest_daily_plan(
    state: State<'_, AppState>,
    tz_offset_mins: i32,
) -> Result<DailyAiPlanSuggestion, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    productivity_ai::suggest_daily_plan_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        tz_offset_mins,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn prod_ai_break_goal_into_tasks(
    state: State<'_, AppState>,
    goal_id: String,
) -> Result<Vec<TaskRecord>, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    productivity_ai::break_goal_into_draft_tasks_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &goal_id,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn prod_ai_extract_note_tasks(
    state: State<'_, AppState>,
    note_id: String,
    project_id: Option<String>,
    goal_id: Option<String>,
) -> Result<Vec<TaskRecord>, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    productivity_ai::extract_action_items_from_note_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &note_id,
        project_id,
        goal_id,
        &state.rag_generation_cancel,
    )
    .await
}

// ================================ PHASE 8: PERSONAL FINANCE ENGINE ================================

#[tauri::command]
fn fin_get_lock_status(state: State<AppState>) -> Result<FinanceLockStatus, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    Ok(finance_engine::get_finance_lock_status(&conn))
}

#[tauri::command]
fn fin_set_lock(
    state: State<AppState>,
    current_pin: Option<String>,
    new_pin: Option<String>,
) -> Result<FinanceLockStatus, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::set_finance_lock(&conn, current_pin.as_deref(), new_pin.as_deref())
}

#[tauri::command]
fn fin_verify_lock(state: State<AppState>, pin: String) -> Result<bool, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::verify_finance_lock(&conn, &pin)
}

#[tauri::command]
fn fin_set_default_currency(state: State<AppState>, currency: String) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::set_default_currency(&conn, &currency)
}

#[tauri::command]
fn fin_create_account(
    state: State<AppState>,
    name: String,
    account_type: String,
    currency: Option<String>,
    opening_balance_decimal: String,
    institution: String,
) -> Result<FinanceAccountRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_account(
        &conn,
        &name,
        &account_type,
        currency.as_deref(),
        &opening_balance_decimal,
        &institution,
    )
}

#[tauri::command]
fn fin_list_accounts(
    state: State<AppState>,
    include_archived: bool,
) -> Result<Vec<FinanceAccountRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_accounts(&conn, include_archived)
}

#[tauri::command]
fn fin_archive_account(
    state: State<AppState>,
    account_id: String,
    archived: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::archive_account(&conn, &account_id, archived)
}

#[tauri::command]
fn fin_delete_account(
    state: State<AppState>,
    account_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::delete_account(&conn, &account_id, confirm)
}

#[tauri::command]
fn fin_list_categories(state: State<AppState>) -> Result<Vec<FinanceCategoryRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_categories(&conn)
}

#[tauri::command]
fn fin_create_category(
    state: State<AppState>,
    name: String,
    category_type: String,
    parent_id: Option<String>,
) -> Result<FinanceCategoryRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_category(&conn, &name, &category_type, parent_id.as_deref())
}

#[tauri::command]
fn fin_create_transaction(
    state: State<AppState>,
    input: CreateTransactionInput,
) -> Result<FinanceTransactionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_transaction(&conn, Some(&state.receipts_dir), input)
}

#[tauri::command]
fn fin_delete_transaction(
    state: State<AppState>,
    tx_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::delete_transaction(&conn, &tx_id, confirm)
}

#[tauri::command]
fn fin_search_transactions(
    state: State<AppState>,
    filter: TransactionFilter,
) -> Result<Vec<FinanceTransactionRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::search_transactions(&conn, &filter)
}

#[tauri::command]
fn fin_create_budget(
    state: State<AppState>,
    name: String,
    period_type: String,
    start_date: String,
    end_date: String,
    overall_limit_decimal: String,
) -> Result<FinanceBudgetRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_budget(
        &conn,
        &name,
        &period_type,
        &start_date,
        &end_date,
        &overall_limit_decimal,
    )
}

#[tauri::command]
fn fin_set_budget_category_limit(
    state: State<AppState>,
    budget_id: String,
    category_id: String,
    limit_decimal: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::set_budget_category_limit(&conn, &budget_id, &category_id, &limit_decimal)
}

#[tauri::command]
fn fin_list_budgets(state: State<AppState>) -> Result<Vec<FinanceBudgetRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_budgets(&conn)
}

#[tauri::command]
fn fin_create_savings_goal(
    state: State<AppState>,
    name: String,
    category: String,
    target_decimal: String,
    monthly_target_decimal: String,
    target_date: Option<String>,
    linked_account_id: Option<String>,
    linked_goal_id: Option<String>,
) -> Result<SavingsGoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_savings_goal(
        &conn,
        &name,
        &category,
        &target_decimal,
        &monthly_target_decimal,
        target_date.as_deref(),
        linked_account_id.as_deref(),
        linked_goal_id.as_deref(),
    )
}

#[tauri::command]
fn fin_add_savings_contribution(
    state: State<AppState>,
    savings_goal_id: String,
    amount_decimal: String,
    linked_tx_id: Option<String>,
    confirm_contribution: bool,
    notes: String,
) -> Result<SavingsGoalRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    finance_engine::add_savings_contribution(
        &mut conn,
        &savings_goal_id,
        &amount_decimal,
        linked_tx_id.as_deref(),
        confirm_contribution,
        &notes,
    )
}

#[tauri::command]
fn fin_list_savings_goals(state: State<AppState>) -> Result<Vec<SavingsGoalRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_savings_goals(&conn)
}

#[tauri::command]
fn fin_create_debt(
    state: State<AppState>,
    name: String,
    debt_type: String,
    lender: String,
    principal_decimal: String,
    outstanding_decimal: String,
    interest_rate_bps: Option<i64>,
    emi_decimal: Option<String>,
    due_day: Option<i64>,
    linked_project_id: Option<String>,
) -> Result<DebtRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_debt(
        &conn,
        &name,
        &debt_type,
        &lender,
        &principal_decimal,
        &outstanding_decimal,
        interest_rate_bps,
        emi_decimal.as_deref(),
        due_day,
        linked_project_id.as_deref(),
    )
}

#[tauri::command]
fn fin_record_debt_payment(
    state: State<AppState>,
    debt_id: String,
    amount_decimal: String,
    notes: String,
) -> Result<DebtRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    finance_engine::record_debt_payment(&mut conn, &debt_id, &amount_decimal, &notes)
}

#[tauri::command]
fn fin_list_debts(state: State<AppState>) -> Result<Vec<DebtRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_debts(&conn)
}

#[tauri::command]
fn fin_create_recurring_rule(
    state: State<AppState>,
    title: String,
    tx_type: String,
    amount_decimal: String,
    account_id: String,
    to_account_id: Option<String>,
    category_id: Option<String>,
    frequency: String,
    next_due_date: String,
) -> Result<RecurringRuleRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::create_recurring_rule(
        &conn,
        &title,
        &tx_type,
        &amount_decimal,
        &account_id,
        to_account_id.as_deref(),
        category_id.as_deref(),
        &frequency,
        &next_due_date,
    )
}

#[tauri::command]
fn fin_list_recurring_rules(state: State<AppState>) -> Result<Vec<RecurringRuleRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::list_recurring_rules(&conn)
}

#[tauri::command]
fn fin_toggle_recurring_rule_status(
    state: State<AppState>,
    rule_id: String,
    status: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::toggle_recurring_rule_status(&conn, &rule_id, &status)
}

#[tauri::command]
fn fin_post_recurring_occurrence(
    state: State<AppState>,
    rule_id: String,
    confirm_post: bool,
) -> Result<FinanceTransactionRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::post_recurring_occurrence(&conn, &rule_id, confirm_post)
}

#[tauri::command]
fn fin_preview_csv(
    state: State<AppState>,
    csv_text: String,
    default_account_id: String,
) -> Result<Vec<CsvPreviewRow>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    Ok(finance_engine::preview_csv_transactions(
        &conn,
        &csv_text,
        &default_account_id,
    ))
}

#[tauri::command]
fn fin_commit_csv(
    state: State<AppState>,
    csv_text: String,
    default_account_id: String,
    confirm_import: bool,
) -> Result<CsvImportReport, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::commit_csv_import(&conn, &csv_text, &default_account_id, confirm_import)
}

#[tauri::command]
fn fin_export_csv(
    state: State<AppState>,
    start_date: Option<String>,
    end_date: Option<String>,
) -> Result<String, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::export_transactions_csv(&conn, start_date.as_deref(), end_date.as_deref())
}

#[tauri::command]
fn fin_get_dashboard(
    state: State<AppState>,
    month_key: String,
) -> Result<FinanceDashboardData, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    finance_engine::get_finance_dashboard(&conn, &month_key)
}

#[tauri::command]
async fn fin_ai_analyze_finances(
    state: State<'_, AppState>,
    month_key: String,
    question: String,
) -> Result<FinanceAiInsightResponse, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    finance_ai::analyze_finances_with_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &month_key,
        &question,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
fn vault_create_folder(
    state: State<AppState>,
    name: String,
    parent_id: Option<String>,
) -> Result<VaultFolderRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::create_vault_folder(&conn, &name, parent_id.as_deref())
}

#[tauri::command]
fn vault_list_folders(state: State<AppState>) -> Result<Vec<VaultFolderRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::list_vault_folders(&conn)
}

#[tauri::command]
fn vault_import_file(
    state: State<AppState>,
    source_path: String,
    title: Option<String>,
    folder_id: Option<String>,
    category: Option<String>,
    allow_duplicate: bool,
) -> Result<VaultDocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    vault_engine::import_vault_file(
        &mut conn,
        &state.vault_files_dir,
        Path::new(&source_path),
        title.as_deref(),
        folder_id.as_deref(),
        category.as_deref(),
        allow_duplicate,
    )
}

#[tauri::command]
fn vault_attach_version(
    state: State<AppState>,
    vault_doc_id: String,
    source_path: String,
    notes: String,
) -> Result<VaultDocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let mut conn = open_db(&state)?;
    vault_engine::attach_vault_new_version(
        &mut conn,
        &state.vault_files_dir,
        &vault_doc_id,
        Path::new(&source_path),
        &notes,
    )
}

#[tauri::command]
fn vault_get_detail(
    state: State<AppState>,
    vault_doc_id: String,
    reveal_sensitive: bool,
) -> Result<VaultDocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::get_vault_document_detail(&conn, &vault_doc_id, reveal_sensitive)
}

#[tauri::command]
fn vault_search_docs(
    state: State<AppState>,
    filter: VaultSearchFilter,
) -> Result<Vec<VaultDocumentRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::search_vault_documents(&conn, &filter)
}

#[tauri::command]
#[allow(clippy::too_many_arguments)]
fn vault_update_doc(
    state: State<AppState>,
    vault_doc_id: String,
    title: Option<String>,
    category: Option<String>,
    description: Option<String>,
    folder_id: Option<String>,
    is_favorite: Option<bool>,
    plain_text_override: Option<String>,
) -> Result<VaultDocumentDetail, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::update_vault_document(
        &conn,
        &vault_doc_id,
        title.as_deref(),
        category.as_deref(),
        description.as_deref(),
        folder_id.as_deref(),
        is_favorite,
        plain_text_override.as_deref(),
    )
}

#[tauri::command]
fn vault_review_field(
    state: State<AppState>,
    field_id: String,
    corrected_value: Option<String>,
    decision: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::review_extracted_field(&conn, &field_id, corrected_value.as_deref(), &decision)
}

#[tauri::command]
fn vault_compare_versions(
    state: State<AppState>,
    vault_doc_id: String,
    version_a: i64,
    version_b: i64,
) -> Result<VaultVersionDiff, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::compare_vault_versions(&conn, &vault_doc_id, version_a, version_b)
}

#[tauri::command]
fn vault_add_expiry(
    state: State<AppState>,
    vault_doc_id: String,
    lifecycle_type: String,
    expiry_date: String,
    notes: String,
    intervals_days: Vec<i64>,
) -> Result<VaultExpiryRecord, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::add_expiry_record(
        &conn,
        &vault_doc_id,
        &lifecycle_type,
        &expiry_date,
        &notes,
        &intervals_days,
    )
}

#[tauri::command]
fn vault_list_expiries(state: State<AppState>) -> Result<Vec<VaultExpiryRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::list_expiries(&conn)
}

#[tauri::command]
fn vault_mark_renewed(
    state: State<AppState>,
    expiry_id: String,
    confirm_renewed: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::mark_expiry_renewed(&conn, &expiry_id, confirm_renewed)
}

#[tauri::command]
fn vault_list_reminders(state: State<AppState>) -> Result<Vec<VaultReminderRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::list_vault_reminders(&conn)
}

#[tauri::command]
fn vault_verify_integrity(state: State<AppState>) -> Result<VaultBackupManifest, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::verify_vault_integrity(&conn, &state.vault_files_dir)
}

#[tauri::command]
fn vault_delete_doc(
    state: State<AppState>,
    vault_doc_id: String,
    confirm: bool,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::delete_vault_document(&conn, &vault_doc_id, confirm)
}

#[tauri::command]
fn vault_link_finance(
    state: State<AppState>,
    vault_doc_id: String,
    tx_id: Option<String>,
    debt_id: Option<String>,
    account_id: Option<String>,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    vault_engine::link_vault_doc_to_finance(
        &conn,
        &vault_doc_id,
        tx_id.as_deref(),
        debt_id.as_deref(),
        account_id.as_deref(),
    )
}

#[tauri::command]
async fn vault_ai_classify_extract(
    state: State<'_, AppState>,
    vault_doc_id: String,
) -> Result<VaultDocumentDetail, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    vault_ai::classify_and_extract_vault_doc(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &vault_doc_id,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
async fn vault_ai_ask_doc(
    state: State<'_, AppState>,
    vault_doc_id: String,
    question: String,
) -> Result<VaultAiAnswerResponse, String> {
    check_8gb_ai_concurrency(&state)?;
    state.rag_generation_cancel.store(false, Ordering::SeqCst);
    let endpoint = validated_local_ollama_url()?;
    vault_ai::ask_vault_document_ai(
        &state.db_path,
        &endpoint,
        DEFAULT_LLM_MODEL,
        &vault_doc_id,
        &question,
        &state.rag_generation_cancel,
    )
    .await
}

#[tauri::command]
fn sync_get_status(state: State<AppState>) -> Result<SyncStatusSummary, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    sync_client::get_sync_status(&conn)
}

#[tauri::command]
async fn sync_configure_e2ee(
    state: State<'_, AppState>,
    server_url: String,
    account_id: String,
    device_name: String,
    passphrase: String,
    existing_recovery_hex: Option<String>,
) -> Result<SyncSetupResult, String> {
    sync_client::configure_e2ee_sync(
        &state.db_path,
        &state.base_dir,
        &server_url,
        &account_id,
        &device_name,
        &passphrase,
        existing_recovery_hex.as_deref(),
    )
    .await
}

#[tauri::command]
fn sync_queue_snapshot(state: State<AppState>) -> Result<usize, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    sync_client::queue_notes_snapshot(&conn)
}

#[tauri::command]
async fn sync_run_now(
    state: State<'_, AppState>,
    passphrase: String,
) -> Result<SyncRunReport, String> {
    sync_client::run_e2ee_sync_now(&state.db_path, &state.base_dir, &passphrase).await
}

#[tauri::command]
fn sync_list_conflicts(state: State<AppState>) -> Result<Vec<SyncConflictRecord>, String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    sync_client::list_sync_conflicts(&conn)
}

#[tauri::command]
fn sync_resolve_conflict(
    state: State<AppState>,
    conflict_id: String,
    decision: String,
) -> Result<(), String> {
    let _guard = state.db_lock.lock().map_err(|_| "Database lock error")?;
    let conn = open_db(&state)?;
    sync_client::resolve_sync_conflict(&conn, &conflict_id, &decision)
}

#[tauri::command]
async fn sync_list_devices(state: State<'_, AppState>) -> Result<Vec<SyncDeviceItem>, String> {
    sync_client::fetch_paired_devices(&state.db_path, &state.base_dir).await
}

#[tauri::command]
async fn sync_revoke_device(
    state: State<'_, AppState>,
    target_device_id: String,
) -> Result<(), String> {
    sync_client::revoke_remote_device(&state.db_path, &state.base_dir, &target_device_id).await
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let (base_dir, db_path, vault_dir, backups_dir, models_dir) =
                resolve_workspace_dirs(app.handle());
            let _ = fs::create_dir_all(&backups_dir);
            let _ = fs::create_dir_all(&models_dir);
            let receipts_dir = base_dir.join("finance_receipts");
            let _ = fs::create_dir_all(&receipts_dir);
            let vault_files_dir = base_dir.join("digital_vault");
            let _ = fs::create_dir_all(&vault_files_dir);
            let doc_dirs = DocumentDirs::from_base(&base_dir)
                .expect("failed initializing OrbyNotes document storage directories");
            doc_dirs.cleanup_temp();
            let audio_dirs = AudioDirs::from_base(&base_dir)
                .expect("failed initializing OrbyNotes audio storage directories");
            audio_dirs.cleanup_temp();

            let (db_verified, db_error) = match init_and_verify_sqlite(&db_path, &vault_dir) {
                Ok(()) => (true, None),
                Err(err) => (false, Some(err)),
            };

            app.manage(AppState {
                base_dir,
                db_path,
                vault_dir,
                backups_dir,
                models_dir,
                receipts_dir,
                vault_files_dir,
                doc_dirs,
                audio_dirs,
                ocr_cancel_flag: AtomicBool::new(false),
                whisper_in_flight: AtomicBool::new(false),
                whisper_cancel_flag: AtomicBool::new(false),
                whisper_active_recording: Mutex::new(None),
                whisper_last_error: Mutex::new(None),
                rag_indexing_running: AtomicBool::new(false),
                rag_indexing_paused: AtomicBool::new(false),
                rag_indexing_cancel: AtomicBool::new(false),
                rag_generation_cancel: AtomicBool::new(false),
                db_verified,
                db_error,
                db_lock: Mutex::new(()),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_system_status,
            list_notes,
            query_notes,
            get_note,
            save_note,
            rename_note,
            delete_note,
            restore_note,
            permanent_delete_note,
            toggle_favorite,
            set_archived,
            move_note_to_folder,
            list_folders,
            create_folder,
            rename_folder,
            delete_folder,
            list_tags,
            assign_tag_to_note,
            remove_tag_from_note,
            search_notes,
            list_recent_searches,
            clear_recent_searches,
            get_note_relationships,
            list_orphan_notes,
            autocomplete_note_titles,
            create_backup,
            list_backups,
            verify_backup,
            restore_backup,
            import_markdown_files,
            export_notes,
            check_ollama_status,
            ollama_chat,
            ollama_embed,
            check_whisper_status,
            transcribe_audio_file,
            check_ocr_status,
            get_ocr_languages,
            extract_text_from_image,
            extract_text_from_pdf_page,
            process_document_ocr,
            cancel_ocr_processing,
            list_documents,
            get_document_detail,
            import_document_images,
            import_image_bytes,
            import_pdf_document,
            import_pdf_bytes,
            upsert_pdf_page_render,
            detect_document_corners,
            apply_page_processing,
            remove_document_page,
            reorder_document_pages,
            retake_document_page,
            save_ocr_correction,
            save_ocr_as_note,
            append_ocr_to_note,
            link_document_to_note,
            get_note_linked_documents,
            search_ocr_documents,
            read_document_image,
            read_document_pdf,
            get_available_whisper_models,
            get_transcription_status,
            cancel_transcription,
            save_recording_wav,
            save_temp_recovery_wav,
            clear_temp_recovery_wav,
            list_recordings,
            get_recording_detail,
            rename_recording,
            delete_recording,
            read_recording_audio,
            transcribe_audio,
            update_transcript_segment,
            merge_transcript_segments,
            split_transcript_segment,
            save_transcript_as_note,
            append_transcript_to_note,
            link_recording_to_note,
            get_note_linked_recordings,
            search_transcripts,
            ai_assist_transcript,
            get_indexing_status,
            list_knowledge_sources,
            index_knowledge_base,
            pause_indexing,
            resume_indexing,
            cancel_indexing,
            remove_deleted_from_index,
            rebuild_knowledge_index,
            search_knowledge_base,
            retrieve_sources,
            ask_knowledge_base,
            cancel_rag_generation,
            summarize_source,
            summarize_collection,
            run_knowledge_tool,
            get_related_content,
            list_conversations,
            create_conversation,
            rename_conversation,
            delete_conversation,
            list_chat_messages,
            clear_conversation_messages,
            get_internet_policy,
            set_internet_policy,
            run_hybrid_research,
            import_external_source_as_note,
            list_imported_external_knowledge,
            delete_imported_external_knowledge,
            study_list_subjects,
            study_create_subject,
            study_delete_subject,
            study_seed_syllabus_template,
            study_list_syllabus_nodes,
            study_create_syllabus_node,
            study_update_syllabus_node,
            study_delete_syllabus_node,
            study_import_syllabus_json,
            study_link_entity,
            study_list_syllabus_links,
            study_create_flashcard,
            study_bulk_create_flashcards,
            study_approve_draft_flashcards,
            study_update_flashcard,
            study_set_flashcard_archived,
            study_delete_flashcard,
            study_restore_flashcard,
            study_search_flashcards,
            study_export_flashcards_json,
            study_import_flashcards_json,
            study_get_due_flashcards,
            study_review_flashcard,
            study_manual_reschedule_flashcard,
            study_reset_flashcard_history,
            study_get_open_session,
            study_start_session,
            study_pause_session,
            study_resume_session,
            study_finish_session,
            study_update_session_notes,
            study_list_sessions,
            study_list_quizzes,
            study_get_quiz_detail,
            study_start_quiz_attempt,
            study_submit_quiz_answer,
            study_complete_quiz_attempt,
            study_list_quiz_attempts,
            study_list_attempt_answers,
            study_create_retake_incorrect_quiz,
            study_delete_quiz,
            study_save_revision_material,
            study_update_revision_material,
            study_list_revision_materials,
            study_delete_revision_material,
            study_upsert_goal,
            study_list_goals,
            study_get_dashboard,
            study_get_analytics,
            study_ai_generate_flashcards,
            study_ai_generate_quiz,
            study_ai_generate_revision_material,
            kg_sync_workspace,
            kg_get_neighborhood,
            kg_get_entity,
            kg_create_relationship,
            kg_update_relationship,
            kg_delete_relationship,
            kg_explore_knowledge,
            kg_list_concepts,
            kg_review_concept,
            kg_discover_connections,
            kg_list_suggestions,
            kg_review_suggestion,
            kg_ai_extract_concepts,
            kg_ai_analyze_contradiction,
            kg_list_concept_maps,
            kg_create_concept_map,
            kg_get_concept_map_detail,
            kg_upsert_concept_map_node,
            kg_delete_concept_map_node,
            kg_create_concept_map_edge,
            kg_delete_concept_map_edge,
            kg_list_research_projects,
            kg_create_research_project,
            kg_get_research_project_detail,
            kg_add_research_question,
            kg_link_research_source,
            kg_add_research_finding,
            kg_ai_generate_research_summary,
            prod_create_task,
            prod_update_task,
            prod_set_task_status,
            prod_bulk_update_task_status,
            prod_approve_draft_task,
            prod_delete_task,
            prod_add_subtask,
            prod_toggle_subtask,
            prod_add_task_dependency,
            prod_search_tasks,
            prod_create_project,
            prod_list_projects,
            prod_get_project_detail,
            prod_add_project_milestone,
            prod_toggle_project_milestone,
            prod_link_project_entity,
            prod_delete_project,
            prod_create_goal,
            prod_list_goals,
            prod_confirm_goal_completion,
            prod_add_goal_milestone,
            prod_toggle_goal_milestone,
            prod_update_goal_value,
            prod_delete_goal,
            prod_create_calendar_event,
            prod_reschedule_calendar_event,
            prod_delete_calendar_event,
            prod_list_calendar_items,
            prod_create_habit,
            prod_log_habit,
            prod_list_habits,
            prod_set_habit_status,
            prod_delete_habit,
            prod_create_reminder,
            prod_list_reminders,
            prod_snooze_reminder,
            prod_dismiss_reminder,
            prod_delete_reminder,
            prod_get_open_focus_session,
            prod_start_focus_session,
            prod_pause_focus_session,
            prod_resume_focus_session,
            prod_finish_focus_session,
            prod_list_focus_sessions,
            prod_get_daily_planner,
            prod_save_daily_plan,
            prod_carry_forward_tasks,
            prod_get_dashboard,
            prod_ai_suggest_daily_plan,
            prod_ai_break_goal_into_tasks,
            prod_ai_extract_note_tasks,
            fin_get_lock_status,
            fin_set_lock,
            fin_verify_lock,
            fin_set_default_currency,
            fin_create_account,
            fin_list_accounts,
            fin_archive_account,
            fin_delete_account,
            fin_list_categories,
            fin_create_category,
            fin_create_transaction,
            fin_delete_transaction,
            fin_search_transactions,
            fin_create_budget,
            fin_set_budget_category_limit,
            fin_list_budgets,
            fin_create_savings_goal,
            fin_add_savings_contribution,
            fin_list_savings_goals,
            fin_create_debt,
            fin_record_debt_payment,
            fin_list_debts,
            fin_create_recurring_rule,
            fin_list_recurring_rules,
            fin_toggle_recurring_rule_status,
            fin_post_recurring_occurrence,
            fin_preview_csv,
            fin_commit_csv,
            fin_export_csv,
            fin_get_dashboard,
            fin_ai_analyze_finances,
            vault_create_folder,
            vault_list_folders,
            vault_import_file,
            vault_attach_version,
            vault_get_detail,
            vault_search_docs,
            vault_update_doc,
            vault_review_field,
            vault_compare_versions,
            vault_add_expiry,
            vault_list_expiries,
            vault_mark_renewed,
            vault_list_reminders,
            vault_verify_integrity,
            vault_delete_doc,
            vault_link_finance,
            vault_ai_classify_extract,
            vault_ai_ask_doc,
            sync_get_status,
            sync_configure_e2ee,
            sync_queue_snapshot,
            sync_run_now,
            sync_list_conflicts,
            sync_resolve_conflict,
            sync_list_devices,
            sync_revoke_device,
        ])
        .run(tauri::generate_context!())
        .expect("error while running OrbyNotes Tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn temp_env(label: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
        let root = std::env::temp_dir().join(format!("orbynotes_test_{}_{}", label, Uuid::new_v4()));
        let db = root.join("data").join("orbynotes.db");
        let vault = root.join("vault");
        let backups = root.join("backups");
        fs::create_dir_all(&vault).unwrap();
        fs::create_dir_all(&backups).unwrap();
        init_and_verify_sqlite(&db, &vault).unwrap();
        (root, db, vault, backups)
    }

    #[test]
    fn test_phase0_migration_preserves_notes_and_phase1_core_workflows() {
        let (root, db, vault, backups) = temp_env("core");
        let conn = Connection::open(&db).unwrap();

        let saved = notes_engine::save_note_record(
            &conn,
            &vault,
            None,
            "Polity Revision",
            "Notes on [[Fundamental Rights]] #upsc #polity",
            None,
            None,
            None,
            false,
        )
        .unwrap();
        assert!(saved.created);
        assert_eq!(saved.note.tags.len(), 2);

        let unchanged = notes_engine::save_note_record(
            &conn,
            &vault,
            Some(&saved.note.id),
            "Polity Revision",
            "Notes on [[Fundamental Rights]] #upsc #polity",
            None,
            None,
            None,
            false,
        )
        .unwrap();
        assert!(unchanged.unchanged);

        let f1 = notes_engine::create_folder(&conn, "UPSC", None).unwrap();
        let f2 = notes_engine::create_folder(&conn, "GS2", Some(&f1.id)).unwrap();
        notes_engine::rename_folder(&conn, &f2.id, "GS-II").unwrap();
        conn.execute(
            "UPDATE notes SET folder_id = ?1 WHERE id = ?2",
            params![f2.id, saved.note.id],
        )
        .unwrap();
        notes_engine::delete_folder_safely(&conn, &f2.id, None, true).unwrap();
        let moved = notes_engine::get_note_by_id(&conn, &saved.note.id).unwrap();
        assert_eq!(moved.folder_id.as_deref(), Some(f1.id.as_str()));

        let target = notes_engine::save_note_record(
            &conn,
            &vault,
            None,
            "Fundamental Rights",
            "Articles 12 to 35 of the Constitution.",
            None,
            None,
            None,
            false,
        )
        .unwrap();
        let rel = notes_engine::get_note_relationships(&conn, &target.note.id).unwrap();
        assert_eq!(rel.backlink_count, 1);

        let (_, updated_links) = notes_engine::rename_note_and_propagate_links(
            &conn,
            &vault,
            &target.note.id,
            "Fundamental Rights (Part III)",
        )
        .unwrap();
        assert_eq!(updated_links, 1);
        let refreshed_src = notes_engine::get_note_by_id(&conn, &saved.note.id).unwrap();
        assert!(refreshed_src.content.contains("[[Fundamental Rights (Part III)]]"));

        let manifest = backup_io::create_backup(&db, &vault, &backups).unwrap();
        backup_io::verify_backup_dir(&backups, &manifest.backup_name).unwrap();
        backup_io::restore_backup(&db, &vault, &backups, &manifest.backup_name, true).unwrap();

        let imp = backup_io::import_markdown_files(
            &conn,
            &vault,
            vec![ImportMarkdownInput {
                filename: "Physics.md".to_string(),
                content: "# Optics\nRefraction laws #jee".to_string(),
                folder_path: Some("JEE/Physics".to_string()),
            }],
        );
        assert_eq!(imp.imported_count, 1);
        let exp = backup_io::export_notes(&conn, &backups, None).unwrap();
        assert!(exp.exported_count >= 3);

        for i in 0..120 {
            let body = if i == 88 {
                "Detailed analysis of Monetary Policy Committee inflation targeting."
            } else {
                "General study summary note for offline exam preparation."
            };
            notes_engine::save_note_record(
                &conn,
                &vault,
                None,
                &format!("Study Note {i}"),
                body,
                None,
                None,
                None,
                false,
            )
            .unwrap();
        }
        let start = Instant::now();
        let hits = notes_engine::search_notes_fts(
            &conn,
            "Monetary Policy",
            false,
            true,
            None,
            None,
            20,
            true,
        )
        .unwrap();
        assert!(!hits.is_empty());
        assert!(start.elapsed().as_secs_f64() < 1.0);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_hybrid_knowledge_policy_consent_and_isolation() {
        let (root, db, vault, _) = temp_env("hybrid_policy");
        let conn = Connection::open(&db).unwrap();

        // 1. Internet search disabled by default & Private KB is default source
        let initial_policy = hybrid_research::get_internet_policy(&conn);
        assert!(!initial_policy.internet_enabled);
        assert_eq!(initial_policy.default_source, "private_knowledge_base");
        assert!(!initial_policy.external_auto_ingest_allowed);

        // 2. Privacy filter blocks local file paths and oversized payloads
        assert!(hybrid_research::sanitize_outbound_query("C:\\Users\\secret\\notes.md").is_err());
        assert!(hybrid_research::sanitize_outbound_query(&"a".repeat(250)).is_err());
        let safe_q = hybrid_research::sanitize_outbound_query("  Article 21   Constitution  ").unwrap();
        assert_eq!(safe_q, "Article 21 Constitution");

        // 3. Explicit confirmation required to import external knowledge
        let ext = ExternalWebResult {
            citation_key: "W1".to_string(),
            title: "Article 21".to_string(),
            url: "https://en.wikipedia.org/wiki/Article_21".to_string(),
            publisher_domain: "en.wikipedia.org".to_string(),
            published_at: Some("2025-01-01T00:00:00Z".to_string()),
            accessed_at: "2026-01-01T00:00:00Z".to_string(),
            snippet: "Protection of life and personal liberty.".to_string(),
            unverified: true,
        };
        assert!(hybrid_research::import_external_source_as_note(
            &conn,
            &vault,
            &ext,
            &safe_q,
            false
        )
        .is_err());

        // 4. Import with confirmation creates provenance-tagged note without auto-indexing into KB
        let (imported_note, provenance) =
            hybrid_research::import_external_source_as_note(&conn, &vault, &ext, &safe_q, true)
                .unwrap();
        assert!(imported_note.title.starts_with("[Web] "));
        assert!(imported_note.content.contains("External Web Source (Unverified)"));
        assert_eq!(provenance.publisher_domain, "en.wikipedia.org");

        let ks_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM knowledge_sources WHERE source_id = ?1",
                params![imported_note.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(ks_count, 0);

        // 5. Importing the same source again creates a separate note rather than overwriting
        let (second_note, _) =
            hybrid_research::import_external_source_as_note(&conn, &vault, &ext, &safe_q, true)
                .unwrap();
        assert_ne!(imported_note.id, second_note.id);

        // 6. Toggle internet policy & delete imported external knowledge safely
        let toggled = hybrid_research::set_internet_policy(&conn, true).unwrap();
        assert!(toggled.internet_enabled);
        let toggled_off = hybrid_research::set_internet_policy(&conn, false).unwrap();
        assert!(!toggled_off.internet_enabled);

        let listed = hybrid_research::list_imported_external_knowledge(&conn).unwrap();
        assert_eq!(listed.len(), 2);
        assert!(hybrid_research::delete_imported_external_knowledge(&conn, &vault, &provenance.id, false).is_err());
        hybrid_research::delete_imported_external_knowledge(&conn, &vault, &provenance.id, true).unwrap();
        let remaining = hybrid_research::list_imported_external_knowledge(&conn).unwrap();
        assert_eq!(remaining.len(), 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_phase5_flashcards_fsrs_sessions_quizzes_and_syllabus() {
        let (root, db, _vault, _backups) = temp_env("phase5_study");
        let mut conn = Connection::open(&db).unwrap();

        // 1. Seed editable syllabus template & verify hierarchy + linking
        let subjects = study_engine::seed_syllabus_template(&conn, "UPSC").unwrap();
        assert!(!subjects.is_empty());
        let nodes = study_engine::list_syllabus_nodes(&conn, Some(&subjects[0].id)).unwrap();
        assert!(nodes.len() >= 3);

        // 2. Flashcard CRUD, duplicate detection, search, and export/import
        let card1 = study_engine::create_flashcard(
            &conn,
            CreateFlashcardInput {
                subject_id: Some(subjects[0].id.clone()),
                syllabus_node_id: Some(nodes[0].id.clone()),
                folder_id: None,
                front: "What is Article 32?".to_string(),
                back: "Right to Constitutional Remedies".to_string(),
                explanation: Some("Dr. Ambedkar called it the heart and soul of the Constitution.".to_string()),
                card_type: Some("basic".to_string()),
                language: Some("en".to_string()),
                tags_csv: Some("polity,fundamental-rights".to_string()),
                source_type: Some("manual".to_string()),
                source_id: None,
                source_excerpt: None,
                is_draft: Some(false),
                allow_duplicate: Some(false),
            },
        )
        .unwrap();
        assert_eq!(card1.state, "new");

        // Duplicate rejection
        assert!(study_engine::create_flashcard(
            &conn,
            CreateFlashcardInput {
                subject_id: None,
                syllabus_node_id: None,
                folder_id: None,
                front: "  what is article 32? ".to_string(),
                back: "right to constitutional remedies".to_string(),
                explanation: None,
                card_type: None,
                language: None,
                tags_csv: None,
                source_type: None,
                source_id: None,
                source_excerpt: None,
                is_draft: Some(false),
                allow_duplicate: Some(false),
            }
        )
        .is_err());

        // FTS5 flashcard search
        let hits = study_engine::search_flashcards(
            &conn,
            &FlashcardSearchFilter {
                query: Some("Constitutional".to_string()),
                subject_id: None,
                syllabus_node_id: None,
                folder_id: None,
                tag: None,
                state: None,
                include_drafts: Some(true),
                drafts_only: Some(false),
                include_archived: Some(false),
                include_deleted: Some(false),
                limit: Some(20),
                offset: Some(0),
            },
        )
        .unwrap();
        assert_eq!(hits.len(), 1);

        // 3. FSRS review scheduling & session pause/resume without counting paused time
        let s0 = Utc::now();
        let sess = study_engine::start_study_session(
            &conn,
            Some(&subjects[0].id),
            Some(&nodes[0].id),
            Some("Revise Polity"),
        )
        .unwrap();
        let reviewed = study_engine::review_flashcard(&mut conn, &card1.id, "good", Some(&sess.id), 330).unwrap();
        assert_eq!(reviewed.state, "review");
        assert_eq!(reviewed.reps, 1);

        let paused = study_engine::pause_study_session_at(&conn, &sess.id, s0 + chrono::Duration::seconds(120)).unwrap();
        assert_eq!(paused.status, "paused");
        let active_before_pause = paused.active_seconds;
        let resumed = study_engine::resume_study_session_at(&conn, &sess.id, s0 + chrono::Duration::seconds(600)).unwrap();
        assert_eq!(resumed.active_seconds, active_before_pause);
        let finished = study_engine::finish_study_session_at(&conn, &sess.id, Some("Done"), s0 + chrono::Duration::seconds(660)).unwrap();
        assert_eq!(finished.completed_reviews, 1);
        assert!(finished.active_seconds >= active_before_pause);

        // 4. Reset review history requires confirmation
        assert!(study_engine::reset_flashcard_history(&mut conn, &card1.id, false).is_err());
        let reset = study_engine::reset_flashcard_history(&mut conn, &card1.id, true).unwrap();
        assert_eq!(reset.state, "new");
        assert_eq!(reset.reps, 0);

        // 5. Quiz evaluation & score accuracy
        assert!(study_engine::evaluate_quiz_answer_deterministic("mcq", "Article 32", "article 32"));
        assert!(!study_engine::evaluate_quiz_answer_deterministic("mcq", "Article 32", "Article 19"));
        assert!(study_engine::evaluate_quiz_answer_deterministic(
            "short_answer",
            "Protection of life and personal liberty",
            "protects life and personal liberty"
        ));

        // 6. Export & re-import skips duplicate safely
        let exported = study_engine::export_flashcards_json(&conn, Some(&subjects[0].id)).unwrap();
        let reimp = study_engine::import_flashcards_json(&conn, &exported, Some(&subjects[0].id)).unwrap();
        assert_eq!(reimp.created.len(), 0);
        assert_eq!(reimp.skipped_duplicates, 1);

        let dash = study_engine::get_study_dashboard(&conn, 330).unwrap();
        assert_eq!(dash.total_active_cards, 1);
        let _analytics = study_engine::get_study_analytics(&conn, 330).unwrap();

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_phase6_knowledge_graph_pkm_and_suggestions() {
        let (root, db, vault, _) = temp_env("phase6_kg");
        let conn = Connection::open(&db).unwrap();

        let n1 = notes_engine::save_note_record(
            &conn,
            &vault,
            None,
            "Judicial Review",
            "Judicial review in India protects [[Fundamental Rights]] #polity #upsc",
            None,
            None,
            None,
            false,
        )
        .unwrap();
        let n2 = notes_engine::save_note_record(
            &conn,
            &vault,
            None,
            "Basic Structure Doctrine",
            "Kesavananda Bharati established basic structure #polity #upsc",
            None,
            None,
            None,
            false,
        )
        .unwrap();

        let synced = knowledge_graph::sync_entities_from_workspace(&conn).unwrap();
        assert!(synced >= 2);

        let e1: String = conn
            .query_row(
                "SELECT id FROM knowledge_entities WHERE entity_type='note' AND ref_id=?1",
                params![n1.note.id],
                |r| r.get(0),
            )
            .unwrap();
        let e2: String = conn
            .query_row(
                "SELECT id FROM knowledge_entities WHERE entity_type='note' AND ref_id=?1",
                params![n2.note.id],
                |r| r.get(0),
            )
            .unwrap();

        // Manual relationship + bidirectional duplicate check
        let rel = knowledge_graph::create_relationship(
            &conn,
            &e1,
            &e2,
            "supports",
            None,
            true,
            "Judicial review enforces basic structure",
            "manual",
        )
        .unwrap();
        assert!(knowledge_graph::create_relationship(
            &conn,
            &e2,
            &e1,
            "supports",
            None,
            true,
            "dup",
            "manual"
        )
        .is_err());

        // Graph neighborhood traversal & filtering
        let sub = knowledge_graph::get_graph_neighborhood(&conn, Some(&e1), 2, &[], &[], false, 40).unwrap();
        assert_eq!(sub.nodes.len(), 2);
        assert_eq!(sub.edges.len(), 1);
        assert_eq!(sub.edges[0].id, rel.id);

        // Discovery & suggestion reject/accept workflow (never creates relationship without approval)
        knowledge_graph::delete_relationship(&conn, &rel.id, true).unwrap();
        let discovered = knowledge_ai::discover_smart_connections(&conn).unwrap();
        assert!(discovered >= 1);
        let sugs = knowledge_ai::list_connection_suggestions(&conn, Some("pending")).unwrap();
        assert!(!sugs.is_empty());

        // Rejecting suggestion must leave 0 edges
        knowledge_ai::review_connection_suggestion(&conn, &sugs[0].id, "rejected", None).unwrap();
        let after_rej = knowledge_graph::get_graph_neighborhood(&conn, Some(&e1), 2, &[], &[], false, 40).unwrap();
        assert_eq!(after_rej.edges.len(), 0);

        // Concept review queue & research traceability
        let proj = knowledge_graph::create_research_project(&conn, "Constitutional Study", "Compare doctrines", "JR supports basic structure").unwrap();
        let proj_src = knowledge_graph::link_research_source(&conn, &proj.project.id, "note", &n1.note.id, "Judicial Review", false, None, None).unwrap();
        assert!(knowledge_graph::add_research_finding(&conn, &proj.project.id, None, "evidence", "Unsourced", "missing-src", "", true).is_err());
        let proj_found = knowledge_graph::add_research_finding(&conn, &proj.project.id, None, "evidence", "Grounded quote", &proj_src.sources[0].id, "protects Fundamental Rights", true).unwrap();
        assert_eq!(proj_found.findings.len(), 1);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_phase7_productivity_tasks_projects_goals_and_calendar() {
        let (root, db, _vault, _) = temp_env("phase7_prod");
        let conn = Connection::open(&db).unwrap();

        // 1. Goal -> Project -> Tasks & genuine progress calculation
        let goal = productivity_engine::create_goal(
            &conn,
            "Clear UPSC Prelims",
            "Complete GS revision",
            "learning",
            "quarterly",
            "chapters",
            20.0,
            None,
            "Finish Polity & Economy",
            None,
            None,
        )
        .unwrap();
        assert!(productivity_engine::confirm_goal_completion(&conn, &goal.id, false).is_err());

        let proj = productivity_engine::create_project(
            &conn,
            "Polity Revision",
            "Core GS2",
            "Revise articles",
            None,
            "high",
            Some(&goal.id),
            None,
        )
        .unwrap();

        let t1 = productivity_engine::create_task(
            &conn,
            CreateTaskInput {
                title: "Read Laxmikanth Ch 1".to_string(),
                description: None,
                priority: Some("high".to_string()),
                status: Some("next".to_string()),
                start_date: None,
                due_date: Some("2026-12-25T10:00:00Z".to_string()),
                estimated_mins: Some(60),
                tags_csv: Some("upsc,polity".to_string()),
                project_id: Some(proj.project.id.clone()),
                goal_id: Some(goal.id.clone()),
                linked_note_id: None,
                linked_research_project_id: None,
                recurrence_rule: Some("weekly".to_string()),
                is_draft: Some(false),
            },
        )
        .unwrap();
        let t2 = productivity_engine::create_task(
            &conn,
            CreateTaskInput {
                title: "Solve Polity PYQs".to_string(),
                description: None,
                priority: Some("medium".to_string()),
                status: Some("inbox".to_string()),
                start_date: None,
                due_date: None,
                estimated_mins: Some(45),
                tags_csv: None,
                project_id: Some(proj.project.id.clone()),
                goal_id: Some(goal.id.clone()),
                linked_note_id: None,
                linked_research_project_id: None,
                recurrence_rule: None,
                is_draft: Some(false),
            },
        )
        .unwrap();

        // Dependency blocks t2 until t1 is completed
        productivity_engine::add_task_dependency(&conn, &t2.id, &t1.id).unwrap();
        assert!(productivity_engine::set_task_status(&conn, &t2.id, "completed").is_err());

        // Completing recurring t1 spawns next week's occurrence
        productivity_engine::set_task_status(&conn, &t1.id, "completed").unwrap();
        productivity_engine::set_task_status(&conn, &t2.id, "completed").unwrap();

        let refreshed_proj = productivity_engine::get_project_detail(&conn, &proj.project.id).unwrap();
        assert_eq!(refreshed_proj.project.completed_tasks, 2);

        // 2. Calendar conflict detection & recurrence expansion
        productivity_engine::create_calendar_event(
            &conn,
            "Study Block",
            "",
            "time_block",
            "2026-12-24T09:00:00Z",
            "2026-12-24T11:00:00Z",
            false,
            Some("daily"),
            330,
            Some(&t1.id),
            None,
        )
        .unwrap();
        productivity_engine::create_calendar_event(
            &conn,
            "Mock Test",
            "",
            "event",
            "2026-12-24T10:00:00Z",
            "2026-12-24T12:00:00Z",
            false,
            None,
            330,
            None,
            None,
        )
        .unwrap();
        let cal = productivity_engine::list_calendar_items(&conn, "2026-12-24T00:00:00Z", "2026-12-26T00:00:00Z").unwrap();
        assert!(cal.iter().any(|c| c.has_conflict));

        // 3. Reminder dedup & Habit logging
        productivity_engine::create_reminder(&conn, "task", Some(&t1.id), "Polity Check", "2026-12-24T08:00:00Z", 330).unwrap();
        assert!(productivity_engine::create_reminder(&conn, "task", Some(&t1.id), "Polity Check", "2026-12-24T08:00:00Z", 330).is_err());

        let hab = productivity_engine::create_habit(&conn, "Daily Newspaper", "", "positive", "daily", 7).unwrap();
        let (_, _, today_str) = srs_fsrs::local_day_bounds_utc(Utc::now(), 330);
        productivity_engine::log_habit(&conn, &hab.id, &today_str, 1, "Done").unwrap();
        let habits = productivity_engine::list_habits(&conn, 330).unwrap();
        assert!(habits[0].current_streak >= 1);

        // 4. Focus session excludes paused time & logs actual_mins onto task
        let fs_start = Utc::now();
        let fs = productivity_engine::start_focus_session(&conn, "Deep Work", Some(&t1.id), None, None).unwrap();
        productivity_engine::pause_focus_session(&conn, &fs.id, fs_start + chrono::Duration::seconds(180)).unwrap();
        productivity_engine::resume_focus_session(&conn, &fs.id, fs_start + chrono::Duration::seconds(780)).unwrap();
        let fs_done = productivity_engine::finish_focus_session(&conn, &fs.id, "Solid", fs_start + chrono::Duration::seconds(900)).unwrap();
        assert_eq!(fs_done.active_seconds, 300);

        let dash = productivity_engine::get_productivity_dashboard(&conn, 330).unwrap();
        assert!(dash.completed_tasks_count >= 2);

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_phase8_finance_decimal_transfers_budgets_and_security() {
        let (root, db, _vault, _) = temp_env("phase8_fin");
        let mut conn = Connection::open(&db).unwrap();

        // 1. Exact decimal parser & formatter (no float rounding drift)
        assert_eq!(finance_engine::parse_decimal_to_minor("1234.56", false).unwrap(), 123456);
        assert_eq!(finance_engine::parse_decimal_to_minor("₹1,000.5", false).unwrap(), 100050);
        assert!(finance_engine::parse_decimal_to_minor("-50.00", false).is_err());
        assert!(finance_engine::parse_decimal_to_minor("12.345", false).is_err());
        assert_eq!(finance_engine::format_minor_units(123456, "INR"), "₹1,234.56");

        // 2. Accounts, income, expense, and internal transfer isolation
        let cash = finance_engine::create_account(&conn, "Wallet Cash", "cash", Some("INR"), "1000.00", "").unwrap();
        let bank = finance_engine::create_account(&conn, "HDFC Savings", "savings", Some("INR"), "5000.00", "HDFC").unwrap();

        finance_engine::create_transaction(
            &conn,
            None,
            CreateTransactionInput {
                tx_type: "income".to_string(),
                title: "Freelance Stipend".to_string(),
                amount_decimal: "2500.25".to_string(),
                currency: Some("INR".to_string()),
                tx_date: "2026-12-24".to_string(),
                account_id: bank.id.clone(),
                to_account_id: None,
                category_id: Some("cat_inc_freelance".to_string()),
                payment_method: None,
                description: None,
                tags_csv: None,
                notes: None,
                receipt_path: None,
                allow_duplicate: Some(false),
            },
        )
        .unwrap();

        finance_engine::create_transaction(
            &conn,
            None,
            CreateTransactionInput {
                tx_type: "expense".to_string(),
                title: "Textbook Purchase".to_string(),
                amount_decimal: "450.75".to_string(),
                currency: Some("INR".to_string()),
                tx_date: "2026-12-24".to_string(),
                account_id: cash.id.clone(),
                to_account_id: None,
                category_id: Some("cat_exp_education".to_string()),
                payment_method: None,
                description: None,
                tags_csv: None,
                notes: None,
                receipt_path: None,
                allow_duplicate: Some(false),
            },
        )
        .unwrap();

        // Transfer must move balance cleanly WITHOUT inflating income/expense or budgets
        finance_engine::create_transaction(
            &conn,
            None,
            CreateTransactionInput {
                tx_type: "transfer".to_string(),
                title: "ATM Withdrawal".to_string(),
                amount_decimal: "1000.00".to_string(),
                currency: Some("INR".to_string()),
                tx_date: "2026-12-24".to_string(),
                account_id: bank.id.clone(),
                to_account_id: Some(cash.id.clone()),
                category_id: None,
                payment_method: None,
                description: None,
                tags_csv: None,
                notes: None,
                receipt_path: None,
                allow_duplicate: Some(false),
            },
        )
        .unwrap();

        // Bank: 5000.00 + 2500.25 - 1000.00 = 6500.25 (650025); Cash: 1000.00 - 450.75 + 1000.00 = 1549.25 (154925)
        let accounts = finance_engine::list_accounts(&conn, false).unwrap();
        assert_eq!(accounts.iter().find(|a| a.id == bank.id).unwrap().current_balance_minor, 650025);
        assert_eq!(accounts.iter().find(|a| a.id == cash.id).unwrap().current_balance_minor, 154925);

        // Account with history cannot be deleted silently
        assert!(finance_engine::delete_account(&conn, &bank.id, true).is_err());

        // 3. Budget utilization ignores transfers
        finance_engine::create_budget(&conn, "December Budget", "monthly", "2026-12-01", "2026-12-31", "1000.00").unwrap();
        let dash = finance_engine::get_finance_dashboard(&conn, "2026-12").unwrap();
        assert_eq!(dash.total_income_minor, 250025);
        assert_eq!(dash.total_expenses_minor, 45075);
        assert_eq!(dash.budgets[0].actual_spent_minor, 45075);

        // 4. Recurring rules require confirmation & prevent duplicate due posting
        let rec = finance_engine::create_recurring_rule(&conn, "Rent", "expense", "8000.00", &bank.id, None, Some("cat_exp_housing"), "monthly", "2026-12-01").unwrap();
        assert!(finance_engine::post_recurring_occurrence(&conn, &rec.id, false).is_err());
        finance_engine::post_recurring_occurrence(&conn, &rec.id, true).unwrap();

        // 5. CSV import preview detects duplicate + bad rows safely
        let csv_sample = "date,type,title,amount,category\n2026-12-24,expense,Textbook Purchase,450.75,Education\nbad-date,expense,Invalid,10.00,Food\n2026-12-24,expense,Coffee,120.00,Food";
        let prev = finance_engine::preview_csv_transactions(&conn, csv_sample, &cash.id);
        assert_eq!(prev.len(), 3);
        assert!(prev[0].is_duplicate);
        assert!(prev[1].error.is_some());
        let imp = finance_engine::commit_csv_import(&conn, csv_sample, &cash.id, true).unwrap();
        assert_eq!(imp.imported_count, 1);
        assert_eq!(imp.skipped_duplicates, 1);
        assert_eq!(imp.error_count, 1);

        // 6. Savings confirmation & Debt tracking
        let sg = finance_engine::create_savings_goal(&conn, "Emergency Fund", "Emergency", "50000.00", "5000.00", None, Some(&bank.id), None).unwrap();
        assert!(finance_engine::add_savings_contribution(&mut conn, &sg.id, "2000.00", None, false, "unconfirmed").is_err());
        let sg_done = finance_engine::add_savings_contribution(&mut conn, &sg.id, "2000.00", None, true, "Monthly save").unwrap();
        assert_eq!(sg_done.current_saved_minor, 200000);

        let debt = finance_engine::create_debt(&conn, "Education Loan", "education", "SBI", "100000.00", "80000.00", Some(850), Some("5000.00"), Some(5), None).unwrap();
        let debt_after = finance_engine::record_debt_payment(&mut conn, &debt.id, "5000.00", "Dec EMI").unwrap();
        assert!(debt_after.outstanding_minor < 8000000);

        // 7. Finance lock verifies PIN via salted SHA-256
        finance_engine::set_finance_lock(&conn, None, Some("4321")).unwrap();
        assert!(finance_engine::verify_finance_lock(&conn, "4321").unwrap());
        assert!(!finance_engine::verify_finance_lock(&conn, "0000").unwrap());

        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn test_phase9_digital_vault_security_versions_and_expiry() {
        let (root, db, _vault, _backups) = temp_env("phase9_vault");
        let mut conn = Connection::open(&db).unwrap();
        let vault_files = root.join("digital_vault");
        fs::create_dir_all(&vault_files).unwrap();

        let src_v1 = root.join("policy_v1.txt");
        fs::write(&src_v1, "Health Insurance Policy\nPolicy No: POL-987654\nPremium: 12000").unwrap();
        let imported = vault_engine::import_vault_file(
            &mut conn,
            &vault_files,
            &src_v1,
            Some("Health Policy"),
            None,
            Some("Insurance Documents"),
            false,
        )
        .unwrap();
        assert_eq!(imported.document.active_version_num, 1);

        // Duplicate rejection
        assert!(vault_engine::import_vault_file(
            &mut conn,
            &vault_files,
            &src_v1,
            None,
            None,
            None,
            false
        )
        .is_err());

        // Masking sensitive values by default
        assert_eq!(vault_engine::mask_sensitive_value("123456789012"), "********9012");

        // Version 2 attach + diff
        let src_v2 = root.join("policy_v2.txt");
        fs::write(&src_v2, "Health Insurance Policy\nPolicy No: POL-987654\nPremium: 14500\nRenewed").unwrap();
        let v2_detail = vault_engine::attach_vault_new_version(
            &mut conn,
            &vault_files,
            &imported.document.id,
            &src_v2,
            "Annual renewal upload",
        )
        .unwrap();
        assert_eq!(v2_detail.document.active_version_num, 2);
        let diff = vault_engine::compare_vault_versions(&conn, &imported.document.id, 1, 2).unwrap();
        assert!(!diff.added_lines.is_empty());

        // Expiry + 90/30/7/1 reminders + renewal confirmation check
        let exp = vault_engine::add_expiry_record(
            &conn,
            &imported.document.id,
            "renewal",
            "2099-12-31",
            "Health renewal",
            &[90, 30, 7, 1],
        )
        .unwrap();
        assert_eq!(vault_engine::list_vault_reminders(&conn).unwrap().len(), 4);
        assert!(vault_engine::mark_expiry_renewed(&conn, &exp.id, false).is_err());
        vault_engine::mark_expiry_renewed(&conn, &exp.id, true).unwrap();

        let integrity = vault_engine::verify_vault_integrity(&conn, &vault_files).unwrap();
        assert_eq!(integrity.verified_hashes, 1);

        let _ = fs::remove_dir_all(root);
    }
}
