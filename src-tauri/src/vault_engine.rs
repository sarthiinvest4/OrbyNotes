use crate::notes_engine::{now_iso, resolve_inside_dir};
use chrono::{Duration, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use uuid::Uuid;

const MAX_VAULT_BYTES: u64 = 150 * 1024 * 1024;

pub const VAULT_CATEGORIES: &[&str] = &[
    "Identity Documents",
    "Educational Certificates",
    "Employment Documents",
    "Financial Documents",
    "Bank Statements",
    "Tax Documents",
    "Insurance Documents",
    "Medical Documents",
    "Property Documents",
    "Vehicle Documents",
    "Bills and Receipts",
    "Warranty Documents",
    "Legal Documents",
    "Travel Documents",
    "Custom Categories",
];

pub fn mask_sensitive_value(raw: &str) -> String {
    let chars: Vec<char> = raw.trim().chars().collect();
    if chars.len() <= 4 {
        "••••".to_string()
    } else {
        let keep: String = chars[chars.len() - 4..].iter().collect();
        format!("{}{}", "•".repeat(chars.len() - 4), keep)
    }
}

fn allowed_vault_ext(ext: &str) -> bool {
    matches!(
        ext.to_lowercase().as_str(),
        "pdf" | "jpg" | "jpeg" | "png" | "webp" | "tif" | "tiff" | "docx" | "xlsx" | "txt" | "md"
    )
}

fn sha256_bytes(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn log_vault_audit(conn: &Connection, action_type: &str, vault_doc_id: &str) {
    let _ = conn.execute(
        "INSERT INTO vault_audit_history (id, action_type, vault_doc_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![Uuid::new_v4().to_string(), action_type, vault_doc_id, now_iso()],
    );
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultFolderRecord {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultExtractedFieldRecord {
    pub id: String,
    pub vault_doc_id: String,
    pub field_name: String,
    pub display_value: String,
    pub confidence: Option<f64>,
    pub page_number: Option<i64>,
    pub is_sensitive: bool,
    pub status: String,
    pub source_excerpt: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultDocumentVersionRecord {
    pub id: String,
    pub vault_doc_id: String,
    pub version_num: i64,
    pub sha256_hash: String,
    pub file_size_bytes: i64,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultExpiryRecord {
    pub id: String,
    pub vault_doc_id: String,
    pub doc_title: String,
    pub lifecycle_type: String,
    pub expiry_date: String,
    pub renewal_status: String,
    pub renewed_at: Option<String>,
    pub notes: String,
    pub days_remaining: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultReminderRecord {
    pub id: String,
    pub expiry_id: String,
    pub vault_doc_id: String,
    pub doc_title: String,
    pub days_before: i64,
    pub remind_on_date: String,
    pub status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultDocumentRecord {
    pub id: String,
    pub linked_document_id: Option<String>,
    pub folder_id: Option<String>,
    pub title: String,
    pub original_filename: String,
    pub mime_ext: String,
    pub file_size_bytes: i64,
    pub sha256_hash: String,
    pub category: String,
    pub ai_suggested_category: Option<String>,
    pub category_approved: bool,
    pub description: String,
    pub tags: Vec<String>,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub deleted_at: Option<String>,
    pub active_version_num: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultDocumentDetail {
    pub document: VaultDocumentRecord,
    pub plain_text_preview: String,
    pub extracted_fields: Vec<VaultExtractedFieldRecord>,
    pub versions: Vec<VaultDocumentVersionRecord>,
    pub expiries: Vec<VaultExpiryRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultVersionDiff {
    pub version_a: i64,
    pub version_b: i64,
    pub added_lines: Vec<String>,
    pub removed_lines: Vec<String>,
    pub disclaimer: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultSearchFilter {
    pub query: Option<String>,
    pub category: Option<String>,
    pub folder_id: Option<String>,
    pub mime_ext: Option<String>,
    pub expiring_only: Option<bool>,
    pub include_archived: Option<bool>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct VaultBackupManifest {
    pub created_at: String,
    pub document_count: usize,
    pub total_bytes: u64,
    pub verified_hashes: usize,
}

// ================================ FOLDERS & IMPORT ================================

pub fn create_vault_folder(conn: &Connection, name: &str, parent_id: Option<&str>) -> Result<VaultFolderRecord, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO vault_folders (id, name, parent_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![id, clean, parent_id.map(str::trim).filter(|s| !s.is_empty()), now],
    )
    .map_err(|e| e.to_string())?;
    Ok(VaultFolderRecord {
        id,
        name: clean.to_string(),
        parent_id: parent_id.map(str::to_string),
        created_at: now,
    })
}

pub fn list_vault_folders(conn: &Connection) -> Result<Vec<VaultFolderRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, name, parent_id, created_at FROM vault_folders ORDER BY name ASC")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VaultFolderRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
                created_at: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn import_vault_file(
    conn: &mut Connection,
    vault_files_dir: &Path,
    source_path: &Path,
    title: Option<&str>,
    folder_id: Option<&str>,
    category: Option<&str>,
    allow_duplicate: bool,
) -> Result<VaultDocumentDetail, String> {
    if !source_path.is_file() {
        return Err("Selected source document file does not exist".to_string());
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !allowed_vault_ext(&ext) {
        return Err(format!("Unsupported vault document format '.{ext}'"));
    }
    let bytes = fs::read(source_path).map_err(|e| format!("Failed reading document: {e}"))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_VAULT_BYTES {
        return Err("Document size invalid (must be 1 byte to 150 MB)".to_string());
    }

    let hash = sha256_bytes(&bytes);
    if !allow_duplicate {
        let dup: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM vault_documents WHERE sha256_hash = ?1 AND deleted_at IS NULL",
                params![hash],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if dup > 0 {
            return Err("DUPLICATE_VAULT_DOC: An identical document with the same SHA-256 checksum is already in your Digital Vault.".to_string());
        }
    }

    let doc_id = Uuid::new_v4().to_string();
    let orig_name = source_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document")
        .to_string();
    let doc_title = title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&orig_name)
        .to_string();
    let rel_name = format!("{doc_id}_v1.{ext}");
    fs::create_dir_all(vault_files_dir).map_err(|e| e.to_string())?;
    let dest = resolve_inside_dir(vault_files_dir, Path::new(&rel_name))?;
    if dest.exists() {
        return Err("Refusing to overwrite existing vault file".to_string());
    }
    fs::write(&dest, &bytes).map_err(|e| format!("Failed storing vault file: {e}"))?;

    let plain_text = if matches!(ext.as_str(), "txt" | "md") {
        String::from_utf8_lossy(&bytes).chars().take(24_000).collect()
    } else {
        String::new()
    };

    let cat = category
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Uncategorized");
    let now = now_iso();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO vault_documents
         (id, linked_document_id, folder_id, title, original_filename, stored_rel_path, mime_ext, file_size_bytes,
          sha256_hash, category, ai_suggested_category, category_approved, description, plain_text_cache,
          is_favorite, is_archived, deleted_at, active_version_num, created_at, updated_at)
         VALUES (?1, NULL, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, 1, '', ?10, 0, 0, NULL, 1, ?11, ?11)",
        params![
            doc_id,
            folder_id.map(str::trim).filter(|s| !s.is_empty()),
            doc_title,
            orig_name,
            rel_name,
            ext,
            bytes.len() as i64,
            hash,
            cat,
            plain_text,
            now
        ],
    )
    .map_err(|e| format!("Failed inserting vault_documents: {e}"))?;

    tx.execute(
        "INSERT INTO vault_document_versions
         (id, vault_doc_id, version_num, stored_rel_path, sha256_hash, file_size_bytes, extracted_text_snapshot, notes, created_at)
         VALUES (?1, ?2, 1, ?3, ?4, ?5, ?6, 'Initial import', ?7)",
        params![
            Uuid::new_v4().to_string(),
            doc_id,
            rel_name,
            hash,
            bytes.len() as i64,
            plain_text,
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    log_vault_audit(conn, "import_document", &doc_id);
    get_vault_document_detail(conn, &doc_id, false)
}

pub fn attach_vault_new_version(
    conn: &mut Connection,
    vault_files_dir: &Path,
    vault_doc_id: &str,
    source_path: &Path,
    notes: &str,
) -> Result<VaultDocumentDetail, String> {
    if !source_path.is_file() {
        return Err("Replacement document file not found".to_string());
    }
    let ext = source_path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    if !allowed_vault_ext(&ext) {
        return Err(format!("Unsupported format '.{ext}'"));
    }
    let bytes = fs::read(source_path).map_err(|e| e.to_string())?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_VAULT_BYTES {
        return Err("Invalid file size".to_string());
    }
    let hash = sha256_bytes(&bytes);
    let next_ver: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(version_num), 0) + 1 FROM vault_document_versions WHERE vault_doc_id = ?1",
            params![vault_doc_id.trim()],
            |r| r.get(0),
        )
        .map_err(|e| e.to_string())?;

    let rel_name = format!("{}_v{}.{}", vault_doc_id.trim(), next_ver, ext);
    let dest = resolve_inside_dir(vault_files_dir, Path::new(&rel_name))?;
    fs::write(&dest, &bytes).map_err(|e| e.to_string())?;
    let plain_text = if matches!(ext.as_str(), "txt" | "md") {
        String::from_utf8_lossy(&bytes).chars().take(24_000).collect()
    } else {
        String::new()
    };
    let now = now_iso();

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO vault_document_versions (id, vault_doc_id, version_num, stored_rel_path, sha256_hash, file_size_bytes, extracted_text_snapshot, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            Uuid::new_v4().to_string(),
            vault_doc_id.trim(),
            next_ver,
            rel_name,
            hash,
            bytes.len() as i64,
            plain_text,
            notes.trim(),
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE vault_documents SET stored_rel_path = ?1, mime_ext = ?2, file_size_bytes = ?3, sha256_hash = ?4, plain_text_cache = CASE WHEN ?5 != '' THEN ?5 ELSE plain_text_cache END, active_version_num = ?6, updated_at = ?7 WHERE id = ?8",
        params![rel_name, ext, bytes.len() as i64, hash, plain_text, next_ver, now, vault_doc_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;

    log_vault_audit(conn, "add_version", vault_doc_id.trim());
    get_vault_document_detail(conn, vault_doc_id, false)
}

pub fn get_vault_document_detail(
    conn: &Connection,
    vault_doc_id: &str,
    reveal_sensitive: bool,
) -> Result<VaultDocumentDetail, String> {
    let did = vault_doc_id.trim();
    let row = conn
        .query_row(
            "SELECT id, linked_document_id, folder_id, title, original_filename, mime_ext, file_size_bytes,
                    sha256_hash, category, ai_suggested_category, category_approved, description, plain_text_cache,
                    is_favorite, is_archived, deleted_at, active_version_num, created_at, updated_at
             FROM vault_documents WHERE id = ?1",
            params![did],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?,
                    r.get::<_, Option<String>>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, i64>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, i64>(10)? != 0,
                    r.get::<_, String>(11)?,
                    r.get::<_, String>(12)?,
                    r.get::<_, i64>(13)? != 0,
                    r.get::<_, i64>(14)? != 0,
                    r.get::<_, Option<String>>(15)?,
                    r.get::<_, i64>(16)?,
                    r.get::<_, String>(17)?,
                    r.get::<_, String>(18)?,
                ))
            },
        )
        .map_err(|e| format!("Vault document not found: {e}"))?;

    let mut t_stmt = conn
        .prepare("SELECT t.name FROM vault_tags t JOIN vault_document_tags dt ON dt.tag_id = t.id WHERE dt.vault_doc_id = ?1")
        .map_err(|e| e.to_string())?;
    let tags: Vec<String> = t_stmt
        .query_map(params![did], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut f_stmt = conn
        .prepare("SELECT id, vault_doc_id, field_name, field_value, confidence, page_number, is_sensitive, status, source_excerpt FROM vault_extracted_fields WHERE vault_doc_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let extracted_fields: Vec<VaultExtractedFieldRecord> = f_stmt
        .query_map(params![did], |r| {
            let raw_val: String = r.get(3)?;
            let is_sens = r.get::<_, i64>(6)? != 0;
            Ok(VaultExtractedFieldRecord {
                id: r.get(0)?,
                vault_doc_id: r.get(1)?,
                field_name: r.get(2)?,
                display_value: if is_sens && !reveal_sensitive {
                    mask_sensitive_value(&raw_val)
                } else {
                    raw_val
                },
                confidence: r.get(4)?,
                page_number: r.get(5)?,
                is_sensitive: is_sens,
                status: r.get(7)?,
                source_excerpt: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut v_stmt = conn
        .prepare("SELECT id, vault_doc_id, version_num, sha256_hash, file_size_bytes, notes, created_at FROM vault_document_versions WHERE vault_doc_id = ?1 ORDER BY version_num DESC")
        .map_err(|e| e.to_string())?;
    let versions = v_stmt
        .query_map(params![did], |r| {
            Ok(VaultDocumentVersionRecord {
                id: r.get(0)?,
                vault_doc_id: r.get(1)?,
                version_num: r.get(2)?,
                sha256_hash: r.get(3)?,
                file_size_bytes: r.get(4)?,
                notes: r.get(5)?,
                created_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let today = Utc::now().date_naive();
    let mut e_stmt = conn
        .prepare("SELECT id, vault_doc_id, lifecycle_type, expiry_date, renewal_status, renewed_at, notes FROM vault_expiry_records WHERE vault_doc_id = ?1 ORDER BY expiry_date ASC")
        .map_err(|e| e.to_string())?;
    let expiries = e_stmt
        .query_map(params![did], |r| {
            let exp_str: String = r.get(3)?;
            let days_rem = NaiveDate::parse_from_str(&exp_str, "%Y-%m-%d")
                .map(|d| (d - today).num_days())
                .unwrap_or(0);
            Ok(VaultExpiryRecord {
                id: r.get(0)?,
                vault_doc_id: r.get(1)?,
                doc_title: row.3.clone(),
                lifecycle_type: r.get(2)?,
                expiry_date: exp_str,
                renewal_status: r.get(4)?,
                renewed_at: r.get(5)?,
                notes: r.get(6)?,
                days_remaining: days_rem,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(VaultDocumentDetail {
        document: VaultDocumentRecord {
            id: row.0,
            linked_document_id: row.1,
            folder_id: row.2,
            title: row.3,
            original_filename: row.4,
            mime_ext: row.5,
            file_size_bytes: row.6,
            sha256_hash: row.7,
            category: row.8,
            ai_suggested_category: row.9,
            category_approved: row.10,
            description: row.11,
            tags,
            is_favorite: row.13,
            is_archived: row.14,
            deleted_at: row.15,
            active_version_num: row.16,
            created_at: row.17,
            updated_at: row.18,
        },
        plain_text_preview: row.12,
        extracted_fields,
        versions,
        expiries,
    })
}

pub fn search_vault_documents(
    conn: &Connection,
    f: &VaultSearchFilter,
) -> Result<Vec<VaultDocumentRecord>, String> {
    let q = f.query.as_deref().map(str::trim).unwrap_or("");
    let cat = f.category.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let fid = f.folder_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let ext = f.mime_ext.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let inc_arch = if f.include_archived.unwrap_or(false) { 1 } else { 0 };
    let exp_only = if f.expiring_only.unwrap_or(false) { 1 } else { 0 };
    let limit = f.limit.unwrap_or(60).clamp(1, 150) as i64;
    let offset = f.offset.unwrap_or(0) as i64;

    let ids: Vec<String> = if !q.is_empty() {
        let fts_q = format!("\"{}\"*", q.replace('"', "\"\""));
        let mut stmt = conn
            .prepare(
                "SELECT vd.id FROM vault_documents vd
                 JOIN vault_docs_fts f ON f.vault_doc_id = vd.id
                 WHERE vault_docs_fts MATCH ?1
                   AND vd.deleted_at IS NULL
                   AND (?2 = 1 OR vd.is_archived = 0)
                   AND (?3 IS NULL OR vd.category = ?3)
                   AND (?4 IS NULL OR vd.folder_id = ?4)
                   AND (?5 IS NULL OR vd.mime_ext = ?5)
                   AND (?6 = 0 OR EXISTS (SELECT 1 FROM vault_expiry_records e WHERE e.vault_doc_id = vd.id AND e.renewal_status = 'active'))
                 ORDER BY vd.updated_at DESC LIMIT ?7 OFFSET ?8",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<String> = stmt
            .query_map(params![fts_q, inc_arch, cat, fid, ext, exp_only, limit, offset], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        rows
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT vd.id FROM vault_documents vd
                 WHERE vd.deleted_at IS NULL
                   AND (?1 = 1 OR vd.is_archived = 0)
                   AND (?2 IS NULL OR vd.category = ?2)
                   AND (?3 IS NULL OR vd.folder_id = ?3)
                   AND (?4 IS NULL OR vd.mime_ext = ?4)
                   AND (?5 = 0 OR EXISTS (SELECT 1 FROM vault_expiry_records e WHERE e.vault_doc_id = vd.id AND e.renewal_status = 'active'))
                 ORDER BY vd.is_favorite DESC, vd.updated_at DESC LIMIT ?6 OFFSET ?7",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<String> = stmt
            .query_map(params![inc_arch, cat, fid, ext, exp_only, limit, offset], |r| r.get(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        rows
    };

    Ok(ids
        .into_iter()
        .filter_map(|id| get_vault_document_detail(conn, &id, false).ok().map(|d| d.document))
        .collect())
}

pub fn update_vault_document(
    conn: &Connection,
    vault_doc_id: &str,
    title: Option<&str>,
    category: Option<&str>,
    description: Option<&str>,
    folder_id: Option<&str>,
    is_favorite: Option<bool>,
    plain_text_override: Option<&str>,
) -> Result<VaultDocumentDetail, String> {
    let now = now_iso();
    let clean_title = title.map(str::trim).filter(|s| !s.is_empty());
    let clean_cat = category.map(str::trim).filter(|s| !s.is_empty());
    let clean_desc = description.map(str::trim);
    let clean_folder = folder_id.map(str::trim).filter(|s| !s.is_empty());
    let fav_val = is_favorite.map(|b| if b { 1_i64 } else { 0_i64 });
    conn.execute(
        "UPDATE vault_documents
         SET title = COALESCE(?1, title),
             category = COALESCE(?2, category),
             category_approved = CASE WHEN ?2 IS NOT NULL THEN 1 ELSE category_approved END,
             description = COALESCE(?3, description),
             folder_id = COALESCE(?4, folder_id),
             is_favorite = COALESCE(?5, is_favorite),
             plain_text_cache = COALESCE(?6, plain_text_cache),
             updated_at = ?7
         WHERE id = ?8",
        params![
            clean_title,
            clean_cat,
            clean_desc,
            clean_folder,
            fav_val,
            plain_text_override,
            now,
            vault_doc_id.trim()
        ],
    )
    .map_err(|e| e.to_string())?;
    get_vault_document_detail(conn, vault_doc_id, false)
}

pub fn review_extracted_field(
    conn: &Connection,
    field_id: &str,
    corrected_value: Option<&str>,
    decision: &str, // "approved" | "corrected" | "rejected"
) -> Result<(), String> {
    let st = match decision.trim().to_lowercase().as_str() {
        "approved" | "corrected" | "rejected" => decision.trim().to_lowercase(),
        _ => return Err("Decision must be approved, corrected, or rejected".to_string()),
    };
    let now = now_iso();
    conn.execute(
        "UPDATE vault_extracted_fields SET field_value = COALESCE(?1, field_value), status = ?2, updated_at = ?3 WHERE id = ?4",
        params![corrected_value.map(str::trim).filter(|s| !s.is_empty()), st, now, field_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn compare_vault_versions(
    conn: &Connection,
    vault_doc_id: &str,
    version_a: i64,
    version_b: i64,
) -> Result<VaultVersionDiff, String> {
    let text_a: String = conn
        .query_row(
            "SELECT extracted_text_snapshot FROM vault_document_versions WHERE vault_doc_id = ?1 AND version_num = ?2",
            params![vault_doc_id.trim(), version_a],
            |r| r.get(0),
        )
        .map_err(|e| format!("Version {version_a} not found: {e}"))?;
    let text_b: String = conn
        .query_row(
            "SELECT extracted_text_snapshot FROM vault_document_versions WHERE vault_doc_id = ?1 AND version_num = ?2",
            params![vault_doc_id.trim(), version_b],
            |r| r.get(0),
        )
        .map_err(|e| format!("Version {version_b} not found: {e}"))?;

    let set_a: HashSet<&str> = text_a.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let set_b: HashSet<&str> = text_b.lines().map(str::trim).filter(|l| !l.is_empty()).collect();

    let added_lines: Vec<String> = set_b.difference(&set_a).take(60).map(|s| s.to_string()).collect();
    let removed_lines: Vec<String> = set_a.difference(&set_b).take(60).map(|s| s.to_string()).collect();

    Ok(VaultVersionDiff {
        version_a,
        version_b,
        added_lines,
        removed_lines,
        disclaimer: "Textual snapshot diff only; does not determine legal validity or equivalence.".to_string(),
    })
}

// ================================ EXPIRY, RENEWAL & REMINDERS ================================

pub fn add_expiry_record(
    conn: &Connection,
    vault_doc_id: &str,
    lifecycle_type: &str,
    expiry_date: &str,
    notes: &str,
    intervals_days: &[i64],
) -> Result<VaultExpiryRecord, String> {
    let exp_d = NaiveDate::parse_from_str(expiry_date.trim(), "%Y-%m-%d")
        .map_err(|_| "Invalid expiry_date; expected YYYY-MM-DD".to_string())?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO vault_expiry_records (id, vault_doc_id, lifecycle_type, expiry_date, renewal_status, renewed_at, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', NULL, ?5, ?6, ?6)",
        params![id, vault_doc_id.trim(), lifecycle_type.trim(), expiry_date.trim(), notes.trim(), now],
    )
    .map_err(|e| e.to_string())?;

    let ints = if intervals_days.is_empty() {
        &[90, 30, 7, 1][..]
    } else {
        intervals_days
    };
    for days in ints {
        let r_date = (exp_d - Duration::days((*days).max(0))).format("%Y-%m-%d").to_string();
        let dedup = format!("{}:{}:{}", id, days, r_date);
        let _ = conn.execute(
            "INSERT OR IGNORE INTO vault_reminders (id, expiry_id, vault_doc_id, days_before, remind_on_date, status, dedup_key, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 'scheduled', ?6, ?7, ?7)",
            params![Uuid::new_v4().to_string(), id, vault_doc_id.trim(), days, r_date, dedup, now],
        );
    }

    list_expiries(conn)?.into_iter().find(|e| e.id == id).ok_or_else(|| "Expiry lookup failed".to_string())
}

pub fn list_expiries(conn: &Connection) -> Result<Vec<VaultExpiryRecord>, String> {
    let today = Utc::now().date_naive();
    let mut stmt = conn
        .prepare(
            "SELECT e.id, e.vault_doc_id, d.title, e.lifecycle_type, e.expiry_date, e.renewal_status, e.renewed_at, e.notes
             FROM vault_expiry_records e JOIN vault_documents d ON d.id = e.vault_doc_id
             WHERE d.deleted_at IS NULL
             ORDER BY e.expiry_date ASC LIMIT 80",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            let exp_s: String = r.get(4)?;
            let days_rem = NaiveDate::parse_from_str(&exp_s, "%Y-%m-%d")
                .map(|d| (d - today).num_days())
                .unwrap_or(0);
            Ok(VaultExpiryRecord {
                id: r.get(0)?,
                vault_doc_id: r.get(1)?,
                doc_title: r.get(2)?,
                lifecycle_type: r.get(3)?,
                expiry_date: exp_s,
                renewal_status: r.get(5)?,
                renewed_at: r.get(6)?,
                notes: r.get(7)?,
                days_remaining: days_rem,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn mark_expiry_renewed(
    conn: &Connection,
    expiry_id: &str,
    confirm_renewed: bool,
) -> Result<(), String> {
    if !confirm_renewed {
        return Err("Explicit confirmation is required before marking a document renewed.".to_string());
    }
    let now = now_iso();
    conn.execute(
        "UPDATE vault_expiry_records SET renewal_status = 'renewed', renewed_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now, expiry_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_vault_reminders(conn: &Connection) -> Result<Vec<VaultReminderRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT r.id, r.expiry_id, r.vault_doc_id, d.title, r.days_before, r.remind_on_date, r.status
             FROM vault_reminders r JOIN vault_documents d ON d.id = r.vault_doc_id
             WHERE r.status != 'dismissed' ORDER BY r.remind_on_date ASC LIMIT 60",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(VaultReminderRecord {
                id: r.get(0)?,
                expiry_id: r.get(1)?,
                vault_doc_id: r.get(2)?,
                doc_title: r.get(3)?,
                days_before: r.get(4)?,
                remind_on_date: r.get(5)?,
                status: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn verify_vault_integrity(conn: &Connection, vault_files_dir: &Path) -> Result<VaultBackupManifest, String> {
    let mut stmt = conn
        .prepare("SELECT stored_rel_path, sha256_hash, file_size_bytes FROM vault_documents WHERE deleted_at IS NULL")
        .map_err(|e| e.to_string())?;
    let rows: Vec<(String, String, i64)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    let mut verified = 0usize;
    let mut total_bytes = 0u64;
    for (rel, expected_hash, sz) in &rows {
        total_bytes += (*sz).max(0) as u64;
        if let Ok(abs) = resolve_inside_dir(vault_files_dir, Path::new(rel)) {
            if let Ok(bytes) = fs::read(abs) {
                if sha256_bytes(&bytes) == *expected_hash {
                    verified += 1;
                }
            }
        }
    }
    Ok(VaultBackupManifest {
        created_at: now_iso(),
        document_count: rows.len(),
        total_bytes,
        verified_hashes: verified,
    })
}

pub fn delete_vault_document(conn: &Connection, vault_doc_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a vault document requires explicit confirmation".to_string());
    }
    conn.execute(
        "UPDATE vault_documents SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), vault_doc_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    log_vault_audit(conn, "soft_delete_document", vault_doc_id.trim());
    Ok(())
}

pub fn link_vault_doc_to_finance(
    conn: &Connection,
    vault_doc_id: &str,
    tx_id: Option<&str>,
    debt_id: Option<&str>,
    account_id: Option<&str>,
) -> Result<(), String> {
    conn.execute(
        "INSERT INTO vault_finance_links (id, vault_doc_id, tx_id, debt_id, account_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            vault_doc_id.trim(),
            tx_id.map(str::trim).filter(|s| !s.is_empty()),
            debt_id.map(str::trim).filter(|s| !s.is_empty()),
            account_id.map(str::trim).filter(|s| !s.is_empty()),
            now_iso()
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}
