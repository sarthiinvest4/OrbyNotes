use crate::notes_engine::{fetch_tags_for_note, now_iso};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ChunkConfig {
    pub chunk_size_tokens: usize,
    pub chunk_overlap_tokens: usize,
}

impl Default for ChunkConfig {
    fn default() -> Self {
        Self {
            chunk_size_tokens: 480,
            chunk_overlap_tokens: 64,
        }
    }
}

#[derive(Debug, Serialize, Deserialize, Clone, Default)]
pub struct ChunkMetadata {
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub note_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub recording_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folder: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_number: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_ms: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_ms: Option<i64>,
}

#[derive(Debug, Clone)]
pub struct PlannedChunk {
    pub content: String,
    pub metadata: ChunkMetadata,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IndexingStatusSummary {
    pub total_indexed_notes: i64,
    pub total_indexed_documents: i64,
    pub total_indexed_recordings: i64,
    pub total_chunks: i64,
    pub total_embeddings: i64,
    pub pending_sources: i64,
    pub failed_jobs: i64,
    pub last_indexed_at: Option<String>,
    pub embedding_model: String,
    pub embedding_dimensions: Option<i64>,
    pub index_storage_bytes: i64,
    pub paused: bool,
    pub running: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KnowledgeSourceItem {
    pub id: String,
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    pub content_hash: String,
    pub indexing_status: String,
    pub chunk_count: i64,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct IndexRunReport {
    pub processed_sources: usize,
    pub skipped_unchanged: usize,
    pub duplicate_content_detected: usize,
    pub chunks_created: usize,
    pub embeddings_created: usize,
    pub failed_sources: usize,
    pub paused_or_cancelled: bool,
    pub detected_dimensions: Option<usize>,
    pub warning: Option<String>,
}

#[derive(Debug, Clone)]
pub struct VectorHit {
    pub chunk_id: String,
    pub source_row_id: String,
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    pub content: String,
    pub metadata: ChunkMetadata,
    pub score: f64,
}

pub fn sha256_str(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    format!("{:x}", h.finalize())
}

pub fn pack_f32_le(vec: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(vec.len() * 4);
    for &v in vec {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

pub fn unpack_f32_le(bytes: &[u8]) -> Vec<f32> {
    bytes
        .chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let mut dot = 0.0f64;
    let mut na = 0.0f64;
    let mut nb = 0.0f64;
    for (&x, &y) in a.iter().zip(b.iter()) {
        let xf = x as f64;
        let yf = y as f64;
        dot += xf * yf;
        na += xf * xf;
        nb += yf * yf;
    }
    let denom = na.sqrt() * nb.sqrt();
    if denom <= 1e-12 {
        0.0
    } else {
        (dot / denom).clamp(-1.0, 1.0)
    }
}

/// Structure-aware chunker preserving headings, paragraphs, and Hindi/English sentences.
pub fn chunk_text_preserving_structure(
    text: &str,
    base_meta: &ChunkMetadata,
    config: &ChunkConfig,
) -> Vec<PlannedChunk> {
    let cleaned = text.trim();
    if cleaned.is_empty() {
        return Vec::new();
    }

    let target_chars = (config.chunk_size_tokens.clamp(100, 1500)) * 4;
    let overlap_chars = (config.chunk_overlap_tokens.clamp(0, 300)) * 4;

    let mut current_heading = base_meta.section.clone();
    let mut blocks: Vec<(Option<String>, String)> = Vec::new();

    for raw_para in cleaned.split("\n\n") {
        let p = raw_para.trim();
        if p.is_empty() {
            continue;
        }
        if let Some(first_line) = p.lines().next() {
            let trimmed_line = first_line.trim();
            if trimmed_line.starts_with('#') {
                current_heading = Some(trimmed_line.trim_start_matches('#').trim().to_string());
            }
        }
        blocks.push((current_heading.clone(), p.to_string()));
    }

    let mut chunks: Vec<PlannedChunk> = Vec::new();
    let mut acc = String::new();
    let mut acc_heading: Option<String> = base_meta.section.clone();

    let flush = |acc: &mut String, heading: &Option<String>, out: &mut Vec<PlannedChunk>| {
        let piece = acc.trim();
        if !piece.is_empty() {
            let mut m = base_meta.clone();
            if heading.is_some() {
                m.section = heading.clone();
            }
            out.push(PlannedChunk {
                content: piece.to_string(),
                metadata: m,
            });
        }
    };

    for (heading, para) in blocks {
        if acc.is_empty() {
            acc_heading = heading.clone();
        }
        if acc.len() + para.len() + 2 <= target_chars {
            if !acc.is_empty() {
                acc.push_str("\n\n");
            }
            acc.push_str(&para);
            continue;
        }

        if !acc.is_empty() {
            flush(&mut acc, &acc_heading, &mut chunks);
            // Retain trailing sentence/char overlap cleanly on char boundaries
            let tail: String = acc
                .chars()
                .rev()
                .take(overlap_chars)
                .collect::<String>()
                .chars()
                .rev()
                .collect();
            acc = tail.trim_start().to_string();
            acc_heading = heading.clone();
        }

        if para.len() <= target_chars {
            if !acc.is_empty() {
                acc.push_str("\n\n");
            }
            acc.push_str(&para);
        } else {
            // Split oversized single paragraph along sentence boundaries
            let chars: Vec<char> = para.chars().collect();
            let mut start = 0usize;
            while start < chars.len() {
                let hard_end = (start + target_chars).min(chars.len());
                let mut end = hard_end;
                if hard_end < chars.len() {
                    let floor = start + (target_chars * 3) / 5;
                    for i in (floor..hard_end).rev() {
                        if matches!(chars[i], '.' | '!' | '?' | '।' | '\n') {
                            end = i + 1;
                            break;
                        }
                    }
                }
                let slice: String = chars[start..end].iter().collect();
                let mut m = base_meta.clone();
                if heading.is_some() {
                    m.section = heading.clone();
                }
                if !slice.trim().is_empty() {
                    chunks.push(PlannedChunk {
                        content: slice.trim().to_string(),
                        metadata: m,
                    });
                }
                if end >= chars.len() {
                    break;
                }
                start = end.saturating_sub(overlap_chars).max(start + 1);
            }
            acc.clear();
        }
    }

    if !acc.is_empty() {
        flush(&mut acc, &acc_heading, &mut chunks);
    }

    chunks
}

struct DiscoveredSource {
    source_type: String,
    source_id: String,
    title: String,
    content_hash: String,
    chunks: Vec<PlannedChunk>,
}

fn collect_all_active_sources(
    conn: &Connection,
    config: &ChunkConfig,
) -> Result<Vec<DiscoveredSource>, String> {
    let mut sources = Vec::new();

    // 1. Markdown Notes (excluding trashed & archived)
    {
        let mut stmt = conn
            .prepare(
                "SELECT n.id, n.title, n.content, f.name
                 FROM notes n
                 LEFT JOIN folders f ON f.id = n.folder_id
                 WHERE n.deleted_at IS NULL AND n.is_archived = 0",
            )
            .map_err(|e| format!("Failed scanning notes for indexing: {e}"))?;
        let rows = stmt
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, Option<String>>(3)?,
                ))
            })
            .map_err(|e| format!("Note scan error: {e}"))?;
        for r in rows.filter_map(Result::ok) {
            let (nid, title, content, folder) = r;
            let tags = fetch_tags_for_note(conn, &nid).unwrap_or_default();
            let full_for_hash = format!("{title}\n{:?}\n{:?}\n{content}", folder, tags);
            let meta = ChunkMetadata {
                source_type: "note".to_string(),
                source_id: nid.clone(),
                title: title.clone(),
                note_id: Some(nid.clone()),
                folder,
                tags,
                ..Default::default()
            };
            let chunks = chunk_text_preserving_structure(&format!("# {title}\n\n{content}"), &meta, config);
            if !chunks.is_empty() {
                sources.push(DiscoveredSource {
                    source_type: "note".to_string(),
                    source_id: nid,
                    title,
                    content_hash: sha256_str(&full_for_hash),
                    chunks,
                });
            }
        }
    }

    // 2. Documents (PDF text & OCR extracted/corrected text, preserving page_number)
    {
        let mut doc_stmt = conn
            .prepare("SELECT id, title, document_type FROM documents")
            .map_err(|e| format!("Failed scanning documents: {e}"))?;
        let docs: Vec<(String, String, String)> = doc_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| format!("Document scan error: {e}"))?
            .filter_map(Result::ok)
            .collect();

        for (doc_id, title, doc_type) in docs {
            let stype = if doc_type == "pdf" { "pdf" } else { "ocr" };
            let mut page_stmt = conn
                .prepare(
                    "SELECT p.page_number,
                            CASE WHEN TRIM(COALESCE(o.corrected_text, '')) != '' THEN o.corrected_text ELSE COALESCE(o.extracted_text, '') END AS txt
                     FROM document_pages p
                     LEFT JOIN ocr_results o ON o.page_id = p.id
                     WHERE p.document_id = ?1
                     ORDER BY p.page_number ASC",
                )
                .map_err(|e| format!("Document pages scan failed: {e}"))?;
            let page_rows: Vec<(i64, String)> = page_stmt
                .query_map(params![doc_id], |r| -> rusqlite::Result<(i64, String)> {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(|e| format!("Document page map failed: {e}"))?
                .filter_map(Result::ok)
                .filter(|(_, txt)| !txt.trim().is_empty())
                .collect();

            if page_rows.is_empty() {
                continue;
            }
            let mut combined_hash_input = format!("{title}\n");
            let mut chunks = Vec::new();
            for (pnum, txt) in page_rows {
                combined_hash_input.push_str(&format!("p{pnum}:{txt}\n"));
                let meta = ChunkMetadata {
                    source_type: stype.to_string(),
                    source_id: doc_id.clone(),
                    title: title.clone(),
                    document_id: Some(doc_id.clone()),
                    page_number: Some(pnum),
                    ..Default::default()
                };
                chunks.extend(chunk_text_preserving_structure(&txt, &meta, config));
            }
            if !chunks.is_empty() {
                sources.push(DiscoveredSource {
                    source_type: stype.to_string(),
                    source_id: doc_id,
                    title,
                    content_hash: sha256_str(&combined_hash_input),
                    chunks,
                });
            }
        }
    }

    // 3. Voice Recordings (preserving start_ms & end_ms timestamps)
    {
        let mut rec_stmt = conn
            .prepare("SELECT id, title FROM recordings WHERE deleted_at IS NULL")
            .map_err(|e| format!("Failed scanning recordings: {e}"))?;
        let recs: Vec<(String, String)> = rec_stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| format!("Recording scan error: {e}"))?
            .filter_map(Result::ok)
            .collect();

        for (rec_id, title) in recs {
            let mut seg_stmt = conn
                .prepare(
                    "SELECT start_ms, end_ms,
                            CASE WHEN TRIM(corrected_text) != '' THEN corrected_text ELSE original_text END AS txt
                     FROM transcript_segments
                     WHERE recording_id = ?1
                     ORDER BY start_ms ASC",
                )
                .map_err(|e| format!("Transcript segments scan failed: {e}"))?;
            let segs: Vec<(i64, i64, String)> = seg_stmt
                .query_map(params![rec_id], |r| -> rusqlite::Result<(i64, i64, String)> {
                    Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?))
                })
                .map_err(|e| format!("Transcript segment map failed: {e}"))?
                .filter_map(Result::ok)
                .filter(|(_, _, txt)| !txt.trim().is_empty())
                .collect();

            if segs.is_empty() {
                continue;
            }

            let mut hash_input = format!("{title}\n");
            let mut chunks = Vec::new();
            let target_chars = (config.chunk_size_tokens.clamp(100, 1500)) * 4;

            let mut cur_text = String::new();
            let mut cur_start: Option<i64> = None;
            let mut cur_end: i64 = 0;

            for (s_ms, e_ms, txt) in segs {
                hash_input.push_str(&format!("{s_ms}-{e_ms}:{txt}\n"));
                if cur_start.is_none() {
                    cur_start = Some(s_ms);
                }
                if !cur_text.is_empty() && cur_text.len() + txt.len() + 1 > target_chars {
                    let meta = ChunkMetadata {
                        source_type: "voice".to_string(),
                        source_id: rec_id.clone(),
                        title: title.clone(),
                        recording_id: Some(rec_id.clone()),
                        start_ms: cur_start,
                        end_ms: Some(cur_end),
                        ..Default::default()
                    };
                    chunks.push(PlannedChunk {
                        content: cur_text.trim().to_string(),
                        metadata: meta,
                    });
                    cur_text.clear();
                    cur_start = Some(s_ms);
                }
                if !cur_text.is_empty() {
                    cur_text.push(' ');
                }
                cur_text.push_str(txt.trim());
                cur_end = e_ms;
            }
            if !cur_text.trim().is_empty() {
                let meta = ChunkMetadata {
                    source_type: "voice".to_string(),
                    source_id: rec_id.clone(),
                    title: title.clone(),
                    recording_id: Some(rec_id.clone()),
                    start_ms: cur_start,
                    end_ms: Some(cur_end),
                    ..Default::default()
                };
                chunks.push(PlannedChunk {
                    content: cur_text.trim().to_string(),
                    metadata: meta,
                });
            }

            if !chunks.is_empty() {
                sources.push(DiscoveredSource {
                    source_type: "voice".to_string(),
                    source_id: rec_id,
                    title,
                    content_hash: sha256_str(&hash_input),
                    chunks,
                });
            }
        }
    }

    Ok(sources)
}

pub fn remove_deleted_sources_from_index(conn: &Connection) -> Result<usize, String> {
    let mut stmt = conn
        .prepare("SELECT id, source_type, source_id FROM knowledge_sources")
        .map_err(|e| format!("Failed reading knowledge_sources: {e}"))?;
    let all_ks: Vec<(String, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
        .map_err(|e| format!("knowledge_sources map error: {e}"))?
        .filter_map(Result::ok)
        .collect();

    let mut removed = 0usize;
    for (ks_id, stype, sid) in all_ks {
        let alive: i64 = match stype.as_str() {
            "note" => conn
                .query_row(
                    "SELECT COUNT(*) FROM notes WHERE id = ?1 AND deleted_at IS NULL AND is_archived = 0",
                    params![sid],
                    |r| r.get(0),
                )
                .unwrap_or(0),
            "pdf" | "ocr" => conn
                .query_row(
                    "SELECT COUNT(*) FROM documents WHERE id = ?1",
                    params![sid],
                    |r| r.get(0),
                )
                .unwrap_or(0),
            "voice" => conn
                .query_row(
                    "SELECT COUNT(*) FROM recordings WHERE id = ?1 AND deleted_at IS NULL",
                    params![sid],
                    |r| r.get(0),
                )
                .unwrap_or(0),
            _ => 0,
        };
        if alive == 0 {
            conn.execute("DELETE FROM knowledge_sources WHERE id = ?1", params![ks_id])
                .map_err(|e| format!("Failed removing deleted source from index: {e}"))?;
            removed += 1;
        }
    }
    Ok(removed)
}

pub async fn fetch_ollama_embeddings_batch(
    ollama_url: &str,
    model: &str,
    texts: &[String],
) -> Result<Vec<Vec<f32>>, String> {
    if texts.is_empty() {
        return Ok(Vec::new());
    }
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let mut last_err = String::new();
    for attempt in 0..2 {
        let resp = client
            .post(format!("{ollama_url}/api/embed"))
            .json(&serde_json::json!({ "model": model, "input": texts }))
            .send()
            .await;

        match resp {
            Ok(r) if r.status().is_success() => {
                let body: serde_json::Value = r
                    .json()
                    .await
                    .map_err(|e| format!("Invalid embedding JSON: {e}"))?;
                let arr = body["embeddings"]
                    .as_array()
                    .ok_or_else(|| "Ollama /api/embed response missing 'embeddings' array".to_string())?;
                let mut vecs = Vec::with_capacity(arr.len());
                for item in arr {
                    let v: Vec<f32> = item
                        .as_array()
                        .map(|nums| {
                            nums.iter()
                                .filter_map(|n| n.as_f64().map(|x| x as f32))
                                .collect()
                        })
                        .unwrap_or_default();
                    if v.is_empty() {
                        return Err("Ollama returned an empty embedding vector".to_string());
                    }
                    vecs.push(v);
                }
                return Ok(vecs);
            }
            Ok(r) if r.status().as_u16() == 404 => {
                // Legacy /api/embeddings single-item fallback
                let mut out = Vec::with_capacity(texts.len());
                for t in texts {
                    let leg = client
                        .post(format!("{ollama_url}/api/embeddings"))
                        .json(&serde_json::json!({ "model": model, "prompt": t }))
                        .send()
                        .await
                        .map_err(|_| "Cannot connect to local Ollama embeddings endpoint".to_string())?;
                    if !leg.status().is_success() {
                        return Err(format!("Ollama embedding failed ({})", leg.status()));
                    }
                    let b: serde_json::Value = leg
                        .json()
                        .await
                        .map_err(|e| format!("Invalid legacy embed JSON: {e}"))?;
                    let v: Vec<f32> = b["embedding"]
                        .as_array()
                        .map(|nums| {
                            nums.iter()
                                .filter_map(|n| n.as_f64().map(|x| x as f32))
                                .collect()
                        })
                        .unwrap_or_default();
                    if v.is_empty() {
                        return Err("Empty embedding returned".to_string());
                    }
                    out.push(v);
                }
                return Ok(out);
            }
            Ok(r) => {
                let status = r.status();
                let body = r.text().await.unwrap_or_default();
                last_err = format!("Ollama embedding error ({status}): {body}");
            }
            Err(e) => {
                last_err = format!("Cannot reach local Ollama at {ollama_url}: {e}");
            }
        }
        if attempt == 0 {
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    }
    Err(last_err)
}

pub async fn run_incremental_indexing(
    db_path: &std::path::Path,
    ollama_url: &str,
    embed_model: &str,
    config: &ChunkConfig,
    target_source_id: Option<&str>,
    retry_failed_only: bool,
    paused_flag: &AtomicBool,
    cancel_flag: &AtomicBool,
) -> Result<IndexRunReport, String> {
    let sources = {
        let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
        let _ = conn.execute("PRAGMA foreign_keys = ON;", []);
        let _ = remove_deleted_sources_from_index(&conn);
        collect_all_active_sources(&conn, config)?
    };

    let mut report = IndexRunReport {
        processed_sources: 0,
        skipped_unchanged: 0,
        duplicate_content_detected: 0,
        chunks_created: 0,
        embeddings_created: 0,
        failed_sources: 0,
        paused_or_cancelled: false,
        detected_dimensions: None,
        warning: None,
    };

    let mut seen_hashes: HashSet<String> = HashSet::new();

    for src in sources {
        if paused_flag.load(Ordering::SeqCst) || cancel_flag.load(Ordering::SeqCst) {
            report.paused_or_cancelled = true;
            break;
        }
        if let Some(target_sid) = target_source_id {
            if src.source_id != target_sid {
                continue;
            }
        }
        if !seen_hashes.insert(src.content_hash.clone()) {
            report.duplicate_content_detected += 1;
        }

        let (ks_row_id, needs_work, existing_status) = {
            let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
            let existing: Option<(String, String, String)> = conn
                .query_row(
                    "SELECT id, content_hash, indexing_status FROM knowledge_sources WHERE source_type = ?1 AND source_id = ?2",
                    params![src.source_type, src.source_id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()
                .map_err(|e| format!("Source lookup failed: {e}"))?;

            match existing {
                Some((id, prev_hash, status)) => {
                    let changed = prev_hash != src.content_hash || status != "indexed";
                    (id, changed, status)
                }
                None => {
                    let new_id = Uuid::new_v4().to_string();
                    let now = now_iso();
                    conn.execute(
                        "INSERT INTO knowledge_sources (id, source_type, source_id, title, content_hash, indexing_status, created_at, updated_at)
                         VALUES (?1, ?2, ?3, ?4, ?5, 'pending', ?6, ?6)",
                        params![new_id, src.source_type, src.source_id, src.title, src.content_hash, now],
                    )
                    .map_err(|e| format!("Source insert failed: {e}"))?;
                    (new_id, true, "pending".to_string())
                }
            }
        };

        if retry_failed_only && existing_status != "failed" && existing_status != "pending" {
            report.skipped_unchanged += 1;
            continue;
        }
        if !needs_work && target_source_id.is_none() {
            report.skipped_unchanged += 1;
            continue;
        }

        let job_id = Uuid::new_v4().to_string();
        let started_at = now_iso();
        {
            let conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
            let _ = conn.execute(
                "INSERT INTO indexing_jobs (id, source_id, status, error_message, started_at, completed_at)
                 VALUES (?1, ?2, 'running', NULL, ?3, NULL)",
                params![job_id, ks_row_id, started_at],
            );
        }

        // Write/update chunks first so FTS5 keyword search works even if Ollama embeddings are offline
        let mut chunk_ids_and_texts = Vec::new();
        {
            let mut conn = Connection::open(db_path).map_err(|e| format!("DB open failed: {e}"))?;
            let _ = conn.execute("PRAGMA foreign_keys = ON;", []);
            let tx = conn.transaction().map_err(|e| e.to_string())?;
            tx.execute("DELETE FROM knowledge_chunks WHERE source_id = ?1", params![ks_row_id])
                .map_err(|e| format!("Failed clearing stale chunks: {e}"))?;
            let now = now_iso();
            for (idx, ch) in src.chunks.iter().enumerate() {
                let cid = Uuid::new_v4().to_string();
                let meta_json = serde_json::to_string(&ch.metadata).unwrap_or_else(|_| "{}".to_string());
                tx.execute(
                    "INSERT INTO knowledge_chunks (id, source_id, chunk_index, content, metadata_json, created_at, updated_at)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?6)",
                    params![cid, ks_row_id, idx as i64, ch.content, meta_json, now],
                )
                .map_err(|e| format!("Chunk insert failed: {e}"))?;
                chunk_ids_and_texts.push((cid, ch.content.clone()));
            }
            tx.execute(
                "UPDATE knowledge_sources SET title = ?1, content_hash = ?2, updated_at = ?3 WHERE id = ?4",
                params![src.title, src.content_hash, now, ks_row_id],
            )
            .map_err(|e| format!("Source update failed: {e}"))?;
            tx.commit().map_err(|e| format!("Chunk commit failed: {e}"))?;
        }
        report.chunks_created += chunk_ids_and_texts.len();

        // Embed in small batches of 4 (8GB RAM friendly)
        let mut embed_failed: Option<String> = None;
        for batch in chunk_ids_and_texts.chunks(4) {
            if paused_flag.load(Ordering::SeqCst) || cancel_flag.load(Ordering::SeqCst) {
                report.paused_or_cancelled = true;
                break;
            }
            let texts: Vec<String> = batch.iter().map(|(_, t)| t.clone()).collect();
            match fetch_ollama_embeddings_batch(ollama_url, embed_model, &texts).await {
                Ok(vecs) => {
                    if vecs.len() != batch.len() {
                        embed_failed = Some("Embedding count mismatch from Ollama".to_string());
                        break;
                    }
                    let dim = vecs[0].len();
                    if let Some(prev_dim) = report.detected_dimensions {
                        if prev_dim != dim {
                            embed_failed = Some(format!(
                                "Inconsistent embedding dimension: expected {prev_dim}, got {dim}"
                            ));
                            break;
                        }
                    } else {
                        report.detected_dimensions = Some(dim);
                    }

                    let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
                    let now = now_iso();
                    for ((cid, _), vec) in batch.iter().zip(vecs.iter()) {
                        if vec.len() != dim {
                            continue;
                        }
                        conn.execute(
                            "INSERT OR REPLACE INTO embeddings (id, chunk_id, model_name, model_version, dimensions, embedding_data, created_at)
                             VALUES (?1, ?2, ?3, 'ollama', ?4, ?5, ?6)",
                            params![
                                Uuid::new_v4().to_string(),
                                cid,
                                embed_model,
                                dim as i64,
                                pack_f32_le(vec),
                                now
                            ],
                        )
                        .map_err(|e| format!("Embedding store failed: {e}"))?;
                        report.embeddings_created += 1;
                    }
                }
                Err(err) => {
                    embed_failed = Some(err);
                    break;
                }
            }
        }

        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;
        if let Some(err) = embed_failed {
            report.failed_sources += 1;
            report.warning = Some(err.clone());
            let _ = conn.execute(
                "UPDATE knowledge_sources SET indexing_status = 'failed', updated_at = ?1 WHERE id = ?2",
                params![now_iso(), ks_row_id],
            );
            let _ = conn.execute(
                "UPDATE indexing_jobs SET status = 'failed', error_message = ?1, completed_at = ?2 WHERE id = ?3",
                params![err, now_iso(), job_id],
            );
        } else if !report.paused_or_cancelled {
            report.processed_sources += 1;
            let _ = conn.execute(
                "UPDATE knowledge_sources SET indexing_status = 'indexed', updated_at = ?1 WHERE id = ?2",
                params![now_iso(), ks_row_id],
            );
            let _ = conn.execute(
                "UPDATE indexing_jobs SET status = 'completed', completed_at = ?1 WHERE id = ?2",
                params![now_iso(), job_id],
            );
        } else {
            let _ = conn.execute(
                "UPDATE indexing_jobs SET status = 'paused', completed_at = ?1 WHERE id = ?2",
                params![now_iso(), job_id],
            );
            break;
        }
    }

    Ok(report)
}

/// Paged vector similarity search avoiding loading the entire knowledge base into RAM.
pub fn search_vectors_paged(
    conn: &Connection,
    model_name: &str,
    query_vec: &[f32],
    source_type_filter: Option<&str>,
    folder_filter: Option<&str>,
    tag_filter: Option<&str>,
    top_k: usize,
    min_score: f64,
) -> Result<Vec<VectorHit>, String> {
    let query_dim = query_vec.len() as i64;
    let page_size: i64 = 250;
    let mut offset: i64 = 0;
    let mut candidates: Vec<VectorHit> = Vec::new();

    loop {
        let mut stmt = conn
            .prepare(
                "SELECT kc.id, kc.source_id, ks.source_type, ks.source_id, ks.title, kc.content, kc.metadata_json, e.embedding_data
                 FROM embeddings e
                 JOIN knowledge_chunks kc ON kc.id = e.chunk_id
                 JOIN knowledge_sources ks ON ks.id = kc.source_id
                 WHERE e.model_name = ?1 AND e.dimensions = ?2
                 ORDER BY kc.id
                 LIMIT ?3 OFFSET ?4",
            )
            .map_err(|e| format!("Vector page scan prepare failed: {e}"))?;

        let rows: Vec<(String, String, String, String, String, String, String, Vec<u8>)> = stmt
            .query_map(params![model_name, query_dim, page_size, offset], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get(3)?,
                    r.get(4)?,
                    r.get(5)?,
                    r.get(6)?,
                    r.get(7)?,
                ))
            })
            .map_err(|e| format!("Vector page scan failed: {e}"))?
            .filter_map(Result::ok)
            .collect();

        if rows.is_empty() {
            break;
        }
        let fetched = rows.len() as i64;

        for (cid, src_row_id, stype, sid, title, content, meta_json, blob) in rows {
            if let Some(st) = source_type_filter.filter(|s| !s.is_empty()) {
                if stype != st {
                    continue;
                }
            }
            let meta: ChunkMetadata = serde_json::from_str(&meta_json).unwrap_or_default();
            if let Some(ff) = folder_filter.filter(|s| !s.is_empty()) {
                if meta.folder.as_deref().map(|f| !f.eq_ignore_ascii_case(ff)).unwrap_or(true) {
                    continue;
                }
            }
            if let Some(tf) = tag_filter.filter(|s| !s.is_empty()) {
                let clean = tf.trim_start_matches('#');
                if !meta.tags.iter().any(|t| t.eq_ignore_ascii_case(clean)) {
                    continue;
                }
            }

            let vec = unpack_f32_le(&blob);
            let sim = cosine_similarity(query_vec, &vec);
            if sim >= min_score {
                candidates.push(VectorHit {
                    chunk_id: cid,
                    source_row_id: src_row_id,
                    source_type: stype,
                    source_id: sid,
                    title,
                    content,
                    metadata: meta,
                    score: sim,
                });
            }
        }

        // Prune buffer periodically so memory remains bounded on large vaults
        if candidates.len() > top_k * 4 {
            candidates.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
            candidates.truncate(top_k * 2);
        }

        if fetched < page_size {
            break;
        }
        offset += page_size;
    }

    candidates.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));
    candidates.truncate(top_k);
    Ok(candidates)
}

pub fn get_indexing_status(
    conn: &Connection,
    embed_model: &str,
    paused: bool,
    running: bool,
) -> Result<IndexingStatusSummary, String> {
    let count_by_type = |t: &str| -> i64 {
        conn.query_row(
            "SELECT COUNT(*) FROM knowledge_sources WHERE source_type = ?1 AND indexing_status = 'indexed'",
            params![t],
            |r| r.get(0),
        )
        .unwrap_or(0)
    };
    let total_chunks: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_chunks", [], |r| r.get(0))
        .unwrap_or(0);
    let total_embeddings: i64 = conn
        .query_row("SELECT COUNT(*) FROM embeddings", [], |r| r.get(0))
        .unwrap_or(0);
    let pending_sources: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM knowledge_sources WHERE indexing_status IN ('pending', 'stale')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let failed_jobs: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM knowledge_sources WHERE indexing_status = 'failed'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let last_indexed_at: Option<String> = conn
        .query_row(
            "SELECT MAX(completed_at) FROM indexing_jobs WHERE status = 'completed'",
            [],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None)
        .flatten();
    let embedding_dimensions: Option<i64> = conn
        .query_row(
            "SELECT dimensions FROM embeddings WHERE model_name = ?1 LIMIT 1",
            params![embed_model],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None);
    let index_storage_bytes: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(LENGTH(embedding_data)), 0) FROM embeddings",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0)
        + conn
            .query_row(
                "SELECT COALESCE(SUM(LENGTH(content)), 0) FROM knowledge_chunks",
                [],
                |r| r.get(0),
            )
            .unwrap_or(0);

    Ok(IndexingStatusSummary {
        total_indexed_notes: count_by_type("note"),
        total_indexed_documents: count_by_type("pdf") + count_by_type("ocr"),
        total_indexed_recordings: count_by_type("voice"),
        total_chunks,
        total_embeddings,
        pending_sources,
        failed_jobs,
        last_indexed_at,
        embedding_model: embed_model.to_string(),
        embedding_dimensions,
        index_storage_bytes,
        paused,
        running,
    })
}

pub fn list_knowledge_sources(conn: &Connection) -> Result<Vec<KnowledgeSourceItem>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT ks.id, ks.source_type, ks.source_id, ks.title, ks.content_hash, ks.indexing_status,
                    (SELECT COUNT(*) FROM knowledge_chunks kc WHERE kc.source_id = ks.id) AS chunk_count,
                    ks.updated_at
             FROM knowledge_sources ks
             ORDER BY ks.updated_at DESC",
        )
        .map_err(|e| format!("Failed listing knowledge sources: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(KnowledgeSourceItem {
                id: r.get(0)?,
                source_type: r.get(1)?,
                source_id: r.get(2)?,
                title: r.get(3)?,
                content_hash: r.get(4)?,
                indexing_status: r.get(5)?,
                chunk_count: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })
        .map_err(|e| format!("knowledge_sources map error: {e}"))?;
    Ok(rows.filter_map(Result::ok).collect())
}
