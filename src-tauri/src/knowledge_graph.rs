use crate::notes_engine::now_iso;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet, VecDeque};
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KnowledgeEntityRecord {
    pub id: String,
    pub entity_type: String,
    pub ref_id: Option<String>,
    pub title: String,
    pub summary: String,
    pub is_archived: bool,
    pub deleted_at: Option<String>,
    pub degree: i64,
    pub incoming_count: i64,
    pub outgoing_count: i64,
    pub last_accessed_at: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KnowledgeRelationshipRecord {
    pub id: String,
    pub source_entity_id: String,
    pub source_title: String,
    pub target_entity_id: String,
    pub target_title: String,
    pub relationship_type: String,
    pub custom_label: Option<String>,
    pub is_bidirectional: bool,
    pub description: String,
    pub confidence: f64,
    pub origin: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GraphSubgraph {
    pub nodes: Vec<KnowledgeEntityRecord>,
    pub edges: Vec<KnowledgeRelationshipRecord>,
    pub total_entities_count: i64,
    pub total_relationships_count: i64,
    pub depth_used: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConceptRecord {
    pub id: String,
    pub name: String,
    pub category: String,
    pub definition: String,
    pub language: String,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub source_excerpt: Option<String>,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConnectionSuggestionRecord {
    pub id: String,
    pub suggestion_kind: String,
    pub source_entity_id: String,
    pub source_title: String,
    pub target_entity_id: String,
    pub target_title: String,
    pub suggested_rel_type: String,
    pub reason: String,
    pub evidence_excerpt: String,
    pub conflict_nuance: Option<String>,
    pub similarity_score: f64,
    pub status: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KnowledgeAuditRecord {
    pub id: String,
    pub action_type: String,
    pub target_type: String,
    pub target_id: String,
    pub details_json: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct KnowledgeExplorerSnapshot {
    pub matched_entities: Vec<KnowledgeEntityRecord>,
    pub matched_concepts: Vec<ConceptRecord>,
    pub recently_accessed: Vec<KnowledgeEntityRecord>,
    pub most_connected: Vec<KnowledgeEntityRecord>,
    pub isolated_notes: Vec<KnowledgeEntityRecord>,
    pub recent_relationships: Vec<KnowledgeRelationshipRecord>,
    pub recent_audit: Vec<KnowledgeAuditRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConceptMapRecord {
    pub id: String,
    pub title: String,
    pub map_type: String,
    pub description: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConceptMapNodeRecord {
    pub id: String,
    pub map_id: String,
    pub label: String,
    pub notes: String,
    pub group_label: Option<String>,
    pub color: String,
    pub x: f64,
    pub y: f64,
    pub linked_entity_id: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConceptMapEdgeRecord {
    pub id: String,
    pub map_id: String,
    pub source_node_id: String,
    pub target_node_id: String,
    pub label: String,
    pub direction: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ConceptMapDetail {
    pub map: ConceptMapRecord,
    pub nodes: Vec<ConceptMapNodeRecord>,
    pub edges: Vec<ConceptMapEdgeRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchProjectRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub hypothesis: String,
    pub status: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchQuestionRecord {
    pub id: String,
    pub project_id: String,
    pub question_text: String,
    pub status: String,
    pub answer_summary: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchSourceRecord {
    pub id: String,
    pub project_id: String,
    pub source_type: String,
    pub source_id: String,
    pub title: String,
    pub is_external: bool,
    pub url: Option<String>,
    pub publisher_domain: Option<String>,
    pub notes: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchFindingRecord {
    pub id: String,
    pub project_id: String,
    pub question_id: Option<String>,
    pub finding_type: String,
    pub content: String,
    pub source_ref_id: Option<String>,
    pub source_title: String,
    pub source_excerpt: String,
    pub is_verified: bool,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ResearchProjectDetail {
    pub project: ResearchProjectRecord,
    pub questions: Vec<ResearchQuestionRecord>,
    pub sources: Vec<ResearchSourceRecord>,
    pub findings: Vec<ResearchFindingRecord>,
}

// ================================ AUDIT & HELPERS ================================

pub fn record_audit(
    conn: &Connection,
    action_type: &str,
    target_type: &str,
    target_id: &str,
    details: serde_json::Value,
) {
    let _ = conn.execute(
        "INSERT INTO knowledge_audit_history (id, action_type, target_type, target_id, details_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            action_type,
            target_type,
            target_id,
            details.to_string(),
            now_iso()
        ],
    );
}

fn validate_rel_type(raw: &str) -> Result<String, String> {
    let s = raw.trim().to_lowercase();
    match s.as_str() {
        "related_to" | "references" | "depends_on" | "explains" | "contradicts" | "part_of"
        | "example_of" | "prerequisite_of" | "supports" | "custom" => Ok(s),
        _ => Err(format!("Unsupported relationship_type '{raw}'")),
    }
}

fn compute_pair_key(
    src: &str,
    tgt: &str,
    rel_type: &str,
    custom_label: Option<&str>,
    is_bidirectional: bool,
) -> String {
    let lbl = custom_label.unwrap_or("").trim().to_lowercase();
    if is_bidirectional {
        if src <= tgt {
            format!("bi:{src}:{tgt}:{rel_type}:{lbl}")
        } else {
            format!("bi:{tgt}:{src}:{rel_type}:{lbl}")
        }
    } else {
        format!("dir:{src}->{tgt}:{rel_type}:{lbl}")
    }
}

fn upsert_native_entity(
    conn: &Connection,
    entity_type: &str,
    ref_id: &str,
    title: &str,
    summary: &str,
    is_archived: bool,
    deleted_at: Option<&str>,
) -> Result<String, String> {
    let existing_id: Option<String> = conn
        .query_row(
            "SELECT id FROM knowledge_entities WHERE entity_type = ?1 AND ref_id = ?2",
            params![entity_type, ref_id],
            |r| r.get(0),
        )
        .optional()
        .unwrap_or(None);

    let now = now_iso();
    if let Some(id) = existing_id {
        conn.execute(
            "UPDATE knowledge_entities SET title = ?1, summary = ?2, is_archived = ?3, deleted_at = ?4, updated_at = ?5 WHERE id = ?6",
            params![title, summary, if is_archived { 1 } else { 0 }, deleted_at, now, id],
        )
        .map_err(|e| e.to_string())?;
        Ok(id)
    } else {
        let id = Uuid::new_v4().to_string();
        conn.execute(
            "INSERT INTO knowledge_entities
             (id, entity_type, ref_id, title, summary, metadata_json, is_archived, deleted_at, last_accessed_at, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, '{}', ?6, ?7, ?8, ?8, ?8)",
            params![id, entity_type, ref_id, title, summary, if is_archived { 1 } else { 0 }, deleted_at, now],
        )
        .map_err(|e| e.to_string())?;
        Ok(id)
    }
}

// ================================ WORKSPACE SYNC ================================

/// Idempotently mirrors Phase 0-5 records + explicit [[wiki-links]] into the Knowledge Graph
/// without touching original notes or fabricating relationships.
pub fn sync_entities_from_workspace(conn: &Connection) -> Result<usize, String> {
    let mut synced = 0usize;
    let mut note_to_entity: HashMap<String, String> = HashMap::new();

    // 1. Notes
    {
        let mut stmt = conn
            .prepare("SELECT id, title, SUBSTR(content, 1, 240), is_archived, deleted_at FROM notes LIMIT 500")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String, bool, Option<String>)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? != 0,
                    r.get(4)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (nid, title, summ, arch, del) in rows {
            let eid = upsert_native_entity(conn, "note", &nid, &title, &summ, arch, del.as_deref())?;
            note_to_entity.insert(nid, eid);
            synced += 1;
        }
    }

    // 2. Documents (PDF / OCR)
    {
        let mut stmt = conn
            .prepare("SELECT id, title, document_type FROM documents LIMIT 300")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (did, title, dtype) in rows {
            let _ = upsert_native_entity(conn, "document", &did, &title, &format!("Document ({dtype})"), false, None)?;
            synced += 1;
        }
    }

    // 3. Subjects & Topics (Phase 5)
    {
        let mut stmt = conn
            .prepare("SELECT id, name, exam_template FROM subjects LIMIT 200")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (sid, name, tpl) in rows {
            let _ = upsert_native_entity(conn, "subject", &sid, &name, &format!("Syllabus Subject ({tpl})"), false, None)?;
            synced += 1;
        }
    }
    {
        let mut stmt = conn
            .prepare("SELECT id, title, level_type FROM syllabus_nodes WHERE level_type IN ('chapter','topic') LIMIT 300")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (nid, title, lvl) in rows {
            let _ = upsert_native_entity(conn, "topic", &nid, &title, &format!("Syllabus {lvl}"), false, None)?;
            synced += 1;
        }
    }

    // 4. Approved Non-Draft Flashcards
    {
        let mut stmt = conn
            .prepare("SELECT id, front, back, is_archived, deleted_at FROM flashcards WHERE is_draft = 0 LIMIT 400")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String, bool, Option<String>)> = stmt
            .query_map([], |r| {
                Ok((
                    r.get(0)?,
                    r.get(1)?,
                    r.get(2)?,
                    r.get::<_, i64>(3)? != 0,
                    r.get(4)?,
                ))
            })
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (cid, front, back, arch, del) in rows {
            let short_t: String = front.chars().take(80).collect();
            let _ = upsert_native_entity(conn, "flashcard", &cid, &short_t, &back, arch, del.as_deref())?;
            synced += 1;
        }
    }

    // 5. External Research Imports (flagged separately as research_source) & Research Projects
    {
        let mut stmt = conn
            .prepare("SELECT id, title, url, publisher_domain FROM external_knowledge_imports LIMIT 200")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (eid, title, url, dom) in rows {
            let _ = upsert_native_entity(conn, "research_source", &eid, &title, &format!("{dom} — {url}"), false, None)?;
            synced += 1;
        }
    }
    {
        let mut stmt = conn
            .prepare("SELECT id, title, description, status FROM research_projects LIMIT 200")
            .map_err(|e| e.to_string())?;
        let rows: Vec<(String, String, String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (pid, title, desc, st) in rows {
            let _ = upsert_native_entity(conn, "project", &pid, &title, &desc, st == "archived", None)?;
            synced += 1;
        }
    }

    // 6. Sync real existing [[wiki-links]] as 'references' edges (never fabricates)
    {
        let mut stmt = conn
            .prepare("SELECT source_note_id, target_note_id FROM note_links WHERE target_note_id IS NOT NULL")
            .map_err(|e| e.to_string())?;
        let links: Vec<(String, String)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        for (s_nid, t_nid) in links {
            if let (Some(se), Some(te)) = (note_to_entity.get(&s_nid), note_to_entity.get(&t_nid)) {
                if se != te {
                    let pair = compute_pair_key(se, te, "references", None, false);
                    let now = now_iso();
                    let _ = conn.execute(
                        "INSERT OR IGNORE INTO knowledge_relationships
                         (id, source_entity_id, target_entity_id, relationship_type, custom_label, is_bidirectional, description, confidence, origin, pair_key, created_at, updated_at)
                         VALUES (?1, ?2, ?3, 'references', NULL, 0, 'Synced from [[wiki-link]]', 1.0, 'wiki_link', ?4, ?5, ?5)",
                        params![Uuid::new_v4().to_string(), se, te, pair, now],
                    );
                }
            }
        }
    }

    Ok(synced)
}

// ================================ ENTITIES & RELATIONSHIPS ================================

pub fn get_entity_by_id(conn: &Connection, entity_id: &str) -> Result<KnowledgeEntityRecord, String> {
    conn.query_row(
        "SELECT ke.id, ke.entity_type, ke.ref_id, ke.title, ke.summary, ke.is_archived, ke.deleted_at,
                (SELECT COUNT(*) FROM knowledge_relationships r WHERE r.source_entity_id = ke.id OR r.target_entity_id = ke.id) AS deg,
                (SELECT COUNT(*) FROM knowledge_relationships r WHERE r.target_entity_id = ke.id OR (r.source_entity_id = ke.id AND r.is_bidirectional = 1)) AS inc,
                (SELECT COUNT(*) FROM knowledge_relationships r WHERE r.source_entity_id = ke.id OR (r.target_entity_id = ke.id AND r.is_bidirectional = 1)) AS outc,
                ke.last_accessed_at, ke.created_at, ke.updated_at
         FROM knowledge_entities ke WHERE ke.id = ?1",
        params![entity_id.trim()],
        |r| {
            Ok(KnowledgeEntityRecord {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                ref_id: r.get(2)?,
                title: r.get(3)?,
                summary: r.get(4)?,
                is_archived: r.get::<_, i64>(5)? != 0,
                deleted_at: r.get(6)?,
                degree: r.get(7)?,
                incoming_count: r.get(8)?,
                outgoing_count: r.get(9)?,
                last_accessed_at: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        },
    )
    .map_err(|e| format!("Knowledge entity not found: {e}"))
}

pub fn touch_entity_accessed(conn: &Connection, entity_id: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE knowledge_entities SET last_accessed_at = ?1 WHERE id = ?2",
        params![now_iso(), entity_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn create_relationship(
    conn: &Connection,
    source_entity_id: &str,
    target_entity_id: &str,
    relationship_type: &str,
    custom_label: Option<&str>,
    is_bidirectional: bool,
    description: &str,
    origin: &str,
) -> Result<KnowledgeRelationshipRecord, String> {
    let src = source_entity_id.trim();
    let tgt = target_entity_id.trim();
    if src.is_empty() || tgt.is_empty() || src == tgt {
        return Err("Source and target entities must be distinct non-empty IDs".to_string());
    }
    // Validate both entities exist and are active
    let src_ent = get_entity_by_id(conn, src)?;
    let tgt_ent = get_entity_by_id(conn, tgt)?;
    if src_ent.deleted_at.is_some() || tgt_ent.deleted_at.is_some() {
        return Err("Cannot link deleted entities".to_string());
    }

    let rtype = validate_rel_type(relationship_type)?;
    let clean_label = custom_label.map(str::trim).filter(|s| !s.is_empty());
    let pair = compute_pair_key(src, tgt, &rtype, clean_label, is_bidirectional);
    let dup: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM knowledge_relationships WHERE pair_key = ?1",
            params![pair],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if dup > 0 {
        return Err("DUPLICATE_RELATIONSHIP: This relationship already exists in the Knowledge Graph.".to_string());
    }

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let valid_origin = if matches!(origin, "manual" | "wiki_link" | "ai_approved") {
        origin
    } else {
        "manual"
    };

    conn.execute(
        "INSERT INTO knowledge_relationships
         (id, source_entity_id, target_entity_id, relationship_type, custom_label, is_bidirectional, description, confidence, origin, pair_key, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 1.0, ?8, ?9, ?10, ?10)",
        params![
            id,
            src,
            tgt,
            rtype,
            clean_label,
            if is_bidirectional { 1 } else { 0 },
            description.trim(),
            valid_origin,
            pair,
            now
        ],
    )
    .map_err(|e| format!("Failed creating relationship: {e}"))?;

    record_audit(
        conn,
        "create_relationship",
        "knowledge_relationship",
        &id,
        serde_json::json!({ "source": src, "target": tgt, "type": rtype, "origin": valid_origin }),
    );

    get_relationship_by_id(conn, &id)
}

pub fn get_relationship_by_id(conn: &Connection, rel_id: &str) -> Result<KnowledgeRelationshipRecord, String> {
    conn.query_row(
        "SELECT r.id, r.source_entity_id, s.title, r.target_entity_id, t.title,
                r.relationship_type, r.custom_label, r.is_bidirectional, r.description, r.confidence, r.origin, r.created_at, r.updated_at
         FROM knowledge_relationships r
         JOIN knowledge_entities s ON s.id = r.source_entity_id
         JOIN knowledge_entities t ON t.id = r.target_entity_id
         WHERE r.id = ?1",
        params![rel_id.trim()],
        |r| {
            Ok(KnowledgeRelationshipRecord {
                id: r.get(0)?,
                source_entity_id: r.get(1)?,
                source_title: r.get(2)?,
                target_entity_id: r.get(3)?,
                target_title: r.get(4)?,
                relationship_type: r.get(5)?,
                custom_label: r.get(6)?,
                is_bidirectional: r.get::<_, i64>(7)? != 0,
                description: r.get(8)?,
                confidence: r.get(9)?,
                origin: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        },
    )
    .map_err(|e| format!("Relationship not found: {e}"))
}

pub fn update_relationship(
    conn: &Connection,
    rel_id: &str,
    relationship_type: &str,
    custom_label: Option<&str>,
    is_bidirectional: bool,
    description: &str,
) -> Result<KnowledgeRelationshipRecord, String> {
    let existing = get_relationship_by_id(conn, rel_id)?;
    let rtype = validate_rel_type(relationship_type)?;
    let clean_label = custom_label.map(str::trim).filter(|s| !s.is_empty());
    let new_pair = compute_pair_key(
        &existing.source_entity_id,
        &existing.target_entity_id,
        &rtype,
        clean_label,
        is_bidirectional,
    );
    conn.execute(
        "UPDATE knowledge_relationships
         SET relationship_type = ?1, custom_label = ?2, is_bidirectional = ?3, description = ?4, pair_key = ?5, updated_at = ?6
         WHERE id = ?7",
        params![
            rtype,
            clean_label,
            if is_bidirectional { 1 } else { 0 },
            description.trim(),
            new_pair,
            now_iso(),
            existing.id
        ],
    )
    .map_err(|e| format!("Failed updating relationship: {e}"))?;
    record_audit(
        conn,
        "update_relationship",
        "knowledge_relationship",
        &existing.id,
        serde_json::json!({ "type": rtype, "bidirectional": is_bidirectional }),
    );
    get_relationship_by_id(conn, &existing.id)
}

pub fn delete_relationship(conn: &Connection, rel_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Removing a knowledge relationship requires confirmation".to_string());
    }
    conn.execute("DELETE FROM knowledge_relationships WHERE id = ?1", params![rel_id.trim()])
        .map_err(|e| e.to_string())?;
    record_audit(
        conn,
        "delete_relationship",
        "knowledge_relationship",
        rel_id.trim(),
        serde_json::json!({}),
    );
    Ok(())
}

// ================================ NEIGHBORHOOD GRAPH TRAVERSAL ================================

/// Loads only a bounded BFS neighborhood around `center_entity_id` (or top connected anchors),
/// protecting 8GB RAM systems from loading the entire vault at once.
pub fn get_graph_neighborhood(
    conn: &Connection,
    center_entity_id: Option<&str>,
    depth: usize,
    entity_types_filter: &[String],
    rel_types_filter: &[String],
    include_archived: bool,
    max_nodes: usize,
) -> Result<GraphSubgraph, String> {
    let bounded_depth = depth.clamp(1, 3);
    let cap = max_nodes.clamp(10, 120);

    let total_entities_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM knowledge_entities WHERE deleted_at IS NULL",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let total_relationships_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM knowledge_relationships", [], |r| r.get(0))
        .unwrap_or(0);

    let allowed_etypes: HashSet<String> = entity_types_filter
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    let allowed_rtypes: HashSet<String> = rel_types_filter
        .iter()
        .map(|s| s.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();

    let mut visited: HashSet<String> = HashSet::new();
    let mut queue: VecDeque<(String, usize)> = VecDeque::new();

    if let Some(cid) = center_entity_id.map(str::trim).filter(|s| !s.is_empty()) {
        if get_entity_by_id(conn, cid).is_ok() {
            visited.insert(cid.to_string());
            queue.push_back((cid.to_string(), 0));
        }
    } else {
        // Pick up to 12 most-connected or most-recent entities as initial progressive seed
        let mut stmt = conn
            .prepare(
                "SELECT ke.id FROM knowledge_entities ke
                 WHERE ke.deleted_at IS NULL AND (?1 = 1 OR ke.is_archived = 0)
                 ORDER BY (SELECT COUNT(*) FROM knowledge_relationships r WHERE r.source_entity_id = ke.id OR r.target_entity_id = ke.id) DESC, ke.updated_at DESC
                 LIMIT 12",
            )
            .map_err(|e| e.to_string())?;
        for eid in stmt
            .query_map(params![if include_archived { 1 } else { 0 }], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
        {
            visited.insert(eid.clone());
            queue.push_back((eid, 0));
        }
    }

    let mut collected_edges: Vec<KnowledgeRelationshipRecord> = Vec::new();
    let mut seen_edge_ids: HashSet<String> = HashSet::new();

    while let Some((curr_id, d)) = queue.pop_front() {
        if d >= bounded_depth || visited.len() >= cap {
            continue;
        }
        let mut stmt = conn
            .prepare(
                "SELECT r.id, r.source_entity_id, s.title, r.target_entity_id, t.title,
                        r.relationship_type, r.custom_label, r.is_bidirectional, r.description, r.confidence, r.origin, r.created_at, r.updated_at
                 FROM knowledge_relationships r
                 JOIN knowledge_entities s ON s.id = r.source_entity_id
                 JOIN knowledge_entities t ON t.id = r.target_entity_id
                 WHERE (r.source_entity_id = ?1 OR r.target_entity_id = ?1)
                   AND s.deleted_at IS NULL AND t.deleted_at IS NULL
                 LIMIT 40",
            )
            .map_err(|e| e.to_string())?;

        let rels: Vec<KnowledgeRelationshipRecord> = stmt
            .query_map(params![curr_id], |r| {
                Ok(KnowledgeRelationshipRecord {
                    id: r.get(0)?,
                    source_entity_id: r.get(1)?,
                    source_title: r.get(2)?,
                    target_entity_id: r.get(3)?,
                    target_title: r.get(4)?,
                    relationship_type: r.get(5)?,
                    custom_label: r.get(6)?,
                    is_bidirectional: r.get::<_, i64>(7)? != 0,
                    description: r.get(8)?,
                    confidence: r.get(9)?,
                    origin: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            })
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();

        for rel in rels {
            if !allowed_rtypes.is_empty() && !allowed_rtypes.contains(&rel.relationship_type) {
                continue;
            }
            let neighbor = if rel.source_entity_id == curr_id {
                rel.target_entity_id.clone()
            } else {
                rel.source_entity_id.clone()
            };
            if visited.len() < cap && !visited.contains(&neighbor) {
                visited.insert(neighbor.clone());
                queue.push_back((neighbor, d + 1));
            }
            if visited.contains(&rel.source_entity_id)
                && visited.contains(&rel.target_entity_id)
                && seen_edge_ids.insert(rel.id.clone())
            {
                collected_edges.push(rel);
            }
        }
    }

    let mut nodes = Vec::new();
    for eid in &visited {
        if let Ok(ent) = get_entity_by_id(conn, eid) {
            if ent.deleted_at.is_some() || (!include_archived && ent.is_archived) {
                continue;
            }
            if !allowed_etypes.is_empty() && !allowed_etypes.contains(&ent.entity_type) {
                continue;
            }
            nodes.push(ent);
        }
    }
    let valid_ids: HashSet<String> = nodes.iter().map(|n| n.id.clone()).collect();
    let edges: Vec<KnowledgeRelationshipRecord> = collected_edges
        .into_iter()
        .filter(|e| valid_ids.contains(&e.source_entity_id) && valid_ids.contains(&e.target_entity_id))
        .collect();

    Ok(GraphSubgraph {
        nodes,
        edges,
        total_entities_count,
        total_relationships_count,
        depth_used: bounded_depth,
    })
}

// ================================ KNOWLEDGE EXPLORER & CONCEPTS ================================

pub fn list_concepts(
    conn: &Connection,
    status_filter: Option<&str>,
    query: Option<&str>,
    limit: usize,
) -> Result<Vec<ConceptRecord>, String> {
    let st = status_filter.map(str::trim).filter(|s| !s.is_empty());
    let q = query.map(str::trim).unwrap_or("");
    let lim = limit.clamp(1, 120) as i64;

    if !q.is_empty() {
        let fts_q = format!("\"{}\"*", q.replace('"', "\"\""));
        let mut stmt = conn
            .prepare(
                "SELECT c.id, c.name, c.category, c.definition, c.language, c.source_type, c.source_id, c.source_excerpt, c.status, c.created_at, c.updated_at
                 FROM concepts c
                 JOIN concepts_fts f ON f.concept_id = c.id
                 WHERE concepts_fts MATCH ?1 AND (?2 IS NULL OR c.status = ?2)
                 ORDER BY c.updated_at DESC LIMIT ?3",
            )
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map(params![fts_q, st, lim], |r| {
                Ok(ConceptRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    definition: r.get(3)?,
                    language: r.get(4)?,
                    source_type: r.get(5)?,
                    source_id: r.get(6)?,
                    source_excerpt: r.get(7)?,
                    status: r.get(8)?,
                    created_at: r.get(9)?,
                    updated_at: r.get(10)?,
                })
            })
            .map_err(|e| e.to_string())?;
        return Ok(rows.filter_map(Result::ok).collect());
    }

    let mut stmt = conn
        .prepare(
            "SELECT id, name, category, definition, language, source_type, source_id, source_excerpt, status, created_at, updated_at
             FROM concepts WHERE (?1 IS NULL OR status = ?1)
             ORDER BY updated_at DESC LIMIT ?2",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![st, lim], |r| {
            Ok(ConceptRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                definition: r.get(3)?,
                language: r.get(4)?,
                source_type: r.get(5)?,
                source_id: r.get(6)?,
                source_excerpt: r.get(7)?,
                status: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn update_and_review_concept(
    conn: &Connection,
    concept_id: &str,
    name: Option<&str>,
    definition: Option<&str>,
    category: Option<&str>,
    decision: &str, // "approved" | "rejected" | "pending"
) -> Result<ConceptRecord, String> {
    let cid = concept_id.trim();
    let cur = conn
        .query_row(
            "SELECT id, name, category, definition, language, source_type, source_id, source_excerpt, status, created_at, updated_at FROM concepts WHERE id = ?1",
            params![cid],
            |r| {
                Ok(ConceptRecord {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category: r.get(2)?,
                    definition: r.get(3)?,
                    language: r.get(4)?,
                    source_type: r.get(5)?,
                    source_id: r.get(6)?,
                    source_excerpt: r.get(7)?,
                    status: r.get(8)?,
                    created_at: r.get(9)?,
                    updated_at: r.get(10)?,
                })
            },
        )
        .map_err(|e| format!("Concept not found: {e}"))?;

    let st = match decision.trim().to_lowercase().as_str() {
        "approved" | "rejected" | "pending" => decision.trim().to_lowercase(),
        _ => return Err("Decision must be approved, rejected, or pending".to_string()),
    };
    let next_name = name.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&cur.name);
    let next_def = definition.map(str::trim).unwrap_or(&cur.definition);
    let next_cat = category.map(str::trim).filter(|s| !s.is_empty()).unwrap_or(&cur.category);
    let norm = next_name.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase();
    let now = now_iso();

    conn.execute(
        "UPDATE concepts SET name = ?1, normalized_name = ?2, category = ?3, definition = ?4, status = ?5, updated_at = ?6 WHERE id = ?7",
        params![next_name, norm, next_cat, next_def, st, now, cid],
    )
    .map_err(|e| e.to_string())?;

    if st == "approved" {
        let concept_ent_id = upsert_native_entity(conn, "concept", cid, next_name, next_def, false, None)?;
        if let (Some(st_type), Some(st_id)) = (cur.source_type.as_deref(), cur.source_id.as_deref()) {
            let mapped_type = if st_type == "ocr" { "pdf" } else { st_type };
            let lookup_type = if mapped_type == "pdf" { "document" } else { mapped_type };
            if let Ok(src_ent_id) = conn.query_row(
                "SELECT id FROM knowledge_entities WHERE entity_type = ?1 AND ref_id = ?2",
                params![lookup_type, st_id],
                |r| r.get::<_, String>(0),
            ) {
                let _ = conn.execute(
                    "INSERT OR IGNORE INTO entity_concepts (id, entity_id, concept_id, evidence_excerpt, created_at)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        Uuid::new_v4().to_string(),
                        src_ent_id,
                        cid,
                        cur.source_excerpt.as_deref().unwrap_or(""),
                        now
                    ],
                );
                let _ = create_relationship(
                    conn,
                    &src_ent_id,
                    &concept_ent_id,
                    "explains",
                    None,
                    false,
                    "Source explains approved concept",
                    "ai_approved",
                );
            }
        }
        record_audit(
            conn,
            "approve_concept",
            "concept",
            cid,
            serde_json::json!({ "name": next_name }),
        );
    }

    conn.query_row(
        "SELECT id, name, category, definition, language, source_type, source_id, source_excerpt, status, created_at, updated_at FROM concepts WHERE id = ?1",
        params![cid],
        |r| {
            Ok(ConceptRecord {
                id: r.get(0)?,
                name: r.get(1)?,
                category: r.get(2)?,
                definition: r.get(3)?,
                language: r.get(4)?,
                source_type: r.get(5)?,
                source_id: r.get(6)?,
                source_excerpt: r.get(7)?,
                status: r.get(8)?,
                created_at: r.get(9)?,
                updated_at: r.get(10)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn explore_knowledge(
    conn: &Connection,
    query: Option<&str>,
    limit: usize,
) -> Result<KnowledgeExplorerSnapshot, String> {
    let lim = limit.clamp(5, 80) as i64;
    let q = query.map(str::trim).unwrap_or("");

    let matched_entities: Vec<KnowledgeEntityRecord> = if !q.is_empty() {
        let fts_q = format!("\"{}\"*", q.replace('"', "\"\""));
        let mut stmt = conn
            .prepare(
                "SELECT ke.id FROM knowledge_entities ke
                 JOIN entities_fts f ON f.entity_id = ke.id
                 WHERE entities_fts MATCH ?1 AND ke.deleted_at IS NULL
                 LIMIT ?2",
            )
            .map_err(|e| e.to_string())?;
        let ids: Vec<String> = stmt
            .query_map(params![fts_q, lim], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        ids.into_iter()
            .filter_map(|id| get_entity_by_id(conn, &id).ok())
            .collect()
    } else {
        Vec::new()
    };

    let matched_concepts = list_concepts(conn, Some("approved"), if q.is_empty() { None } else { Some(q) }, 25)?;

    let mut recent_stmt = conn
        .prepare("SELECT id FROM knowledge_entities WHERE deleted_at IS NULL AND is_archived = 0 ORDER BY last_accessed_at DESC LIMIT 12")
        .map_err(|e| e.to_string())?;
    let recently_accessed: Vec<KnowledgeEntityRecord> = recent_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|id| get_entity_by_id(conn, &id).ok())
        .collect();

    let mut conn_stmt = conn
        .prepare(
            "SELECT ke.id FROM knowledge_entities ke
             WHERE ke.deleted_at IS NULL AND ke.is_archived = 0
             ORDER BY (SELECT COUNT(*) FROM knowledge_relationships r WHERE r.source_entity_id = ke.id OR r.target_entity_id = ke.id) DESC
             LIMIT 12",
        )
        .map_err(|e| e.to_string())?;
    let most_connected: Vec<KnowledgeEntityRecord> = conn_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|id| get_entity_by_id(conn, &id).ok())
        .collect();

    let mut iso_stmt = conn
        .prepare(
            "SELECT ke.id FROM knowledge_entities ke
             WHERE ke.entity_type = 'note' AND ke.deleted_at IS NULL AND ke.is_archived = 0
               AND NOT EXISTS (SELECT 1 FROM knowledge_relationships r WHERE r.source_entity_id = ke.id OR r.target_entity_id = ke.id)
             ORDER BY ke.updated_at DESC LIMIT 20",
        )
        .map_err(|e| e.to_string())?;
    let isolated_notes: Vec<KnowledgeEntityRecord> = iso_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|id| get_entity_by_id(conn, &id).ok())
        .collect();

    let mut rel_stmt = conn
        .prepare("SELECT id FROM knowledge_relationships ORDER BY created_at DESC LIMIT 15")
        .map_err(|e| e.to_string())?;
    let recent_relationships: Vec<KnowledgeRelationshipRecord> = rel_stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|id| get_relationship_by_id(conn, &id).ok())
        .collect();

    let mut aud_stmt = conn
        .prepare("SELECT id, action_type, target_type, target_id, details_json, created_at FROM knowledge_audit_history ORDER BY created_at DESC LIMIT 15")
        .map_err(|e| e.to_string())?;
    let recent_audit: Vec<KnowledgeAuditRecord> = aud_stmt
        .query_map([], |r| {
            Ok(KnowledgeAuditRecord {
                id: r.get(0)?,
                action_type: r.get(1)?,
                target_type: r.get(2)?,
                target_id: r.get(3)?,
                details_json: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(KnowledgeExplorerSnapshot {
        matched_entities,
        matched_concepts,
        recently_accessed,
        most_connected,
        isolated_notes,
        recent_relationships,
        recent_audit,
    })
}

// ================================ VISUAL CONCEPT MAP BUILDER ================================

pub fn list_concept_maps(conn: &Connection) -> Result<Vec<ConceptMapRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, title, map_type, description, created_at, updated_at FROM concept_maps ORDER BY updated_at DESC LIMIT 50")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ConceptMapRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                map_type: r.get(2)?,
                description: r.get(3)?,
                created_at: r.get(4)?,
                updated_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_concept_map(
    conn: &Connection,
    title: &str,
    map_type: &str,
    description: &str,
) -> Result<ConceptMapDetail, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Concept map title cannot be empty".to_string());
    }
    let mt = match map_type.trim() {
        "mind_map" | "flow_diagram" | "concept_map" | "process_map" | "revision_map" => {
            map_type.trim()
        }
        _ => "concept_map",
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO concept_maps (id, title, map_type, description, created_at, updated_at) VALUES (?1, ?2, ?3, ?4, ?5, ?5)",
        params![id, clean, mt, description.trim(), now],
    )
    .map_err(|e| e.to_string())?;
    get_concept_map_detail(conn, &id)
}

pub fn get_concept_map_detail(conn: &Connection, map_id: &str) -> Result<ConceptMapDetail, String> {
    let map = conn
        .query_row(
            "SELECT id, title, map_type, description, created_at, updated_at FROM concept_maps WHERE id = ?1",
            params![map_id.trim()],
            |r| {
                Ok(ConceptMapRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    map_type: r.get(2)?,
                    description: r.get(3)?,
                    created_at: r.get(4)?,
                    updated_at: r.get(5)?,
                })
            },
        )
        .map_err(|e| format!("Concept map not found: {e}"))?;

    let mut n_stmt = conn
        .prepare("SELECT id, map_id, label, notes, group_label, color, x, y, linked_entity_id FROM concept_map_nodes WHERE map_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let nodes = n_stmt
        .query_map(params![map.id], |r| {
            Ok(ConceptMapNodeRecord {
                id: r.get(0)?,
                map_id: r.get(1)?,
                label: r.get(2)?,
                notes: r.get(3)?,
                group_label: r.get(4)?,
                color: r.get(5)?,
                x: r.get(6)?,
                y: r.get(7)?,
                linked_entity_id: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut e_stmt = conn
        .prepare("SELECT id, map_id, source_node_id, target_node_id, label, direction FROM concept_map_edges WHERE map_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let edges = e_stmt
        .query_map(params![map.id], |r| {
            Ok(ConceptMapEdgeRecord {
                id: r.get(0)?,
                map_id: r.get(1)?,
                source_node_id: r.get(2)?,
                target_node_id: r.get(3)?,
                label: r.get(4)?,
                direction: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(ConceptMapDetail { map, nodes, edges })
}

pub fn upsert_concept_map_node(
    conn: &Connection,
    map_id: &str,
    node_id: Option<&str>,
    label: &str,
    notes: &str,
    group_label: Option<&str>,
    color: &str,
    x: f64,
    y: f64,
    linked_entity_id: Option<&str>,
) -> Result<ConceptMapDetail, String> {
    let now = now_iso();
    if let Some(nid) = node_id.map(str::trim).filter(|s| !s.is_empty()) {
        conn.execute(
            "UPDATE concept_map_nodes SET label = ?1, notes = ?2, group_label = ?3, color = ?4, x = ?5, y = ?6, linked_entity_id = ?7, updated_at = ?8 WHERE id = ?9",
            params![label.trim(), notes, group_label, color.trim(), x, y, linked_entity_id, now, nid],
        )
        .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "INSERT INTO concept_map_nodes (id, map_id, label, notes, group_label, color, x, y, linked_entity_id, created_at, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
            params![
                Uuid::new_v4().to_string(),
                map_id.trim(),
                label.trim(),
                notes,
                group_label,
                color.trim(),
                x,
                y,
                linked_entity_id,
                now
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    let _ = conn.execute("UPDATE concept_maps SET updated_at = ?1 WHERE id = ?2", params![now, map_id.trim()]);
    get_concept_map_detail(conn, map_id)
}

pub fn delete_concept_map_node(conn: &Connection, map_id: &str, node_id: &str) -> Result<ConceptMapDetail, String> {
    conn.execute("DELETE FROM concept_map_nodes WHERE id = ?1", params![node_id.trim()])
        .map_err(|e| e.to_string())?;
    get_concept_map_detail(conn, map_id)
}

pub fn create_concept_map_edge(
    conn: &Connection,
    map_id: &str,
    source_node_id: &str,
    target_node_id: &str,
    label: &str,
    direction: &str,
) -> Result<ConceptMapDetail, String> {
    if source_node_id.trim() == target_node_id.trim() {
        return Err("Cannot connect a concept map node to itself".to_string());
    }
    let dir = match direction.trim() {
        "forward" | "backward" | "bidirectional" => direction.trim(),
        _ => "forward",
    };
    conn.execute(
        "INSERT INTO concept_map_edges (id, map_id, source_node_id, target_node_id, label, direction, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            Uuid::new_v4().to_string(),
            map_id.trim(),
            source_node_id.trim(),
            target_node_id.trim(),
            label.trim(),
            dir,
            now_iso()
        ],
    )
    .map_err(|e| e.to_string())?;
    get_concept_map_detail(conn, map_id)
}

pub fn delete_concept_map_edge(conn: &Connection, map_id: &str, edge_id: &str) -> Result<ConceptMapDetail, String> {
    conn.execute("DELETE FROM concept_map_edges WHERE id = ?1", params![edge_id.trim()])
        .map_err(|e| e.to_string())?;
    get_concept_map_detail(conn, map_id)
}

// ================================ RESEARCH WORKSPACE ================================

pub fn list_research_projects(conn: &Connection) -> Result<Vec<ResearchProjectRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, title, description, hypothesis, status, created_at, updated_at FROM research_projects ORDER BY updated_at DESC LIMIT 40")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ResearchProjectRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                hypothesis: r.get(3)?,
                status: r.get(4)?,
                created_at: r.get(5)?,
                updated_at: r.get(6)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_research_project(
    conn: &Connection,
    title: &str,
    description: &str,
    hypothesis: &str,
) -> Result<ResearchProjectDetail, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Research project title cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO research_projects (id, title, description, hypothesis, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, 'active', ?5, ?5)",
        params![id, clean, description.trim(), hypothesis.trim(), now],
    )
    .map_err(|e| e.to_string())?;
    let _ = upsert_native_entity(conn, "project", &id, clean, description.trim(), false, None);
    get_research_project_detail(conn, &id)
}

pub fn get_research_project_detail(conn: &Connection, project_id: &str) -> Result<ResearchProjectDetail, String> {
    let project = conn
        .query_row(
            "SELECT id, title, description, hypothesis, status, created_at, updated_at FROM research_projects WHERE id = ?1",
            params![project_id.trim()],
            |r| {
                Ok(ResearchProjectRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    hypothesis: r.get(3)?,
                    status: r.get(4)?,
                    created_at: r.get(5)?,
                    updated_at: r.get(6)?,
                })
            },
        )
        .map_err(|e| format!("Research project not found: {e}"))?;

    let mut q_stmt = conn
        .prepare("SELECT id, project_id, question_text, status, answer_summary, created_at FROM research_questions WHERE project_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let questions = q_stmt
        .query_map(params![project.id], |r| {
            Ok(ResearchQuestionRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                question_text: r.get(2)?,
                status: r.get(3)?,
                answer_summary: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut s_stmt = conn
        .prepare("SELECT id, project_id, source_type, source_id, title, is_external, url, publisher_domain, notes, created_at FROM research_sources WHERE project_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let sources = s_stmt
        .query_map(params![project.id], |r| {
            Ok(ResearchSourceRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                source_type: r.get(2)?,
                source_id: r.get(3)?,
                title: r.get(4)?,
                is_external: r.get::<_, i64>(5)? != 0,
                url: r.get(6)?,
                publisher_domain: r.get(7)?,
                notes: r.get(8)?,
                created_at: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut f_stmt = conn
        .prepare("SELECT id, project_id, question_id, finding_type, content, source_ref_id, source_title, source_excerpt, is_verified, created_at FROM research_findings WHERE project_id = ?1 ORDER BY created_at DESC")
        .map_err(|e| e.to_string())?;
    let findings = f_stmt
        .query_map(params![project.id], |r| {
            Ok(ResearchFindingRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                question_id: r.get(2)?,
                finding_type: r.get(3)?,
                content: r.get(4)?,
                source_ref_id: r.get(5)?,
                source_title: r.get(6)?,
                source_excerpt: r.get(7)?,
                is_verified: r.get::<_, i64>(8)? != 0,
                created_at: r.get(9)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(ResearchProjectDetail {
        project,
        questions,
        sources,
        findings,
    })
}

pub fn add_research_question(conn: &Connection, project_id: &str, question_text: &str) -> Result<ResearchProjectDetail, String> {
    let clean = question_text.trim();
    if clean.is_empty() {
        return Err("Research question cannot be empty".to_string());
    }
    let now = now_iso();
    conn.execute(
        "INSERT INTO research_questions (id, project_id, question_text, status, answer_summary, created_at, updated_at)
         VALUES (?1, ?2, ?3, 'open', '', ?4, ?4)",
        params![Uuid::new_v4().to_string(), project_id.trim(), clean, now],
    )
    .map_err(|e| e.to_string())?;
    get_research_project_detail(conn, project_id)
}

pub fn link_research_source(
    conn: &Connection,
    project_id: &str,
    source_type: &str,
    source_id: &str,
    title: &str,
    is_external: bool,
    url: Option<&str>,
    publisher_domain: Option<&str>,
) -> Result<ResearchProjectDetail, String> {
    conn.execute(
        "INSERT OR IGNORE INTO research_sources (id, project_id, source_type, source_id, title, is_external, url, publisher_domain, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, '', ?9)",
        params![
            Uuid::new_v4().to_string(),
            project_id.trim(),
            source_type.trim(),
            source_id.trim(),
            title.trim(),
            if is_external { 1 } else { 0 },
            url,
            publisher_domain,
            now_iso()
        ],
    )
    .map_err(|e| e.to_string())?;
    get_research_project_detail(conn, project_id)
}

/// Every finding MUST link to an actual source in `research_sources` — unsupported claims cannot
/// be marked as verified findings.
pub fn add_research_finding(
    conn: &Connection,
    project_id: &str,
    question_id: Option<&str>,
    finding_type: &str,
    content: &str,
    source_ref_id: &str,
    source_excerpt: &str,
    is_verified: bool,
) -> Result<ResearchProjectDetail, String> {
    let clean = content.trim();
    if clean.is_empty() {
        return Err("Finding content cannot be empty".to_string());
    }
    let src_title: String = conn
        .query_row(
            "SELECT title FROM research_sources WHERE id = ?1 AND project_id = ?2",
            params![source_ref_id.trim(), project_id.trim()],
            |r| r.get(0),
        )
        .map_err(|_| "Every research finding must cite a linked source in this project.".to_string())?;

    let ft = match finding_type.trim() {
        "evidence" | "hypothesis" | "contradiction" | "summary" => finding_type.trim(),
        _ => "evidence",
    };
    let now = now_iso();
    conn.execute(
        "INSERT INTO research_findings (id, project_id, question_id, finding_type, content, source_ref_id, source_title, source_excerpt, is_verified, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)",
        params![
            Uuid::new_v4().to_string(),
            project_id.trim(),
            question_id.map(str::trim).filter(|s| !s.is_empty()),
            ft,
            clean,
            source_ref_id.trim(),
            src_title,
            source_excerpt.trim(),
            if is_verified { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    get_research_project_detail(conn, project_id)
}
