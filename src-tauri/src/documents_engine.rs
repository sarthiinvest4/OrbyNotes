use crate::image_cv::{self, PageProcessOptions};
use crate::notes_engine::{
    now_iso, resolve_inside_dir, save_note_record, NoteRecord,
};
use crate::ocr_engine::{self, OcrExtractionResult};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const MAX_IMAGE_BYTES: u64 = 30 * 1024 * 1024;
const MAX_PDF_BYTES: u64 = 150 * 1024 * 1024;

#[derive(Debug, Clone)]
pub struct DocumentDirs {
    pub root: PathBuf,
    pub originals: PathBuf,
    pub processed: PathBuf,
    pub thumbnails: PathBuf,
    pub pdf: PathBuf,
    pub temp: PathBuf,
}

impl DocumentDirs {
    pub fn from_base(base_dir: &Path) -> Result<Self, String> {
        let root = base_dir.join("documents");
        let dirs = Self {
            originals: root.join("originals"),
            processed: root.join("processed"),
            thumbnails: root.join("thumbnails"),
            pdf: root.join("pdf"),
            temp: base_dir.join("temp"),
            root,
        };
        for d in [&dirs.originals, &dirs.processed, &dirs.thumbnails, &dirs.pdf, &dirs.temp] {
            fs::create_dir_all(d).map_err(|e| format!("Failed creating storage dir: {e}"))?;
        }
        Ok(dirs)
    }

    pub fn cleanup_temp(&self) {
        if let Ok(entries) = fs::read_dir(&self.temp) {
            for e in entries.flatten() {
                let p = e.path();
                if p.is_file() {
                    let _ = fs::remove_file(p);
                } else if p.is_dir() {
                    let _ = fs::remove_dir_all(p);
                }
            }
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocumentRecord {
    pub id: String,
    pub title: String,
    pub original_file_path: String,
    pub document_type: String,
    pub page_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocumentPageView {
    pub id: String,
    pub document_id: String,
    pub page_number: i64,
    pub original_image_path: String,
    pub processed_image_path: Option<String>,
    pub thumbnail_path: Option<String>,
    pub rotation: i32,
    pub enhancement_mode: String,
    pub crop_json: Option<String>,
    pub width: i64,
    pub height: i64,
    pub extracted_text: String,
    pub corrected_text: String,
    pub language: String,
    pub confidence: Option<f64>,
    pub processing_status: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DocumentDetail {
    pub document: DocumentRecord,
    pub pages: Vec<DocumentPageView>,
    pub linked_note_ids: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct OcrSearchHit {
    pub document_id: String,
    pub page_id: String,
    pub document_title: String,
    pub document_type: String,
    pub snippet: String,
    pub score: f64,
    pub updated_at: String,
}

fn sanitize_title(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        fallback.to_string()
    } else {
        trimmed.chars().take(180).collect()
    }
}

pub fn list_documents(conn: &Connection) -> Result<Vec<DocumentRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, title, original_file_path, document_type, page_count, created_at, updated_at
             FROM documents
             ORDER BY updated_at DESC
             LIMIT 100",
        )
        .map_err(|e| format!("Failed listing documents: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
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
        .map_err(|e| format!("Document query failed: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn get_document_detail(conn: &Connection, document_id: &str) -> Result<DocumentDetail, String> {
    let doc = conn
        .query_row(
            "SELECT id, title, original_file_path, document_type, page_count, created_at, updated_at
             FROM documents WHERE id = ?1",
            params![document_id.trim()],
            |r| {
                Ok(DocumentRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    original_file_path: r.get(2)?,
                    document_type: r.get(3)?,
                    page_count: r.get(4)?,
                    created_at: r.get(5)?,
                    updated_at: r.get(6)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Document lookup failed: {e}"))?
        .ok_or_else(|| "Document not found".to_string())?;

    let mut page_stmt = conn
        .prepare(
            "SELECT p.id, p.document_id, p.page_number, p.original_image_path, p.processed_image_path,
                    p.thumbnail_path, p.rotation, p.enhancement_mode, p.crop_json, p.width, p.height,
                    COALESCE(o.extracted_text, ''), COALESCE(o.corrected_text, ''),
                    COALESCE(o.language, 'eng+hin'), o.confidence, COALESCE(o.processing_status, 'pending')
             FROM document_pages p
             LEFT JOIN ocr_results o ON o.page_id = p.id
             WHERE p.document_id = ?1
             ORDER BY p.page_number ASC",
        )
        .map_err(|e| format!("Pages query failed: {e}"))?;

    let pages: Vec<DocumentPageView> = page_stmt
        .query_map(params![doc.id], |r| {
            Ok(DocumentPageView {
                id: r.get(0)?,
                document_id: r.get(1)?,
                page_number: r.get(2)?,
                original_image_path: r.get(3)?,
                processed_image_path: r.get(4)?,
                thumbnail_path: r.get(5)?,
                rotation: r.get(6)?,
                enhancement_mode: r.get(7)?,
                crop_json: r.get(8)?,
                width: r.get(9)?,
                height: r.get(10)?,
                extracted_text: r.get(11)?,
                corrected_text: r.get(12)?,
                language: r.get(13)?,
                confidence: r.get(14)?,
                processing_status: r.get(15)?,
            })
        })
        .map_err(|e| format!("Pages map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut link_stmt = conn
        .prepare("SELECT note_id FROM note_documents WHERE document_id = ?1")
        .map_err(|e| format!("Note links query failed: {e}"))?;
    let linked_note_ids: Vec<String> = link_stmt
        .query_map(params![doc.id], |r| r.get(0))
        .map_err(|e| format!("Note links map failed: {e}"))?
        .filter_map(Result::ok)
        .collect();

    Ok(DocumentDetail {
        document: doc,
        pages,
        linked_note_ids,
    })
}

fn ensure_ocr_placeholder(conn: &Connection, doc_id: &str, page_id: &str) -> Result<(), String> {
    let now = now_iso();
    conn.execute(
        "INSERT OR IGNORE INTO ocr_results
         (id, document_id, page_id, extracted_text, corrected_text, language, confidence, processing_status, created_at, updated_at)
         VALUES (?1, ?2, ?3, '', '', 'eng+hin', NULL, 'pending', ?4, ?4)",
        params![Uuid::new_v4().to_string(), doc_id, page_id, now],
    )
    .map_err(|e| format!("Failed creating ocr_results row: {e}"))?;
    Ok(())
}

pub fn import_image_paths(
    conn: &Connection,
    dirs: &DocumentDirs,
    source_paths: Vec<String>,
    title: Option<&str>,
) -> Result<DocumentDetail, String> {
    if source_paths.is_empty() {
        return Err("No image files selected".to_string());
    }

    let first_path = Path::new(&source_paths[0]);
    let default_title = first_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Scanned Document");
    let doc_title = sanitize_title(title.unwrap_or(default_title), "Scanned Document");
    let doc_id = Uuid::new_v4().to_string();
    let now = now_iso();

    let mut page_entries = Vec::new();
    for (idx, raw_p) in source_paths.iter().enumerate() {
        let src = Path::new(raw_p.trim());
        if !src.is_file() {
            return Err(format!("Source image not found: {}", src.display()));
        }
        image_cv::validate_image_extension(src)?;
        let meta = fs::metadata(src).map_err(|e| format!("Cannot read image metadata: {e}"))?;
        if meta.len() == 0 || meta.len() > MAX_IMAGE_BYTES {
            return Err("Image file is empty or exceeds 30 MB limit".to_string());
        }
        let _ = image_cv::decode_image_and_dims(src)?;

        let ext = src
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("png")
            .to_ascii_lowercase();
        let page_id = Uuid::new_v4().to_string();
        let orig_rel = format!("originals/{doc_id}_{page_id}.{ext}");
        let thumb_rel = format!("thumbnails/{doc_id}_{page_id}.png");
        let orig_abs = resolve_inside_dir(&dirs.root, Path::new(&orig_rel))?;
        let thumb_abs = resolve_inside_dir(&dirs.root, Path::new(&thumb_rel))?;

        fs::copy(src, &orig_abs).map_err(|e| format!("Failed preserving original image: {e}"))?;
        let (w, h) = image_cv::save_thumbnail(&orig_abs, &thumb_abs)?;
        page_entries.push((page_id, (idx + 1) as i64, orig_rel, thumb_rel, w as i64, h as i64));
    }

    let first_orig = page_entries[0].2.clone();
    conn.execute(
        "INSERT INTO documents (id, title, original_file_path, document_type, page_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'image', ?4, ?5, ?5)",
        params![doc_id, doc_title, first_orig, page_entries.len() as i64, now],
    )
    .map_err(|e| format!("Failed saving document record: {e}"))?;

    for (page_id, page_num, orig_rel, thumb_rel, w, h) in page_entries {
        conn.execute(
            "INSERT INTO document_pages
             (id, document_id, page_number, original_image_path, processed_image_path, thumbnail_path, rotation, enhancement_mode, crop_json, width, height, created_at)
             VALUES (?1, ?2, ?3, ?4, NULL, ?5, 0, 'original', NULL, ?6, ?7, ?8)",
            params![page_id, doc_id, page_num, orig_rel, thumb_rel, w, h, now],
        )
        .map_err(|e| format!("Failed saving document page: {e}"))?;
        ensure_ocr_placeholder(conn, &doc_id, &page_id)?;
    }

    get_document_detail(conn, &doc_id)
}

pub fn import_image_bytes(
    conn: &Connection,
    dirs: &DocumentDirs,
    document_id: Option<&str>,
    title: Option<&str>,
    filename: &str,
    base64_data: &str,
    doc_type: &str,
) -> Result<DocumentDetail, String> {
    let raw_b64 = base64_data.split(',').next_back().unwrap_or(base64_data);
    let bytes = B64
        .decode(raw_b64.trim())
        .map_err(|e| format!("Invalid base64 image payload: {e}"))?;
    if bytes.is_empty() || bytes.len() as u64 > MAX_IMAGE_BYTES {
        return Err("Image payload is empty or exceeds 30 MB limit".to_string());
    }

    let tmp_ext = Path::new(filename)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("png")
        .to_ascii_lowercase();
    let safe_ext = match tmp_ext.as_str() {
        "jpg" | "jpeg" | "png" | "webp" | "tif" | "tiff" => tmp_ext,
        _ => "png".to_string(),
    };

    let page_id = Uuid::new_v4().to_string();
    let tmp_path = dirs.temp.join(format!("upload_{page_id}.{safe_ext}"));
    fs::write(&tmp_path, &bytes).map_err(|e| format!("Temp write failed: {e}"))?;
    let dims_res = image_cv::decode_image_and_dims(&tmp_path);
    if let Err(err) = dims_res {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    let (w, h) = dims_res.unwrap();

    let now = now_iso();
    let doc_id = match document_id.map(str::trim).filter(|s| !s.is_empty()) {
        Some(existing) => existing.to_string(),
        None => Uuid::new_v4().to_string(),
    };

    let orig_rel = format!("originals/{doc_id}_{page_id}.{safe_ext}");
    let thumb_rel = format!("thumbnails/{doc_id}_{page_id}.png");
    let orig_abs = resolve_inside_dir(&dirs.root, Path::new(&orig_rel))?;
    let thumb_abs = resolve_inside_dir(&dirs.root, Path::new(&thumb_rel))?;
    fs::rename(&tmp_path, &orig_abs)
        .or_else(|_| fs::copy(&tmp_path, &orig_abs).map(|_| ()))
        .map_err(|e| format!("Failed saving original page: {e}"))?;
    let _ = fs::remove_file(&tmp_path);
    image_cv::save_thumbnail(&orig_abs, &thumb_abs)?;

    let exists: i64 = conn
        .query_row("SELECT COUNT(*) FROM documents WHERE id = ?1", params![doc_id], |r| r.get(0))
        .unwrap_or(0);

    if exists == 0 {
        let fallback_title = Path::new(filename)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Camera Scan");
        let clean_title = sanitize_title(title.unwrap_or(fallback_title), "Camera Scan");
        let clean_type = if doc_type == "camera" { "camera" } else { "image" };
        conn.execute(
            "INSERT INTO documents (id, title, original_file_path, document_type, page_count, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, 1, ?5, ?5)",
            params![doc_id, clean_title, orig_rel, clean_type, now],
        )
        .map_err(|e| format!("Failed creating document: {e}"))?;
    }

    let next_page_num: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(page_number), 0) + 1 FROM document_pages WHERE document_id = ?1",
            params![doc_id],
            |r| r.get(0),
        )
        .unwrap_or(1);

    conn.execute(
        "INSERT INTO document_pages
         (id, document_id, page_number, original_image_path, processed_image_path, thumbnail_path, rotation, enhancement_mode, crop_json, width, height, created_at)
         VALUES (?1, ?2, ?3, ?4, NULL, ?5, 0, 'original', NULL, ?6, ?7, ?8)",
        params![page_id, doc_id, next_page_num, orig_rel, thumb_rel, w as i64, h as i64, now],
    )
    .map_err(|e| format!("Failed inserting document page: {e}"))?;
    ensure_ocr_placeholder(conn, &doc_id, &page_id)?;

    conn.execute(
        "UPDATE documents SET page_count = (SELECT COUNT(*) FROM document_pages WHERE document_id = ?1), updated_at = ?2 WHERE id = ?1",
        params![doc_id, now],
    )
    .map_err(|e| format!("Failed updating page_count: {e}"))?;

    get_document_detail(conn, &doc_id)
}

pub fn import_pdf_path(
    conn: &Connection,
    dirs: &DocumentDirs,
    source_path: &str,
    page_count: i64,
) -> Result<DocumentDetail, String> {
    let src = Path::new(source_path.trim());
    if !src.is_file() {
        return Err("PDF file not found".to_string());
    }
    let ext = src
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();
    if ext != "pdf" {
        return Err("Unsupported file type; expected .pdf".to_string());
    }
    let meta = fs::metadata(src).map_err(|e| format!("Failed reading PDF metadata: {e}"))?;
    if meta.len() < 5 || meta.len() > MAX_PDF_BYTES {
        return Err("PDF file is empty or exceeds 150 MB limit".to_string());
    }
    let header = fs::read(src)
        .map_err(|e| format!("Failed reading PDF file: {e}"))?;
    if !header.starts_with(b"%PDF-") {
        return Err("Corrupted or invalid PDF file (missing %PDF- header)".to_string());
    }

    let doc_id = Uuid::new_v4().to_string();
    let pdf_rel = format!("pdf/{doc_id}.pdf");
    let pdf_abs = resolve_inside_dir(&dirs.root, Path::new(&pdf_rel))?;
    fs::copy(src, &pdf_abs).map_err(|e| format!("Failed storing PDF locally: {e}"))?;

    let title = sanitize_title(
        src.file_stem().and_then(|s| s.to_str()).unwrap_or("Imported PDF"),
        "Imported PDF",
    );
    let now = now_iso();
    conn.execute(
        "INSERT INTO documents (id, title, original_file_path, document_type, page_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'pdf', ?4, ?5, ?5)",
        params![doc_id, title, pdf_rel, page_count.max(0), now],
    )
    .map_err(|e| format!("Failed saving PDF record: {e}"))?;

    get_document_detail(conn, &doc_id)
}

pub fn import_pdf_bytes(
    conn: &Connection,
    dirs: &DocumentDirs,
    filename: &str,
    base64_data: &str,
    page_count: i64,
) -> Result<DocumentDetail, String> {
    let raw_b64 = base64_data.split(',').next_back().unwrap_or(base64_data);
    let bytes = B64
        .decode(raw_b64.trim())
        .map_err(|e| format!("Invalid base64 PDF payload: {e}"))?;
    if bytes.len() < 5 || bytes.len() as u64 > MAX_PDF_BYTES || !bytes.starts_with(b"%PDF-") {
        return Err("Invalid or oversized PDF file".to_string());
    }

    let doc_id = Uuid::new_v4().to_string();
    let pdf_rel = format!("pdf/{doc_id}.pdf");
    let pdf_abs = resolve_inside_dir(&dirs.root, Path::new(&pdf_rel))?;
    fs::write(&pdf_abs, &bytes).map_err(|e| format!("Failed saving PDF: {e}"))?;

    let title = sanitize_title(
        Path::new(filename).file_stem().and_then(|s| s.to_str()).unwrap_or("Imported PDF"),
        "Imported PDF",
    );
    let now = now_iso();
    conn.execute(
        "INSERT INTO documents (id, title, original_file_path, document_type, page_count, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'pdf', ?4, ?5, ?5)",
        params![doc_id, title, pdf_rel, page_count.max(0), now],
    )
    .map_err(|e| format!("Failed saving PDF record: {e}"))?;

    get_document_detail(conn, &doc_id)
}

pub fn upsert_pdf_page_render(
    conn: &Connection,
    dirs: &DocumentDirs,
    document_id: &str,
    page_number: i64,
    png_base64: &str,
    extracted_pdf_text: Option<&str>,
) -> Result<DocumentPageView, String> {
    let existing_page_id: Option<String> = conn
        .query_row(
            "SELECT id FROM document_pages WHERE document_id = ?1 AND page_number = ?2",
            params![document_id, page_number],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Page lookup failed: {e}"))?;

    let raw_b64 = png_base64.split(',').next_back().unwrap_or(png_base64);
    let bytes = B64
        .decode(raw_b64.trim())
        .map_err(|e| format!("Invalid rendered page PNG: {e}"))?;

    let page_id = existing_page_id.unwrap_or_else(|| Uuid::new_v4().to_string());
    let orig_rel = format!("originals/{document_id}_p{page_number}_{page_id}.png");
    let thumb_rel = format!("thumbnails/{document_id}_p{page_number}_{page_id}.png");
    let orig_abs = resolve_inside_dir(&dirs.root, Path::new(&orig_rel))?;
    let thumb_abs = resolve_inside_dir(&dirs.root, Path::new(&thumb_rel))?;

    fs::write(&orig_abs, &bytes).map_err(|e| format!("Failed writing PDF page image: {e}"))?;
    let (w, h) = image_cv::save_thumbnail(&orig_abs, &thumb_abs)?;
    let now = now_iso();

    conn.execute(
        "INSERT INTO document_pages
         (id, document_id, page_number, original_image_path, processed_image_path, thumbnail_path, rotation, enhancement_mode, crop_json, width, height, created_at)
         VALUES (?1, ?2, ?3, ?4, NULL, ?5, 0, 'original', NULL, ?6, ?7, ?8)
         ON CONFLICT(id) DO UPDATE SET
            original_image_path = excluded.original_image_path,
            thumbnail_path = excluded.thumbnail_path,
            width = excluded.width,
            height = excluded.height",
        params![page_id, document_id, page_number, orig_rel, thumb_rel, w as i64, h as i64, now],
    )
    .map_err(|e| format!("Failed saving PDF page record: {e}"))?;

    if let Some(txt) = extracted_pdf_text.map(str::trim).filter(|s| !s.is_empty()) {
        conn.execute(
            "INSERT INTO ocr_results
             (id, document_id, page_id, extracted_text, corrected_text, language, confidence, processing_status, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?4, 'pdf-text', NULL, 'pdf_text', ?5, ?5)
             ON CONFLICT(page_id) DO UPDATE SET
                extracted_text = excluded.extracted_text,
                corrected_text = CASE WHEN TRIM(ocr_results.corrected_text) = '' THEN excluded.extracted_text ELSE ocr_results.corrected_text END,
                processing_status = 'pdf_text',
                updated_at = excluded.updated_at",
            params![Uuid::new_v4().to_string(), document_id, page_id, txt, now],
        )
        .map_err(|e| format!("Failed storing PDF text layer: {e}"))?;
    } else {
        ensure_ocr_placeholder(conn, document_id, &page_id)?;
    }

    conn.execute(
        "UPDATE documents SET page_count = MAX(page_count, ?1), updated_at = ?2 WHERE id = ?3",
        params![page_number, now, document_id],
    )
    .map_err(|e| format!("Failed updating PDF page_count: {e}"))?;

    let detail = get_document_detail(conn, document_id)?;
    detail
        .pages
        .into_iter()
        .find(|p| p.id == page_id)
        .ok_or_else(|| "Rendered page missing after insert".to_string())
}

pub fn apply_page_processing(
    conn: &Connection,
    dirs: &DocumentDirs,
    page_id: &str,
    opts: &PageProcessOptions,
) -> Result<DocumentPageView, String> {
    let (doc_id, orig_rel): (String, String) = conn
        .query_row(
            "SELECT document_id, original_image_path FROM document_pages WHERE id = ?1",
            params![page_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("Page lookup failed: {e}"))?
        .ok_or_else(|| "Document page not found".to_string())?;

    let orig_abs = resolve_inside_dir(&dirs.root, Path::new(&orig_rel))?;
    let proc_rel = format!("processed/{doc_id}_{page_id}.png");
    let thumb_rel = format!("thumbnails/{doc_id}_{page_id}.png");
    let proc_abs = resolve_inside_dir(&dirs.root, Path::new(&proc_rel))?;
    let thumb_abs = resolve_inside_dir(&dirs.root, Path::new(&thumb_rel))?;

    let (pw, ph) = image_cv::process_page_image(&orig_abs, &proc_abs, &thumb_abs, opts)?;
    let crop_json = serde_json::to_string(&opts.crop).ok();
    let now = now_iso();

    conn.execute(
        "UPDATE document_pages
         SET processed_image_path = ?1, thumbnail_path = ?2, rotation = ?3, enhancement_mode = ?4, crop_json = ?5, width = ?6, height = ?7
         WHERE id = ?8",
        params![
            proc_rel,
            thumb_rel,
            opts.rotation,
            opts.enhancement,
            crop_json,
            pw as i64,
            ph as i64,
            page_id
        ],
    )
    .map_err(|e| format!("Failed updating processed page record: {e}"))?;

    conn.execute(
        "UPDATE documents SET updated_at = ?1 WHERE id = ?2",
        params![now, doc_id],
    )
    .map_err(|e| format!("Failed updating document timestamp: {e}"))?;

    let detail = get_document_detail(conn, &doc_id)?;
    detail
        .pages
        .into_iter()
        .find(|p| p.id == page_id)
        .ok_or_else(|| "Page missing after update".to_string())
}

pub fn remove_page(
    conn: &Connection,
    document_id: &str,
    page_id: &str,
    confirm: bool,
) -> Result<DocumentDetail, String> {
    if !confirm {
        return Err("Removing a page requires explicit user confirmation".to_string());
    }
    let changed = conn
        .execute(
            "DELETE FROM document_pages WHERE id = ?1 AND document_id = ?2",
            params![page_id.trim(), document_id.trim()],
        )
        .map_err(|e| format!("Failed deleting page: {e}"))?;
    if changed == 0 {
        return Err("Page not found".to_string());
    }

    // Re-number remaining pages sequentially starting at 1
    let mut stmt = conn
        .prepare("SELECT id FROM document_pages WHERE document_id = ?1 ORDER BY page_number ASC")
        .map_err(|e| format!("Failed querying remaining pages: {e}"))?;
    let remaining: Vec<String> = stmt
        .query_map(params![document_id], |r| r.get(0))
        .map_err(|e| format!("Page renumber error: {e}"))?
        .filter_map(Result::ok)
        .collect();
    for (idx, pid) in remaining.iter().enumerate() {
        conn.execute(
            "UPDATE document_pages SET page_number = ?1 WHERE id = ?2",
            params![(idx + 1) as i64, pid],
        )
        .map_err(|e| format!("Page renumber update failed: {e}"))?;
    }
    conn.execute(
        "UPDATE documents SET page_count = ?1, updated_at = ?2 WHERE id = ?3",
        params![remaining.len() as i64, now_iso(), document_id],
    )
    .map_err(|e| format!("Document page_count update failed: {e}"))?;

    get_document_detail(conn, document_id)
}

pub fn reorder_pages(
    conn: &Connection,
    document_id: &str,
    ordered_page_ids: Vec<String>,
) -> Result<DocumentDetail, String> {
    for (idx, pid) in ordered_page_ids.iter().enumerate() {
        conn.execute(
            "UPDATE document_pages SET page_number = ?1 WHERE id = ?2 AND document_id = ?3",
            params![(idx + 1) as i64, pid.trim(), document_id.trim()],
        )
        .map_err(|e| format!("Reorder failed: {e}"))?;
    }
    conn.execute(
        "UPDATE documents SET updated_at = ?1 WHERE id = ?2",
        params![now_iso(), document_id.trim()],
    )
    .map_err(|e| format!("Document timestamp update failed: {e}"))?;
    get_document_detail(conn, document_id)
}

pub fn retake_page_image(
    conn: &Connection,
    dirs: &DocumentDirs,
    page_id: &str,
    png_base64: &str,
) -> Result<DocumentPageView, String> {
    let doc_id: String = conn
        .query_row(
            "SELECT document_id FROM document_pages WHERE id = ?1",
            params![page_id.trim()],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Page lookup failed: {e}"))?
        .ok_or_else(|| "Page not found".to_string())?;

    let raw_b64 = png_base64.split(',').next_back().unwrap_or(png_base64);
    let bytes = B64
        .decode(raw_b64.trim())
        .map_err(|e| format!("Invalid retake image payload: {e}"))?;
    let orig_rel = format!("originals/{doc_id}_{page_id}_retake.png");
    let thumb_rel = format!("thumbnails/{doc_id}_{page_id}.png");
    let orig_abs = resolve_inside_dir(&dirs.root, Path::new(&orig_rel))?;
    let thumb_abs = resolve_inside_dir(&dirs.root, Path::new(&thumb_rel))?;
    fs::write(&orig_abs, &bytes).map_err(|e| format!("Failed saving retake image: {e}"))?;
    let (w, h) = image_cv::save_thumbnail(&orig_abs, &thumb_abs)?;

    conn.execute(
        "UPDATE document_pages
         SET original_image_path = ?1, processed_image_path = NULL, thumbnail_path = ?2, rotation = 0, enhancement_mode = 'original', crop_json = NULL, width = ?3, height = ?4
         WHERE id = ?5",
        params![orig_rel, thumb_rel, w as i64, h as i64, page_id],
    )
    .map_err(|e| format!("Failed updating retaken page: {e}"))?;

    let detail = get_document_detail(conn, &doc_id)?;
    detail
        .pages
        .into_iter()
        .find(|p| p.id == page_id)
        .ok_or_else(|| "Retaken page not found".to_string())
}

pub fn run_ocr_for_page(
    conn: &Connection,
    dirs: &DocumentDirs,
    page_id: &str,
    language: &str,
    psm: u8,
) -> Result<OcrExtractionResult, String> {
    let (doc_id, orig_rel, proc_rel): (String, String, Option<String>) = conn
        .query_row(
            "SELECT document_id, original_image_path, processed_image_path FROM document_pages WHERE id = ?1",
            params![page_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("Page lookup failed: {e}"))?
        .ok_or_else(|| "Document page not found".to_string())?;

    let target_rel = proc_rel.unwrap_or(orig_rel);
    let abs_path = resolve_inside_dir(&dirs.root, Path::new(&target_rel))?;
    if !abs_path.is_file() {
        return Err("Page image file missing on disk".to_string());
    }

    let res = ocr_engine::extract_text_tsv(&abs_path, language, psm)?;
    let now = now_iso();

    conn.execute(
        "INSERT INTO ocr_results
         (id, document_id, page_id, extracted_text, corrected_text, language, confidence, processing_status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?4, ?5, ?6, ?7, ?8, ?8)
         ON CONFLICT(page_id) DO UPDATE SET
            extracted_text = excluded.extracted_text,
            corrected_text = CASE WHEN TRIM(ocr_results.corrected_text) = '' OR ocr_results.corrected_text = ocr_results.extracted_text THEN excluded.extracted_text ELSE ocr_results.corrected_text END,
            language = excluded.language,
            confidence = excluded.confidence,
            processing_status = excluded.processing_status,
            updated_at = excluded.updated_at",
        params![
            Uuid::new_v4().to_string(),
            doc_id,
            page_id,
            res.extracted_text,
            res.language,
            res.confidence,
            res.status,
            now
        ],
    )
    .map_err(|e| format!("Failed persisting OCR result: {e}"))?;

    Ok(res)
}

pub fn save_ocr_correction(
    conn: &Connection,
    page_id: &str,
    corrected_text: &str,
) -> Result<(), String> {
    let now = now_iso();
    let changed = conn
        .execute(
            "UPDATE ocr_results SET corrected_text = ?1, updated_at = ?2 WHERE page_id = ?3",
            params![corrected_text, now, page_id.trim()],
        )
        .map_err(|e| format!("Failed saving corrected OCR text: {e}"))?;
    if changed == 0 {
        return Err("OCR record not found for page".to_string());
    }
    Ok(())
}

pub fn collect_document_text(conn: &Connection, document_id: &str) -> Result<(String, String), String> {
    let doc_title: String = conn
        .query_row(
            "SELECT title FROM documents WHERE id = ?1",
            params![document_id.trim()],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("Document lookup failed: {e}"))?
        .ok_or_else(|| "Document not found".to_string())?;

    let mut stmt = conn
        .prepare(
            "SELECT p.page_number,
                    CASE WHEN TRIM(COALESCE(o.corrected_text, '')) != '' THEN o.corrected_text ELSE COALESCE(o.extracted_text, '') END AS txt
             FROM document_pages p
             LEFT JOIN ocr_results o ON o.page_id = p.id
             WHERE p.document_id = ?1
             ORDER BY p.page_number ASC",
        )
        .map_err(|e| format!("OCR text collect failed: {e}"))?;

    let parts: Vec<String> = stmt
        .query_map(params![document_id.trim()], |r| {
            let pnum: i64 = r.get(0)?;
            let txt: String = r.get(1)?;
            Ok((pnum, txt))
        })
        .map_err(|e| format!("OCR text map failed: {e}"))?
        .filter_map(Result::ok)
        .filter(|(_, txt)| !txt.trim().is_empty())
        .map(|(pnum, txt)| format!("## Page {pnum}\n\n{}", txt.trim()))
        .collect();

    Ok((doc_title, parts.join("\n\n---\n\n")))
}

pub fn link_document_to_note(
    conn: &Connection,
    note_id: &str,
    document_id: &str,
) -> Result<(), String> {
    conn.execute(
        "INSERT OR IGNORE INTO note_documents (note_id, document_id, created_at) VALUES (?1, ?2, ?3)",
        params![note_id.trim(), document_id.trim(), now_iso()],
    )
    .map_err(|e| format!("Failed linking note and document: {e}"))?;
    Ok(())
}

pub fn save_ocr_as_new_note(
    conn: &Connection,
    vault_dir: &Path,
    document_id: &str,
    note_title: Option<&str>,
) -> Result<NoteRecord, String> {
    let (doc_title, combined_text) = collect_document_text(conn, document_id)?;
    if combined_text.trim().is_empty() {
        return Err("No extracted or corrected OCR text available to save".to_string());
    }
    let final_title = note_title
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&doc_title);

    let saved = save_note_record(
        conn,
        vault_dir,
        None,
        final_title,
        &combined_text,
        None,
        Some(vec!["ocr-scan".to_string()]),
        None,
        false,
    )?;
    link_document_to_note(conn, &saved.note.id, document_id)?;
    Ok(saved.note)
}

pub fn append_ocr_to_existing_note(
    conn: &Connection,
    vault_dir: &Path,
    document_id: &str,
    note_id: &str,
    confirm_append: bool,
) -> Result<NoteRecord, String> {
    if !confirm_append {
        return Err("APPEND_CONFIRMATION_REQUIRED: Confirm before appending OCR text to an existing note.".to_string());
    }
    let (doc_title, combined_text) = collect_document_text(conn, document_id)?;
    if combined_text.trim().is_empty() {
        return Err("No OCR text available to append".to_string());
    }
    let existing = crate::notes_engine::get_note_by_id(conn, note_id)?;
    let updated_content = format!(
        "{}\n\n---\n\n### Scanned Document: {}\n\n{}",
        existing.content.trim_end(),
        doc_title,
        combined_text
    );
    let saved = save_note_record(
        conn,
        vault_dir,
        Some(&existing.id),
        &existing.title,
        &updated_content,
        existing.folder_id.as_deref(),
        Some(existing.tags),
        None,
        true,
    )?;
    link_document_to_note(conn, &saved.note.id, document_id)?;
    Ok(saved.note)
}

pub fn search_ocr_documents(
    conn: &Connection,
    raw_query: &str,
    limit: i64,
) -> Result<Vec<OcrSearchHit>, String> {
    let trimmed = raw_query.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    let tokens: Vec<String> = trimmed
        .split(|c: char| !c.is_alphanumeric() && c != '_')
        .filter(|s| !s.is_empty())
        .map(|s| format!("\"{s}\"*"))
        .collect();
    if tokens.is_empty() {
        return Ok(Vec::new());
    }
    let fts_expr = tokens.join(" AND ");

    let mut stmt = conn
        .prepare(
            "SELECT d.id, ocr_fts.page_id, d.title, d.document_type,
                    snippet(ocr_fts, 3, '<mark>', '</mark>', '...', 24) AS snip,
                    bm25(ocr_fts, 0.0, 0.0, 2.0, 1.0) AS rank_score,
                    d.updated_at
             FROM ocr_fts
             JOIN documents d ON d.id = ocr_fts.document_id
             WHERE ocr_fts MATCH ?1
             ORDER BY rank_score
             LIMIT ?2",
        )
        .map_err(|e| format!("OCR FTS5 prepare failed: {e}"))?;
    let rows = stmt
        .query_map(params![fts_expr, limit.clamp(1, 100)], |r| {
            let rank: f64 = r.get(5).unwrap_or(0.0);
            Ok(OcrSearchHit {
                document_id: r.get(0)?,
                page_id: r.get(1)?,
                document_title: r.get(2)?,
                document_type: r.get(3)?,
                snippet: r.get::<_, String>(4).unwrap_or_default(),
                score: 1.0 / (1.0 + rank.abs()),
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| format!("OCR FTS5 search failed: {e}"))?;

    Ok(rows.filter_map(Result::ok).collect())
}

pub fn read_page_image_data_url(
    conn: &Connection,
    dirs: &DocumentDirs,
    page_id: &str,
    variant: &str,
) -> Result<String, String> {
    let (orig_rel, proc_rel, thumb_rel): (String, Option<String>, Option<String>) = conn
        .query_row(
            "SELECT original_image_path, processed_image_path, thumbnail_path FROM document_pages WHERE id = ?1",
            params![page_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()
        .map_err(|e| format!("Page lookup failed: {e}"))?
        .ok_or_else(|| "Page not found".to_string())?;

    let rel = match variant {
        "thumbnail" => thumb_rel.unwrap_or(orig_rel),
        "processed" => proc_rel.unwrap_or(orig_rel),
        _ => orig_rel,
    };
    let abs = resolve_inside_dir(&dirs.root, Path::new(&rel))?;
    let bytes = fs::read(&abs).map_err(|e| format!("Failed reading image file: {e}"))?;
    let mime = match abs
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .as_deref()
    {
        Some("jpg" | "jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        _ => "image/png",
    };
    Ok(format!("data:{mime};base64,{}", B64.encode(bytes)))
}

pub fn read_pdf_base64(
    conn: &Connection,
    dirs: &DocumentDirs,
    document_id: &str,
) -> Result<String, String> {
    let (doc_type, rel_path): (String, String) = conn
        .query_row(
            "SELECT document_type, original_file_path FROM documents WHERE id = ?1",
            params![document_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()
        .map_err(|e| format!("Document lookup failed: {e}"))?
        .ok_or_else(|| "Document not found".to_string())?;
    if doc_type != "pdf" {
        return Err("Document is not a PDF".to_string());
    }
    let abs = resolve_inside_dir(&dirs.root, Path::new(&rel_path))?;
    let bytes = fs::read(&abs).map_err(|e| format!("Failed reading local PDF: {e}"))?;
    Ok(B64.encode(bytes))
}
