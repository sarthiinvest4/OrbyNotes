use crate::migrations;
use crate::notes_engine::{
    create_folder, get_note_by_id, list_folders, now_iso, resolve_inside_dir, save_note_record,
    validate_safe_relative_md,
};
use chrono::Utc;
use rusqlite::{backup::Backup, Connection};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BackupFileEntry {
    pub relative_path: String,
    pub sha256: String,
    pub size_bytes: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BackupManifest {
    pub backup_name: String,
    pub created_at: String,
    pub app_name: String,
    pub db_file: String,
    pub db_sha256: String,
    pub note_count: i64,
    pub files: Vec<BackupFileEntry>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BackupSummary {
    pub backup_name: String,
    pub created_at: String,
    pub note_count: i64,
    pub file_count: usize,
    pub verified: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImportMarkdownInput {
    pub filename: String,
    pub content: String,
    pub folder_path: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ImportItemStatus {
    pub source_filename: String,
    pub success: bool,
    pub saved_file_path: Option<String>,
    pub error: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ImportReport {
    pub imported_count: usize,
    pub failed_count: usize,
    pub items: Vec<ImportItemStatus>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ExportedNoteFile {
    pub filename: String,
    pub content: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ExportReport {
    pub exported_count: usize,
    pub export_folder_name: String,
    pub files: Vec<ExportedNoteFile>,
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let bytes = fs::read(path).map_err(|e| format!("Failed reading file for checksum: {e}"))?;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    Ok(format!("{:x}", hasher.finalize()))
}

pub fn create_backup(
    db_path: &Path,
    vault_dir: &Path,
    backups_dir: &Path,
) -> Result<BackupManifest, String> {
    fs::create_dir_all(backups_dir).map_err(|e| format!("Failed creating backups dir: {e}"))?;
    let stamp = Utc::now().format("%Y%m%d_%H%M%S_%3f").to_string();
    let backup_name = format!("backup_{stamp}");
    let staging_dir = backups_dir.join(format!("_staging_{stamp}"));
    let final_dir = backups_dir.join(&backup_name);

    let result = (|| -> Result<BackupManifest, String> {
        let staging_vault = staging_dir.join("vault");
        fs::create_dir_all(&staging_vault)
            .map_err(|e| format!("Failed creating staging vault dir: {e}"))?;

        let dst_db_path = staging_dir.join("orbynotes.db");
        {
            let src_conn =
                Connection::open(db_path).map_err(|e| format!("Failed opening source DB: {e}"))?;
            let mut dst_conn = Connection::open(&dst_db_path)
                .map_err(|e| format!("Failed creating backup DB: {e}"))?;
            let backup = Backup::new(&src_conn, &mut dst_conn)
                .map_err(|e| format!("Failed initializing SQLite backup: {e}"))?;
            backup
                .run_to_completion(16, Duration::from_millis(5), None)
                .map_err(|e| format!("SQLite hot backup interrupted: {e}"))?;
        }

        let note_count: i64 = {
            let conn = Connection::open(&dst_db_path)
                .map_err(|e| format!("Failed verifying backup DB: {e}"))?;
            conn.query_row(
                "SELECT COUNT(*) FROM notes WHERE deleted_at IS NULL",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0)
        };

        let mut files = Vec::new();
        if vault_dir.exists() {
            for entry in fs::read_dir(vault_dir).map_err(|e| format!("Vault scan failed: {e}"))? {
                let entry = entry.map_err(|e| format!("Vault entry error: {e}"))?;
                let src_path = entry.path();
                if src_path.is_file() {
                    let fname = entry.file_name().to_string_lossy().to_string();
                    let dst_path = staging_vault.join(&fname);
                    fs::copy(&src_path, &dst_path)
                        .map_err(|e| format!("Failed copying vault file {fname}: {e}"))?;
                    let meta = fs::metadata(&dst_path)
                        .map_err(|e| format!("Failed reading metadata for {fname}: {e}"))?;
                    files.push(BackupFileEntry {
                        relative_path: format!("vault/{fname}"),
                        sha256: sha256_file(&dst_path)?,
                        size_bytes: meta.len(),
                    });
                }
            }
        }

        let db_sha = sha256_file(&dst_db_path)?;
        let manifest = BackupManifest {
            backup_name: backup_name.clone(),
            created_at: now_iso(),
            app_name: "OrbyNotes".to_string(),
            db_file: "orbynotes.db".to_string(),
            db_sha256: db_sha,
            note_count,
            files,
        };

        let manifest_json = serde_json::to_string_pretty(&manifest)
            .map_err(|e| format!("Manifest serialize error: {e}"))?;
        fs::write(staging_dir.join("manifest.json"), manifest_json)
            .map_err(|e| format!("Failed writing backup manifest: {e}"))?;

        fs::rename(&staging_dir, &final_dir)
            .map_err(|e| format!("Failed finalizing backup directory: {e}"))?;

        Ok(manifest)
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&staging_dir);
    }
    result
}

pub fn verify_backup_dir(backups_dir: &Path, backup_name: &str) -> Result<BackupManifest, String> {
    let clean_name = backup_name.trim();
    if clean_name.is_empty()
        || clean_name.contains('/')
        || clean_name.contains('\\')
        || clean_name.contains("..")
    {
        return Err("Invalid backup name".to_string());
    }
    let dir = resolve_inside_dir(backups_dir, Path::new(clean_name))?;
    let manifest_path = dir.join("manifest.json");
    if !manifest_path.is_file() {
        return Err("Backup manifest.json is missing".to_string());
    }
    let raw = fs::read_to_string(&manifest_path)
        .map_err(|e| format!("Failed reading manifest.json: {e}"))?;
    let manifest: BackupManifest =
        serde_json::from_str(&raw).map_err(|e| format!("Corrupted manifest.json: {e}"))?;

    let db_file = dir.join(&manifest.db_file);
    if !db_file.is_file() {
        return Err("Backup SQLite file missing".to_string());
    }
    let actual_db_sha = sha256_file(&db_file)?;
    if actual_db_sha != manifest.db_sha256 {
        return Err("Backup SQLite checksum mismatch".to_string());
    }

    // Verify SQLite integrity_check
    let conn = Connection::open(&db_file).map_err(|e| format!("Cannot open backup DB: {e}"))?;
    let integrity: String = conn
        .query_row("PRAGMA integrity_check", [], |r| r.get(0))
        .map_err(|e| format!("SQLite integrity check failed: {e}"))?;
    if integrity != "ok" {
        return Err(format!("SQLite integrity check failed: {integrity}"));
    }

    for f in &manifest.files {
        let file_path = resolve_inside_dir(&dir, Path::new(&f.relative_path))?;
        if !file_path.is_file() {
            return Err(format!("Missing backed up file: {}", f.relative_path));
        }
        if sha256_file(&file_path)? != f.sha256 {
            return Err(format!("Checksum mismatch on {}", f.relative_path));
        }
    }

    Ok(manifest)
}

pub fn list_backups(backups_dir: &Path) -> Result<Vec<BackupSummary>, String> {
    if !backups_dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    for entry in fs::read_dir(backups_dir).map_err(|e| format!("Failed scanning backups: {e}"))? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if !name.starts_with("backup_") {
            continue;
        }
        if let Ok(manifest) = verify_backup_dir(backups_dir, &name) {
            items.push(BackupSummary {
                backup_name: manifest.backup_name,
                created_at: manifest.created_at,
                note_count: manifest.note_count,
                file_count: manifest.files.len(),
                verified: true,
            });
        } else {
            items.push(BackupSummary {
                backup_name: name,
                created_at: String::new(),
                note_count: 0,
                file_count: 0,
                verified: false,
            });
        }
    }
    items.sort_by(|a, b| b.backup_name.cmp(&a.backup_name));
    Ok(items)
}

pub fn restore_backup(
    db_path: &Path,
    vault_dir: &Path,
    backups_dir: &Path,
    backup_name: &str,
    confirm_restore: bool,
) -> Result<BackupManifest, String> {
    if !confirm_restore {
        return Err(
            "RESTORE_CONFIRMATION_REQUIRED: Confirm restore to replace current vault and database (a safety backup will be created first).".to_string(),
        );
    }

    let manifest = verify_backup_dir(backups_dir, backup_name)?;
    let backup_dir = resolve_inside_dir(backups_dir, Path::new(&manifest.backup_name))?;

    // Automatic pre-restore safety backup so current user data is never lost
    if db_path.exists() {
        let _ = create_backup(db_path, vault_dir, backups_dir);
    }

    // Restore SQLite DB cleanly via SQLite Backup API
    let src_db_path = backup_dir.join(&manifest.db_file);
    {
        let src_conn =
            Connection::open(&src_db_path).map_err(|e| format!("Failed opening backup DB: {e}"))?;
        let mut dst_conn =
            Connection::open(db_path).map_err(|e| format!("Failed opening target DB: {e}"))?;
        let backup = Backup::new(&src_conn, &mut dst_conn)
            .map_err(|e| format!("Failed starting restore: {e}"))?;
        backup
            .run_to_completion(16, Duration::from_millis(5), None)
            .map_err(|e| format!("SQLite restore failed: {e}"))?;
        drop(backup);
        migrations::run_migrations(&mut dst_conn)?;
    }

    // Restore vault files safely
    let backup_vault = backup_dir.join("vault");
    if backup_vault.is_dir() {
        fs::create_dir_all(vault_dir).map_err(|e| format!("Failed creating vault dir: {e}"))?;
        for entry in fs::read_dir(&backup_vault).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            let src_file = entry.path();
            if src_file.is_file() {
                let fname = entry.file_name();
                let dst_file = resolve_inside_dir(vault_dir, Path::new(&fname))?;
                fs::copy(&src_file, &dst_file)
                    .map_err(|e| format!("Failed restoring vault file: {e}"))?;
            }
        }
    }

    Ok(manifest)
}

fn extract_frontmatter_title_and_tags(content: &str) -> (Option<String>, Vec<String>) {
    let mut title = None;
    let mut tags = Vec::new();
    let trimmed = content.trim_start();
    if !trimmed.starts_with("---") {
        return (None, tags);
    }
    let rest = &trimmed[3..];
    let Some(end_idx) = rest.find("\n---") else {
        return (None, tags);
    };
    let header = &rest[..end_idx];
    for line in header.lines() {
        let l = line.trim();
        if let Some(val) = l.strip_prefix("title:") {
            let clean = val.trim().trim_matches('"').trim_matches('\'').trim();
            if !clean.is_empty() {
                title = Some(clean.to_string());
            }
        } else if let Some(val) = l.strip_prefix("tags:") {
            let cleaned = val.trim().trim_start_matches('[').trim_end_matches(']');
            for part in cleaned.split(',') {
                let t = part.trim().trim_matches('"').trim_matches('\'').trim();
                if !t.is_empty() {
                    tags.push(t.to_string());
                }
            }
        }
    }
    (title, tags)
}

fn ensure_folder_hierarchy(conn: &Connection, folder_path: &str) -> Result<Option<String>, String> {
    let mut parent_id: Option<String> = None;
    for raw_seg in folder_path.replace('\\', "/").split('/') {
        let seg = raw_seg.trim();
        if seg.is_empty() || seg == "." || seg == ".." {
            continue;
        }
        let existing = list_folders(conn)?
            .into_iter()
            .find(|f| f.parent_id == parent_id && f.name.eq_ignore_ascii_case(seg));
        parent_id = match existing {
            Some(f) => Some(f.id),
            None => Some(create_folder(conn, seg, parent_id.as_deref())?.id),
        };
    }
    Ok(parent_id)
}

pub fn import_markdown_files(
    conn: &Connection,
    vault_dir: &Path,
    files: Vec<ImportMarkdownInput>,
) -> ImportReport {
    let mut items = Vec::new();
    let mut imported_count = 0usize;
    let mut failed_count = 0usize;

    for input in files {
        let raw_name = input.filename.trim();
        let base_name = Path::new(raw_name)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();

        let lower = base_name.to_ascii_lowercase();
        if !(lower.ends_with(".md") || lower.ends_with(".markdown") || lower.ends_with(".txt")) {
            failed_count += 1;
            items.push(ImportItemStatus {
                source_filename: input.filename,
                success: false,
                saved_file_path: None,
                error: Some("Unsupported file type; only .md, .markdown, or .txt allowed".to_string()),
            });
            continue;
        }

        if input.content.len() > 2_000_000 {
            failed_count += 1;
            items.push(ImportItemStatus {
                source_filename: input.filename,
                success: false,
                saved_file_path: None,
                error: Some("File exceeds 2 MB import limit".to_string()),
            });
            continue;
        }

        let folder_id = match input.folder_path.as_deref() {
            Some(fp) if !fp.trim().is_empty() => match ensure_folder_hierarchy(conn, fp) {
                Ok(fid) => fid,
                Err(err) => {
                    failed_count += 1;
                    items.push(ImportItemStatus {
                        source_filename: input.filename,
                        success: false,
                        saved_file_path: None,
                        error: Some(err),
                    });
                    continue;
                }
            },
            _ => None,
        };

        let (fm_title, fm_tags) = extract_frontmatter_title_and_tags(&input.content);
        let stem = Path::new(&base_name)
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "Imported Note".to_string());
        let title = fm_title.unwrap_or(stem);

        // Pass target_filename = None so duplicate filenames automatically get a unique name
        // and never overwrite existing notes!
        match save_note_record(
            conn,
            vault_dir,
            None,
            &title,
            &input.content,
            folder_id.as_deref(),
            if fm_tags.is_empty() { None } else { Some(fm_tags) },
            None,
            false,
        ) {
            Ok(saved) => {
                imported_count += 1;
                items.push(ImportItemStatus {
                    source_filename: input.filename,
                    success: true,
                    saved_file_path: Some(saved.note.file_path),
                    error: None,
                });
            }
            Err(err) => {
                failed_count += 1;
                items.push(ImportItemStatus {
                    source_filename: input.filename,
                    success: false,
                    saved_file_path: None,
                    error: Some(err),
                });
            }
        }
    }

    ImportReport {
        imported_count,
        failed_count,
        items,
    }
}

pub fn export_notes(
    conn: &Connection,
    backups_dir: &Path,
    note_ids: Option<Vec<String>>,
) -> Result<ExportReport, String> {
    let ids: Vec<String> = match note_ids {
        Some(list) if !list.is_empty() => list,
        _ => {
            let mut stmt = conn
                .prepare("SELECT id FROM notes WHERE deleted_at IS NULL ORDER BY updated_at DESC")
                .map_err(|e| format!("Failed listing notes for export: {e}"))?;
            let rows: Vec<String> = stmt
                .query_map([], |r| r.get(0))
                .map_err(|e| format!("Export query error: {e}"))?
                .filter_map(Result::ok)
                .collect();
            rows
        }
    };

    let stamp = Utc::now().format("%Y%m%d_%H%M%S").to_string();
    let export_folder_name = format!("export_{stamp}");
    let exports_root = backups_dir.join("exports");
    let target_dir = resolve_inside_dir(&exports_root, Path::new(&export_folder_name))?;
    fs::create_dir_all(&target_dir).map_err(|e| format!("Failed creating export dir: {e}"))?;

    let mut used_names: HashMap<String, usize> = HashMap::new();
    let mut files = Vec::new();

    for id in ids {
        let note = get_note_by_id(conn, &id)?;
        let base_safe = validate_safe_relative_md(&note.file_path)
            .unwrap_or_else(|_| format!("{}.md", crate::notes_engine::sanitize_slug(&note.title)));
        let stem = base_safe.trim_end_matches(".md").to_string();
        let count = used_names.get(&stem).copied().unwrap_or(0);
        used_names.insert(stem.clone(), count + 1);
        let final_name = if count == 0 {
            format!("{stem}.md")
        } else {
            format!("{stem}-{}.md", count + 1)
        };

        let meta_comment = if note.tags.is_empty() || note.content.trim_start().starts_with("---") {
            note.content.clone()
        } else {
            format!(
                "---\ntitle: \"{}\"\ntags: [{}]\n---\n\n{}",
                note.title.replace('"', "\\\""),
                note.tags.join(", "),
                note.content
            )
        };

        let out_path: PathBuf = resolve_inside_dir(&target_dir, Path::new(&final_name))?;
        fs::write(&out_path, &meta_comment)
            .map_err(|e| format!("Failed writing exported file {final_name}: {e}"))?;

        files.push(ExportedNoteFile {
            filename: final_name,
            content: meta_comment,
        });
    }

    Ok(ExportReport {
        exported_count: files.len(),
        export_folder_name,
        files,
    })
}
