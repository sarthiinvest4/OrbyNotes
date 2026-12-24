use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::fs;
use std::path::{Component, Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NoteRecord {
    pub id: String,
    pub title: String,
    pub content: String,
    pub file_path: String,
    pub folder_id: Option<String>,
    pub is_favorite: bool,
    pub is_archived: bool,
    pub word_count: i64,
    pub tags: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
    pub deleted_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FolderRecord {
    pub id: String,
    pub name: String,
    pub parent_id: Option<String>,
    pub note_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TagRecord {
    pub id: String,
    pub name: String,
    pub note_count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SearchHit {
    pub note_id: String,
    pub title: String,
    pub file_path: String,
    pub folder_name: Option<String>,
    pub snippet: String,
    pub score: f64,
    pub matched_by: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LinkSummary {
    pub note_id: Option<String>,
    pub title: String,
    pub is_broken: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NoteSummaryItem {
    pub id: String,
    pub title: String,
    pub file_path: String,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct NoteRelationships {
    pub note_id: String,
    pub outgoing_links: Vec<LinkSummary>,
    pub incoming_backlinks: Vec<NoteSummaryItem>,
    pub backlink_count: usize,
    pub related_notes: Vec<NoteSummaryItem>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RecentSearchItem {
    pub id: String,
    pub query: String,
    pub searched_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SaveNoteResponse {
    pub note: NoteRecord,
    pub message: String,
    pub created: bool,
    pub unchanged: bool,
}

pub fn now_iso() -> String {
    Utc::now().to_rfc3339()
}

pub fn compute_word_count(content: &str) -> i64 {
    content.split_whitespace().count() as i64
}

pub fn sanitize_slug(title: &str) -> String {
    let mut slug = String::new();
    let mut prev_dash = false;
    for ch in title.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch.to_ascii_lowercase());
            prev_dash = false;
        } else if (ch == ' ' || ch == '-' || ch == '_') && !prev_dash && !slug.is_empty() {
            slug.push('-');
            prev_dash = true;
        }
    }
    let trimmed = slug.trim_matches('-').to_string();
    if trimmed.is_empty() {
        "untitled-note".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

pub fn validate_safe_relative_md(filename: &str) -> Result<String, String> {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return Err("Filename cannot be empty".to_string());
    }
    let path = Path::new(trimmed);
    let mut parts = path.components();
    match (parts.next(), parts.next()) {
        (Some(Component::Normal(name)), None) => {
            let s = name.to_string_lossy().to_string();
            if s.contains('/') || s.contains('\\') || s.contains("..") {
                return Err("Invalid path traversal characters in filename".to_string());
            }
            let with_ext = if s.to_ascii_lowercase().ends_with(".md") {
                s
            } else {
                format!("{s}.md")
            };
            Ok(with_ext)
        }
        _ => Err("Filename must be a single path segment without directories".to_string()),
    }
}

pub fn resolve_inside_dir(base_dir: &Path, candidate: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(base_dir).map_err(|_| "Approved directory is unavailable".to_string())?;
    let canon_base =
        fs::canonicalize(base_dir).map_err(|_| "Approved directory is unavailable".to_string())?;
    let joined = if candidate.is_absolute() {
        candidate.to_path_buf()
    } else {
        canon_base.join(candidate)
    };
    let canon_target = if joined.exists() {
        fs::canonicalize(&joined).map_err(|_| "Invalid target path".to_string())?
    } else {
        let parent = joined
            .parent()
            .ok_or_else(|| "Invalid parent directory".to_string())?;
        fs::create_dir_all(parent).map_err(|_| "Invalid parent directory".to_string())?;
        let canon_parent =
            fs::canonicalize(parent).map_err(|_| "Invalid parent directory".to_string())?;
        let file_name = joined
            .file_name()
            .ok_or_else(|| "Missing file name".to_string())?;
        canon_parent.join(file_name)
    };

    if !canon_target.starts_with(&canon_base) {
        return Err("Access denied: path outside approved directory".to_string());
    }
    Ok(canon_target)
}

pub fn generate_unique_filename(vault_dir: &Path, title: &str) -> Result<String, String> {
    let base_slug = sanitize_slug(title);
    for idx in 1..=9999 {
        let candidate = if idx == 1 {
            format!("{base_slug}.md")
        } else {
            format!("{base_slug}-{idx}.md")
        };
        let target = resolve_inside_dir(vault_dir, Path::new(&candidate))?;
        if !target.exists() {
            return Ok(candidate);
        }
    }
    Err("Unable to allocate unique filename in vault".to_string())
}

pub fn extract_wikilinks(content: &str) -> Vec<String> {
    let mut results = Vec::new();
    let mut seen = HashSet::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    while i + 1 < bytes.len() {
        if bytes[i] == b'[' && bytes[i + 1] == b'[' {
            if let Some(rel_end) = content[i + 2..].find("]]") {
                let inner = &content[i + 2..i + 2 + rel_end];
                if !inner.contains('\n') {
                    let target = inner
                        .split('|')
                        .next()
                        .unwrap_or("")
                        .split('#')
                        .next()
                        .unwrap_or("")
                        .trim();
                    if !target.is_empty() && seen.insert(target.to_lowercase()) {
                        results.push(target.to_string());
                    }
                }
                i = i + 2 + rel_end + 2;
                continue;
            }
        }
        i += 1;
    }
    results
}

pub fn extract_inline_tags(content: &str) -> Vec<String> {
    let mut tags = Vec::new();
    let mut seen = HashSet::new();
    let mut in_code_fence = false;

    for line in content.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_code_fence = !in_code_fence;
            continue;
        }
        if in_code_fence {
            continue;
        }
        // Skip markdown headings like "# Heading"
        let chars: Vec<char> = line.chars().collect();
        for (idx, &ch) in chars.iter().enumerate() {
            if ch == '#' {
                let prev_ok = idx == 0 || chars[idx - 1].is_whitespace();
                if !prev_ok {
                    continue;
                }
                let mut tag = String::new();
                for &c in &chars[idx + 1..] {
                    if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                        tag.push(c);
                    } else {
                        break;
                    }
                }
                if !tag.is_empty()
                    && tag.chars().next().is_some_and(|c| c.is_ascii_alphabetic())
                    && tag.len() <= 48
                    && seen.insert(tag.to_lowercase())
                {
                    tags.push(tag);
                }
            }
        }
    }
    tags
}

pub fn fetch_tags_for_note(conn: &Connection, note_id: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT t.name FROM tags t
             JOIN note_tags nt ON nt.tag_id = t.id
             WHERE nt.note_id = ?1
             ORDER BY t.name COLLATE NOCASE",
        )
        .map_err(|e| format!("Failed preparing tags query: {e}"))?;
    let rows = stmt
        .query_map(params![note_id], |r| r.get::<_, String>(0))
        .map_err(|e| format!("Failed fetching tags: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Tag row error: {e}"))?);
    }
    Ok(out)
}

pub fn sync_note_tags(conn: &Connection, note_id: &str, tags: &[String]) -> Result<(), String> {
    conn.execute("DELETE FROM note_tags WHERE note_id = ?1", params![note_id])
        .map_err(|e| format!("Failed clearing note_tags: {e}"))?;

    let mut normalized = BTreeSet::new();
    let mut canonical_names = Vec::new();
    for raw in tags {
        let clean = raw.trim().trim_start_matches('#').trim();
        if !clean.is_empty() && normalized.insert(clean.to_lowercase()) {
            canonical_names.push(clean.to_string());
        }
    }

    let now = now_iso();
    for name in canonical_names {
        let existing_id: Option<String> = conn
            .query_row(
                "SELECT id FROM tags WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Tag lookup failed: {e}"))?;

        let tag_id = match existing_id {
            Some(tid) => tid,
            None => {
                let tid = Uuid::new_v4().to_string();
                conn.execute(
                    "INSERT INTO tags (id, name, created_at) VALUES (?1, ?2, ?3)",
                    params![tid, name, now],
                )
                .map_err(|e| format!("Tag insert failed: {e}"))?;
                tid
            }
        };

        conn.execute(
            "INSERT OR IGNORE INTO note_tags (note_id, tag_id) VALUES (?1, ?2)",
            params![note_id, tag_id],
        )
        .map_err(|e| format!("note_tags insert failed: {e}"))?;
    }
    Ok(())
}

pub fn sync_note_links(
    conn: &Connection,
    source_note_id: &str,
    source_title: &str,
    content: &str,
) -> Result<(), String> {
    conn.execute(
        "DELETE FROM note_links WHERE source_note_id = ?1",
        params![source_note_id],
    )
    .map_err(|e| format!("Failed clearing note_links: {e}"))?;

    let now = now_iso();
    for target_title in extract_wikilinks(content) {
        let target_id: Option<String> = conn
            .query_row(
                "SELECT id FROM notes WHERE title = ?1 COLLATE NOCASE AND deleted_at IS NULL ORDER BY updated_at DESC LIMIT 1",
                params![target_title],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| format!("Wiki-link target lookup failed: {e}"))?;

        let is_broken = if target_id.is_some() { 0 } else { 1 };
        conn.execute(
            "INSERT OR IGNORE INTO note_links (id, source_note_id, target_note_id, target_title, is_broken, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                Uuid::new_v4().to_string(),
                source_note_id,
                target_id,
                target_title,
                is_broken,
                now
            ],
        )
        .map_err(|e| format!("Failed inserting note_link: {e}"))?;
    }

    // Resolve any previously broken incoming links matching this note's title
    conn.execute(
        "UPDATE note_links
         SET target_note_id = ?1, is_broken = 0
         WHERE target_title = ?2 COLLATE NOCASE",
        params![source_note_id, source_title],
    )
    .map_err(|e| format!("Failed resolving incoming links: {e}"))?;

    Ok(())
}

pub fn build_note_record(
    conn: &Connection,
    row: &rusqlite::Row<'_>,
) -> Result<NoteRecord, String> {
    let id: String = row.get(0).map_err(|e| e.to_string())?;
    let tags = fetch_tags_for_note(conn, &id)?;
    Ok(NoteRecord {
        id,
        title: row.get(1).map_err(|e| e.to_string())?,
        content: row.get(2).map_err(|e| e.to_string())?,
        file_path: row.get(3).map_err(|e| e.to_string())?,
        folder_id: row.get(4).map_err(|e| e.to_string())?,
        is_favorite: row.get::<_, i64>(5).unwrap_or(0) != 0,
        is_archived: row.get::<_, i64>(6).unwrap_or(0) != 0,
        word_count: row.get(7).unwrap_or(0),
        tags,
        created_at: row.get(8).map_err(|e| e.to_string())?,
        updated_at: row.get(9).map_err(|e| e.to_string())?,
        deleted_at: row.get(10).map_err(|e| e.to_string())?,
    })
}

pub fn get_note_by_id(conn: &Connection, id: &str) -> Result<NoteRecord, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, content, file_path, folder_id, is_favorite, is_archived, word_count, created_at, updated_at, deleted_at
             FROM notes
             WHERE id = ?1",
        )
        .map_err(|e| format!("Query prepare failed: {e}"))?;
    let mut rows = stmt
        .query(params![id.trim()])
        .map_err(|e| format!("Note query failed: {e}"))?;
    if let Some(row) = rows.next().map_err(|e| format!("Row error: {e}"))? {
        build_note_record(conn, row)
    } else {
        Err("Note not found".to_string())
    }
}

pub fn list_notes_filtered(
    conn: &Connection,
    filter: &str,
    folder_id: Option<&str>,
    tag_name: Option<&str>,
    sort_by: &str,
    sort_dir: &str,
    limit: i64,
    offset: i64,
) -> Result<Vec<NoteRecord>, String> {
    let order_col = match sort_by {
        "created_at" => "n.created_at",
        "title" => "n.title COLLATE NOCASE",
        _ => "n.updated_at",
    };
    let dir = if sort_dir.eq_ignore_ascii_case("asc") {
        "ASC"
    } else {
        "DESC"
    };

    let mut sql = String::from(
        "SELECT DISTINCT n.id, n.title, n.content, n.file_path, n.folder_id, n.is_favorite, n.is_archived, n.word_count, n.created_at, n.updated_at, n.deleted_at
         FROM notes n ",
    );
    let mut conditions = Vec::new();
    let mut bind_vals: Vec<rusqlite::types::Value> = Vec::new();

    if let Some(t) = tag_name.map(str::trim).filter(|s| !s.is_empty()) {
        sql.push_str(
            "JOIN note_tags nt ON nt.note_id = n.id JOIN tags t ON t.id = nt.tag_id ",
        );
        conditions.push("t.name = ? COLLATE NOCASE".to_string());
        bind_vals.push(rusqlite::types::Value::Text(t.trim_start_matches('#').to_string()));
    }

    match filter {
        "favorites" => {
            conditions.push("n.deleted_at IS NULL AND n.is_archived = 0 AND n.is_favorite = 1".to_string());
        }
        "archived" => {
            conditions.push("n.deleted_at IS NULL AND n.is_archived = 1".to_string());
        }
        "trash" => {
            conditions.push("n.deleted_at IS NOT NULL".to_string());
        }
        "folder" => {
            conditions.push("n.deleted_at IS NULL AND n.is_archived = 0".to_string());
            if let Some(fid) = folder_id.map(str::trim).filter(|s| !s.is_empty()) {
                conditions.push("n.folder_id = ?".to_string());
                bind_vals.push(rusqlite::types::Value::Text(fid.to_string()));
            } else {
                conditions.push("n.folder_id IS NULL".to_string());
            }
        }
        _ => {
            // "all" or "recent"
            conditions.push("n.deleted_at IS NULL AND n.is_archived = 0".to_string());
            if let Some(fid) = folder_id.map(str::trim).filter(|s| !s.is_empty()) {
                conditions.push("n.folder_id = ?".to_string());
                bind_vals.push(rusqlite::types::Value::Text(fid.to_string()));
            }
        }
    }

    if !conditions.is_empty() {
        sql.push_str("WHERE ");
        sql.push_str(&conditions.join(" AND "));
        sql.push(' ');
    }

    sql.push_str(&format!("ORDER BY {order_col} {dir} LIMIT ? OFFSET ?"));
    bind_vals.push(rusqlite::types::Value::Integer(limit.clamp(1, 500)));
    bind_vals.push(rusqlite::types::Value::Integer(offset.max(0)));

    let mut stmt = conn
        .prepare(&sql)
        .map_err(|e| format!("List notes prepare failed: {e}"))?;
    let mut rows = stmt
        .query(rusqlite::params_from_iter(bind_vals))
        .map_err(|e| format!("List notes query failed: {e}"))?;

    let mut out = Vec::new();
    while let Some(row) = rows.next().map_err(|e| format!("Row read error: {e}"))? {
        out.push(build_note_record(conn, row)?);
    }
    Ok(out)
}

pub fn save_note_record(
    conn: &Connection,
    vault_dir: &Path,
    id: Option<&str>,
    title: &str,
    content: &str,
    folder_id: Option<&str>,
    explicit_tags: Option<Vec<String>>,
    target_filename: Option<&str>,
    confirm_overwrite: bool,
) -> Result<SaveNoteResponse, String> {
    if content.len() > 2_000_000 {
        return Err("Note content exceeds 2 MB limit".to_string());
    }
    let safe_title = {
        let t = title.trim();
        if t.is_empty() {
            "Untitled Note".to_string()
        } else {
            t.chars().take(200).collect()
        }
    };
    let clean_folder_id = folder_id.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(ref fid) = clean_folder_id {
        let exists: i64 = conn
            .query_row("SELECT COUNT(*) FROM folders WHERE id = ?1", params![fid], |r| r.get(0))
            .unwrap_or(0);
        if exists == 0 {
            return Err("Selected folder does not exist".to_string());
        }
    }

    let now = now_iso();
    let words = compute_word_count(content);

    // Combine explicit tags + inline #tags
    let mut merged_tags = explicit_tags.unwrap_or_default();
    merged_tags.extend(extract_inline_tags(content));

    if let Some(existing_id) = id.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(prev) = get_note_by_id(conn, existing_id) {
            let mut normalized_new_tags: Vec<String> = merged_tags
                .iter()
                .map(|t| t.trim().trim_start_matches('#').to_lowercase())
                .filter(|t| !t.is_empty())
                .collect();
            normalized_new_tags.sort();
            normalized_new_tags.dedup();
            let mut normalized_prev_tags: Vec<String> =
                prev.tags.iter().map(|t| t.to_lowercase()).collect();
            normalized_prev_tags.sort();
            normalized_prev_tags.dedup();

            let desired_file = match target_filename.map(str::trim).filter(|s| !s.is_empty()) {
                Some(req) => validate_safe_relative_md(req)?,
                None => prev.file_path.clone(),
            };

            if prev.title == safe_title
                && prev.content == content
                && prev.folder_id == clean_folder_id
                && prev.file_path == desired_file
                && normalized_prev_tags == normalized_new_tags
                && prev.deleted_at.is_none()
            {
                return Ok(SaveNoteResponse {
                    note: prev,
                    message: "No changes to save.".to_string(),
                    created: false,
                    unchanged: true,
                });
            }

            if desired_file != prev.file_path {
                let new_abs = resolve_inside_dir(vault_dir, Path::new(&desired_file))?;
                if new_abs.exists() && !confirm_overwrite {
                    return Err(format!(
                        "OVERWRITE_CONFIRMATION_REQUIRED: '{desired_file}' already exists. Confirm overwrite to replace it."
                    ));
                }
                fs::write(&new_abs, content)
                    .map_err(|_| "Failed writing note file to local vault".to_string())?;
            } else {
                let abs_path = resolve_inside_dir(vault_dir, Path::new(&prev.file_path))?;
                fs::write(&abs_path, content)
                    .map_err(|_| "Failed writing note file to local vault".to_string())?;
            }

            conn.execute(
                "UPDATE notes
                 SET title = ?1, content = ?2, file_path = ?3, folder_id = ?4, word_count = ?5, updated_at = ?6
                 WHERE id = ?7",
                params![
                    safe_title,
                    content,
                    desired_file,
                    clean_folder_id,
                    words,
                    now,
                    prev.id
                ],
            )
            .map_err(|e| format!("Failed updating note record: {e}"))?;

            sync_note_tags(conn, &prev.id, &merged_tags)?;
            sync_note_links(conn, &prev.id, &safe_title, content)?;

            let updated = get_note_by_id(conn, &prev.id)?;
            return Ok(SaveNoteResponse {
                note: updated,
                message: "Saved locally".to_string(),
                created: false,
                unchanged: false,
            });
        }
    }

    // Creating a new note
    let rel_file = match target_filename.map(str::trim).filter(|s| !s.is_empty()) {
        Some(req_file) => {
            let valid = validate_safe_relative_md(req_file)?;
            let target = resolve_inside_dir(vault_dir, Path::new(&valid))?;
            if target.exists() && !confirm_overwrite {
                return Err(format!(
                    "OVERWRITE_CONFIRMATION_REQUIRED: '{valid}' already exists in vault. Confirm overwrite or leave filename blank to auto-generate a unique name."
                ));
            }
            valid
        }
        None => generate_unique_filename(vault_dir, &safe_title)?,
    };

    let abs_path = resolve_inside_dir(vault_dir, Path::new(&rel_file))?;
    fs::write(&abs_path, content)
        .map_err(|_| "Failed writing new note file to local vault".to_string())?;

    let new_id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO notes (id, title, content, file_path, folder_id, is_favorite, is_archived, word_count, created_at, updated_at, deleted_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 0, 0, ?6, ?7, ?7, NULL)
         ON CONFLICT(file_path) DO UPDATE SET
            title = excluded.title,
            content = excluded.content,
            folder_id = excluded.folder_id,
            word_count = excluded.word_count,
            updated_at = excluded.updated_at,
            deleted_at = NULL",
        params![new_id, safe_title, content, rel_file, clean_folder_id, words, now],
    )
    .map_err(|e| format!("Failed saving note to SQLite: {e}"))?;

    let stored_id: String = conn
        .query_row(
            "SELECT id FROM notes WHERE file_path = ?1",
            params![rel_file],
            |r| r.get(0),
        )
        .map_err(|e| format!("Failed locating saved note: {e}"))?;

    sync_note_tags(conn, &stored_id, &merged_tags)?;
    sync_note_links(conn, &stored_id, &safe_title, content)?;

    let stored = get_note_by_id(conn, &stored_id)?;
    Ok(SaveNoteResponse {
        note: stored,
        message: "New note created locally".to_string(),
        created: true,
        unchanged: false,
    })
}

fn replace_wikilink_title_in_markdown(content: &str, old_title: &str, new_title: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut rest = content;
    while let Some(start) = rest.find("[[") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        if let Some(end) = after.find("]]") {
            let inner = &after[..end];
            if !inner.contains('\n') {
                // Split into target + optional #heading or |alias suffix
                let mut suffix_idx = inner.len();
                if let Some(h) = inner.find('#') {
                    suffix_idx = suffix_idx.min(h);
                }
                if let Some(a) = inner.find('|') {
                    suffix_idx = suffix_idx.min(a);
                }
                let target = inner[..suffix_idx].trim();
                let suffix = &inner[suffix_idx..];
                if target.eq_ignore_ascii_case(old_title) {
                    out.push_str("[[");
                    out.push_str(new_title);
                    out.push_str(suffix);
                    out.push_str("]]");
                    rest = &after[end + 2..];
                    continue;
                }
            }
            out.push_str("[[");
            out.push_str(&after[..end + 2]);
            rest = &after[end + 2..];
        } else {
            out.push_str("[[");
            rest = after;
            break;
        }
    }
    out.push_str(rest);
    out
}

pub fn rename_note_and_propagate_links(
    conn: &Connection,
    vault_dir: &Path,
    note_id: &str,
    new_title: &str,
) -> Result<(NoteRecord, usize), String> {
    let clean_new = {
        let t = new_title.trim();
        if t.is_empty() {
            "Untitled Note".to_string()
        } else {
            t.chars().take(200).collect()
        }
    };
    let target = get_note_by_id(conn, note_id)?;
    let old_title = target.title.clone();
    if old_title == clean_new {
        return Ok((target, 0));
    }

    let now = now_iso();
    conn.execute(
        "UPDATE notes SET title = ?1, updated_at = ?2 WHERE id = ?3",
        params![clean_new, now, note_id],
    )
    .map_err(|e| format!("Failed renaming note: {e}"))?;

    // Find all notes referencing this note by ID or previous title
    let mut stmt = conn
        .prepare(
            "SELECT DISTINCT source_note_id
             FROM note_links
             WHERE target_note_id = ?1 OR target_title = ?2 COLLATE NOCASE",
        )
        .map_err(|e| format!("Failed querying linking notes: {e}"))?;
    let source_ids: Vec<String> = stmt
        .query_map(params![note_id, old_title], |r| r.get(0))
        .map_err(|e| format!("Failed reading linking notes: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut updated_sources = 0usize;
    for src_id in source_ids {
        if let Ok(src_note) = get_note_by_id(conn, &src_id) {
            let new_content =
                replace_wikilink_title_in_markdown(&src_note.content, &old_title, &clean_new);
            if new_content != src_note.content {
                let abs_path = resolve_inside_dir(vault_dir, Path::new(&src_note.file_path))?;
                fs::write(&abs_path, &new_content)
                    .map_err(|_| "Failed updating wiki-link in source vault file".to_string())?;
                conn.execute(
                    "UPDATE notes SET content = ?1, word_count = ?2, updated_at = ?3 WHERE id = ?4",
                    params![new_content, compute_word_count(&new_content), now, src_id],
                )
                .map_err(|e| format!("Failed updating source note content: {e}"))?;
                sync_note_links(conn, &src_id, &src_note.title, &new_content)?;
                updated_sources += 1;
            }
        }
    }

    conn.execute(
        "UPDATE note_links SET target_title = ?1, is_broken = 0 WHERE target_note_id = ?2",
        params![clean_new, note_id],
    )
    .map_err(|e| format!("Failed updating note_links target_title: {e}"))?;

    let refreshed = get_note_by_id(conn, note_id)?;
    Ok((refreshed, updated_sources))
}

pub fn list_folders(conn: &Connection) -> Result<Vec<FolderRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT f.id, f.name, f.parent_id,
                    (SELECT COUNT(*) FROM notes n WHERE n.folder_id = f.id AND n.deleted_at IS NULL AND n.is_archived = 0) AS note_count,
                    f.created_at, f.updated_at
             FROM folders f
             ORDER BY f.name COLLATE NOCASE",
        )
        .map_err(|e| format!("Failed preparing folders query: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(FolderRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                parent_id: r.get(2)?,
                note_count: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })
        .map_err(|e| format!("Failed reading folders: {e}"))?;
    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Folder row error: {e}"))?);
    }
    Ok(out)
}

pub fn create_folder(
    conn: &Connection,
    name: &str,
    parent_id: Option<&str>,
) -> Result<FolderRecord, String> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }
    let clean_parent = parent_id.map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(ref pid) = clean_parent {
        let exists: i64 = conn
            .query_row("SELECT COUNT(*) FROM folders WHERE id = ?1", params![pid], |r| r.get(0))
            .unwrap_or(0);
        if exists == 0 {
            return Err("Parent folder does not exist".to_string());
        }
    }

    let duplicate: i64 = match &clean_parent {
        Some(pid) => conn
            .query_row(
                "SELECT COUNT(*) FROM folders WHERE parent_id = ?1 AND name = ?2 COLLATE NOCASE",
                params![pid, clean_name],
                |r| r.get(0),
            )
            .unwrap_or(0),
        None => conn
            .query_row(
                "SELECT COUNT(*) FROM folders WHERE parent_id IS NULL AND name = ?1 COLLATE NOCASE",
                params![clean_name],
                |r| r.get(0),
            )
            .unwrap_or(0),
    };
    if duplicate > 0 {
        return Err(format!("Folder '{clean_name}' already exists at this level"));
    }

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO folders (id, name, parent_id, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?4)",
        params![id, clean_name, clean_parent, now],
    )
    .map_err(|e| format!("Failed creating folder: {e}"))?;

    Ok(FolderRecord {
        id,
        name: clean_name.to_string(),
        parent_id: clean_parent,
        note_count: 0,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn rename_folder(conn: &Connection, folder_id: &str, new_name: &str) -> Result<FolderRecord, String> {
    let clean = new_name.trim();
    if clean.is_empty() {
        return Err("Folder name cannot be empty".to_string());
    }
    let now = now_iso();
    let changed = conn
        .execute(
            "UPDATE folders SET name = ?1, updated_at = ?2 WHERE id = ?3",
            params![clean, now, folder_id.trim()],
        )
        .map_err(|e| format!("Failed renaming folder: {e}"))?;
    if changed == 0 {
        return Err("Folder not found".to_string());
    }
    list_folders(conn)?
        .into_iter()
        .find(|f| f.id == folder_id.trim())
        .ok_or_else(|| "Folder not found".to_string())
}

pub fn delete_folder_safely(
    conn: &Connection,
    folder_id: &str,
    move_notes_to_folder_id: Option<&str>,
    confirm: bool,
) -> Result<(), String> {
    if !confirm {
        return Err("Folder deletion requires explicit confirmation".to_string());
    }
    let target_id = folder_id.trim();
    let parent_id: Option<String> = conn
        .query_row(
            "SELECT parent_id FROM folders WHERE id = ?1",
            params![target_id],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Folder lookup failed: {e}"))?
        .ok_or_else(|| "Folder not found".to_string())?;

    let destination: Option<String> = match move_notes_to_folder_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(dest) if dest == target_id => return Err("Cannot move notes into the folder being deleted".to_string()),
        Some(dest) => Some(dest.to_string()),
        None => parent_id.clone(),
    };

    // Never delete notes: safely re-assign notes and child folders before deleting folder
    conn.execute(
        "UPDATE notes SET folder_id = ?1, updated_at = ?2 WHERE folder_id = ?3",
        params![destination, now_iso(), target_id],
    )
    .map_err(|e| format!("Failed moving folder notes: {e}"))?;

    conn.execute(
        "UPDATE folders SET parent_id = ?1, updated_at = ?2 WHERE parent_id = ?3",
        params![parent_id, now_iso(), target_id],
    )
    .map_err(|e| format!("Failed reparenting subfolders: {e}"))?;

    conn.execute("DELETE FROM folders WHERE id = ?1", params![target_id])
        .map_err(|e| format!("Failed deleting folder: {e}"))?;
    Ok(())
}

pub fn list_tags(conn: &Connection, search: Option<&str>) -> Result<Vec<TagRecord>, String> {
    let q = search.unwrap_or("").trim();
    let sql = if q.is_empty() {
        "SELECT t.id, t.name, COUNT(n.id) AS cnt
         FROM tags t
         LEFT JOIN note_tags nt ON nt.tag_id = t.id
         LEFT JOIN notes n ON n.id = nt.note_id AND n.deleted_at IS NULL
         GROUP BY t.id, t.name
         ORDER BY cnt DESC, t.name COLLATE NOCASE"
    } else {
        "SELECT t.id, t.name, COUNT(n.id) AS cnt
         FROM tags t
         LEFT JOIN note_tags nt ON nt.tag_id = t.id
         LEFT JOIN notes n ON n.id = nt.note_id AND n.deleted_at IS NULL
         WHERE t.name LIKE ?1
         GROUP BY t.id, t.name
         ORDER BY cnt DESC, t.name COLLATE NOCASE"
    };

    let mut stmt = conn.prepare(sql).map_err(|e| format!("Tags query failed: {e}"))?;
    let rows = if q.is_empty() {
        stmt.query_map([], |r| {
            Ok(TagRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                note_count: r.get(2)?,
            })
        })
    } else {
        stmt.query_map(params![format!("%{q}%")], |r| {
            Ok(TagRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                note_count: r.get(2)?,
            })
        })
    }
    .map_err(|e| format!("Failed reading tags: {e}"))?;

    let mut out = Vec::new();
    for r in rows {
        out.push(r.map_err(|e| format!("Tag row error: {e}"))?);
    }
    Ok(out)
}

fn build_fts_match_expression(raw: &str, title_only: bool, exact_phrase: bool) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return String::new();
    }
    if exact_phrase {
        let safe_phrase = trimmed.replace('"', " ");
        let clean = safe_phrase.trim();
        if clean.is_empty() {
            return String::new();
        }
        return if title_only {
            format!("title : \"{clean}\"")
        } else {
            format!("\"{clean}\"")
        };
    }

    let mut tokens = Vec::new();
    let mut current = String::new();
    for ch in trimmed.chars() {
        if ch.is_alphanumeric() || ch == '_' {
            current.push(ch);
        } else if !current.is_empty() {
            tokens.push(current.clone());
            current.clear();
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    if tokens.is_empty() {
        return String::new();
    }

    tokens
        .into_iter()
        .map(|tok| {
            if title_only {
                format!("title : \"{tok}\"*")
            } else {
                format!("\"{tok}\"*")
            }
        })
        .collect::<Vec<_>>()
        .join(" AND ")
}

pub fn search_notes_fts(
    conn: &Connection,
    raw_query: &str,
    title_only: bool,
    exact_phrase: bool,
    tag_filter: Option<&str>,
    folder_filter: Option<&str>,
    limit: i64,
    record_history: bool,
) -> Result<Vec<SearchHit>, String> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }

    if record_history {
        let _ = conn.execute(
            "INSERT INTO recent_searches (id, query, searched_at) VALUES (?1, ?2, ?3)
             ON CONFLICT(query) DO UPDATE SET searched_at = excluded.searched_at",
            params![Uuid::new_v4().to_string(), trimmed, now_iso()],
        );
    }

    let fts_expr = build_fts_match_expression(trimmed, title_only, exact_phrase);
    let mut hits_map: HashMap<String, SearchHit> = HashMap::new();

    if !fts_expr.is_empty() {
        let mut sql = String::from(
            "SELECT DISTINCT n.id, n.title, n.file_path, f.name,
                    snippet(notes_fts, 1, '<mark>', '</mark>', '...', 24) AS snip,
                    bm25(notes_fts, 3.0, 1.0) AS rank_score,
                    n.updated_at
             FROM notes_fts
             JOIN notes n ON n.rowid = notes_fts.rowid
             LEFT JOIN folders f ON f.id = n.folder_id ",
        );
        let mut conds = vec![
            "notes_fts MATCH ?".to_string(),
            "n.deleted_at IS NULL".to_string(),
        ];
        let mut binds = vec![rusqlite::types::Value::Text(fts_expr)];

        if let Some(tf) = tag_filter.map(str::trim).filter(|s| !s.is_empty()) {
            sql.push_str("JOIN note_tags nt ON nt.note_id = n.id JOIN tags t ON t.id = nt.tag_id ");
            conds.push("t.name = ? COLLATE NOCASE".to_string());
            binds.push(rusqlite::types::Value::Text(tf.trim_start_matches('#').to_string()));
        }
        if let Some(ff) = folder_filter.map(str::trim).filter(|s| !s.is_empty()) {
            conds.push("n.folder_id = ?".to_string());
            binds.push(rusqlite::types::Value::Text(ff.to_string()));
        }

        sql.push_str("WHERE ");
        sql.push_str(&conds.join(" AND "));
        sql.push_str(" ORDER BY rank_score LIMIT ?");
        binds.push(rusqlite::types::Value::Integer(limit.clamp(1, 200)));

        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("FTS5 search prepare failed: {e}"))?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(binds))
            .map_err(|e| format!("FTS5 search failed: {e}"))?;

        while let Some(r) = rows.next().map_err(|e| e.to_string())? {
            let nid: String = r.get(0).map_err(|e| e.to_string())?;
            let rank: f64 = r.get(5).unwrap_or(0.0);
            let score = 1.0 / (1.0 + rank.abs());
            hits_map.insert(
                nid.clone(),
                SearchHit {
                    note_id: nid,
                    title: r.get(1).map_err(|e| e.to_string())?,
                    file_path: r.get(2).map_err(|e| e.to_string())?,
                    folder_name: r.get(3).ok(),
                    snippet: r.get::<_, String>(4).unwrap_or_default(),
                    score,
                    matched_by: if title_only {
                        "title".to_string()
                    } else {
                        "fts5".to_string()
                    },
                    updated_at: r.get(6).map_err(|e| e.to_string())?,
                },
            );
        }
    }

    // Also match across tag names and folder names when not restricted to title_only
    if !title_only {
        let like_pat = format!("%{trimmed}%");
        let mut extra_sql = String::from(
            "SELECT DISTINCT n.id, n.title, n.file_path, f.name, substr(n.content, 1, 160), n.updated_at
             FROM notes n
             LEFT JOIN folders f ON f.id = n.folder_id
             LEFT JOIN note_tags nt ON nt.note_id = n.id
             LEFT JOIN tags t ON t.id = nt.tag_id
             WHERE n.deleted_at IS NULL
               AND (t.name LIKE ?1 OR f.name LIKE ?1)",
        );
        let mut binds = vec![rusqlite::types::Value::Text(like_pat)];
        if let Some(tf) = tag_filter.map(str::trim).filter(|s| !s.is_empty()) {
            extra_sql.push_str(" AND EXISTS (SELECT 1 FROM note_tags nt2 JOIN tags t2 ON t2.id = nt2.tag_id WHERE nt2.note_id = n.id AND t2.name = ? COLLATE NOCASE)");
            binds.push(rusqlite::types::Value::Text(tf.trim_start_matches('#').to_string()));
        }
        if let Some(ff) = folder_filter.map(str::trim).filter(|s| !s.is_empty()) {
            extra_sql.push_str(" AND n.folder_id = ?");
            binds.push(rusqlite::types::Value::Text(ff.to_string()));
        }
        extra_sql.push_str(" LIMIT ?");
        binds.push(rusqlite::types::Value::Integer(limit.clamp(1, 200)));

        let mut stmt = conn
            .prepare(&extra_sql)
            .map_err(|e| format!("Tag/folder search prepare failed: {e}"))?;
        let mut rows = stmt
            .query(rusqlite::params_from_iter(binds))
            .map_err(|e| format!("Tag/folder search failed: {e}"))?;
        while let Some(r) = rows.next().map_err(|e| e.to_string())? {
            let nid: String = r.get(0).map_err(|e| e.to_string())?;
            hits_map.entry(nid.clone()).or_insert_with(|| SearchHit {
                note_id: nid,
                title: r.get(1).unwrap_or_default(),
                file_path: r.get(2).unwrap_or_default(),
                folder_name: r.get(3).ok(),
                snippet: r.get::<_, String>(4).unwrap_or_default(),
                score: 0.45,
                matched_by: "tag/folder".to_string(),
                updated_at: r.get(5).unwrap_or_default(),
            });
        }
    }

    let mut out: Vec<SearchHit> = hits_map.into_values().collect();
    out.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    out.truncate(limit.clamp(1, 200) as usize);
    Ok(out)
}

pub fn get_note_relationships(conn: &Connection, note_id: &str) -> Result<NoteRelationships, String> {
    let target = get_note_by_id(conn, note_id)?;

    let mut out_stmt = conn
        .prepare(
            "SELECT target_note_id, target_title, is_broken
             FROM note_links
             WHERE source_note_id = ?1
             ORDER BY target_title COLLATE NOCASE",
        )
        .map_err(|e| format!("Outgoing links query failed: {e}"))?;
    let outgoing_links: Vec<LinkSummary> = out_stmt
        .query_map(params![note_id], |r| {
            Ok(LinkSummary {
                note_id: r.get(0)?,
                title: r.get(1)?,
                is_broken: r.get::<_, i64>(2).unwrap_or(0) != 0,
            })
        })
        .map_err(|e| format!("Outgoing links map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut in_stmt = conn
        .prepare(
            "SELECT DISTINCT n.id, n.title, n.file_path
             FROM note_links nl
             JOIN notes n ON n.id = nl.source_note_id
             WHERE (nl.target_note_id = ?1 OR nl.target_title = ?2 COLLATE NOCASE)
               AND n.id != ?1
               AND n.deleted_at IS NULL
             ORDER BY n.updated_at DESC",
        )
        .map_err(|e| format!("Backlinks query failed: {e}"))?;
    let incoming_backlinks: Vec<NoteSummaryItem> = in_stmt
        .query_map(params![note_id, target.title], |r| {
            Ok(NoteSummaryItem {
                id: r.get(0)?,
                title: r.get(1)?,
                file_path: r.get(2)?,
                reason: "Backlink".to_string(),
            })
        })
        .map_err(|e| format!("Backlinks map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    // Related notes: shared tags + same folder (excluding self and already linked)
    let mut seen_related: HashSet<String> = HashSet::new();
    seen_related.insert(note_id.to_string());
    for b in &incoming_backlinks {
        seen_related.insert(b.id.clone());
    }
    for o in &outgoing_links {
        if let Some(ref oid) = o.note_id {
            seen_related.insert(oid.clone());
        }
    }

    let mut rel_stmt = conn
        .prepare(
            "SELECT n.id, n.title, n.file_path, COUNT(nt2.tag_id) AS shared_tags
             FROM note_tags nt1
             JOIN note_tags nt2 ON nt1.tag_id = nt2.tag_id AND nt1.note_id != nt2.note_id
             JOIN notes n ON n.id = nt2.note_id
             WHERE nt1.note_id = ?1 AND n.deleted_at IS NULL AND n.is_archived = 0
             GROUP BY n.id, n.title, n.file_path
             ORDER BY shared_tags DESC, n.updated_at DESC
             LIMIT 10",
        )
        .map_err(|e| format!("Related notes query failed: {e}"))?;
    let mut related_notes = Vec::new();
    let rel_rows = rel_stmt
        .query_map(params![note_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, i64>(3)?,
            ))
        })
        .map_err(|e| format!("Related notes map failed: {e}"))?;
    for rr in rel_rows.filter_map(Result::ok) {
        if seen_related.insert(rr.0.clone()) {
            related_notes.push(NoteSummaryItem {
                id: rr.0,
                title: rr.1,
                file_path: rr.2,
                reason: format!("{} shared tag(s)", rr.3),
            });
        }
        if related_notes.len() >= 6 {
            break;
        }
    }

    let backlink_count = incoming_backlinks.len();
    Ok(NoteRelationships {
        note_id: note_id.to_string(),
        outgoing_links,
        incoming_backlinks,
        backlink_count,
        related_notes,
    })
}

pub fn list_orphan_notes(conn: &Connection) -> Result<Vec<NoteSummaryItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT n.id, n.title, n.file_path
             FROM notes n
             WHERE n.deleted_at IS NULL
               AND n.is_archived = 0
               AND NOT EXISTS (SELECT 1 FROM note_links nl WHERE nl.source_note_id = n.id)
               AND NOT EXISTS (SELECT 1 FROM note_links nl WHERE nl.target_note_id = n.id OR nl.target_title = n.title COLLATE NOCASE)
             ORDER BY n.updated_at DESC
             LIMIT 100",
        )
        .map_err(|e| format!("Orphan notes query failed: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(NoteSummaryItem {
                id: r.get(0)?,
                title: r.get(1)?,
                file_path: r.get(2)?,
                reason: "No incoming or outgoing links".to_string(),
            })
        })
        .map_err(|e| format!("Orphan notes map failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}
