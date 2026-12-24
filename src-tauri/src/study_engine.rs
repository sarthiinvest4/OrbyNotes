use crate::notes_engine::now_iso;
use crate::srs_fsrs::{
    compute_retrievability, local_day_bounds_utc, schedule_review_at, FsrsCardSnapshot, FsrsRating,
};
use chrono::{DateTime, Duration, FixedOffset, Utc};
use rusqlite::{params, Connection, OptionalExtension, Row};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use uuid::Uuid;

// ================================ DATA MODELS ================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubjectRecord {
    pub id: String,
    pub exam_template: String,
    pub name: String,
    pub description: String,
    pub color: String,
    pub sort_order: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyllabusNodeRecord {
    pub id: String,
    pub subject_id: String,
    pub parent_id: Option<String>,
    pub level_type: String,
    pub title: String,
    pub sort_order: i64,
    pub target_hours: f64,
    pub status: String,
    pub linked_notes_count: i64,
    pub linked_cards_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SyllabusLinkRecord {
    pub id: String,
    pub syllabus_node_id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub entity_title: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FlashcardRecord {
    pub id: String,
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub folder_id: Option<String>,
    pub front: String,
    pub back: String,
    pub explanation: String,
    pub card_type: String,
    pub language: String,
    pub tags_csv: String,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub source_excerpt: Option<String>,
    pub is_draft: bool,
    pub is_archived: bool,
    pub deleted_at: Option<String>,
    pub duplicate_hash: String,
    pub state: String,
    pub reps: i64,
    pub lapses: i64,
    pub difficulty: f64,
    pub stability: f64,
    pub interval_days: f64,
    pub due_at: String,
    pub last_reviewed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CreateFlashcardInput {
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub folder_id: Option<String>,
    pub front: String,
    pub back: String,
    pub explanation: Option<String>,
    pub card_type: Option<String>,
    pub language: Option<String>,
    pub tags_csv: Option<String>,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub source_excerpt: Option<String>,
    pub is_draft: Option<bool>,
    pub allow_duplicate: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct BulkCreateFlashcardsReport {
    pub created: Vec<FlashcardRecord>,
    pub skipped_duplicates: usize,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FlashcardSearchFilter {
    pub query: Option<String>,
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub folder_id: Option<String>,
    pub tag: Option<String>,
    pub state: Option<String>,
    pub include_drafts: Option<bool>,
    pub drafts_only: Option<bool>,
    pub include_archived: Option<bool>,
    pub include_deleted: Option<bool>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StudySessionRecord {
    pub id: String,
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub goal_text: String,
    pub notes: String,
    pub status: String,
    pub started_at: String,
    pub last_resumed_at: Option<String>,
    pub paused_at: Option<String>,
    pub completed_at: Option<String>,
    pub active_seconds: i64,
    pub completed_reviews: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizSourceRef {
    pub source_type: String,
    pub source_id: String,
    pub title: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizRecord {
    pub id: String,
    pub title: String,
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub difficulty: String,
    pub language: String,
    pub randomize_order: bool,
    pub randomize_options: bool,
    pub timer_seconds: Option<i64>,
    pub mode: String,
    pub question_count: i64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizQuestionRecord {
    pub id: String,
    pub quiz_id: String,
    pub question_index: i64,
    pub question_type: String,
    pub question_text: String,
    pub options: Vec<String>,
    pub correct_answer: String,
    pub explanation: String,
    pub source_type: Option<String>,
    pub source_id: Option<String>,
    pub source_title: String,
    pub source_excerpt: String,
    pub page_number: Option<i64>,
    pub start_ms: Option<i64>,
    pub verified_against_source: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizDetail {
    pub quiz: QuizRecord,
    pub questions: Vec<QuizQuestionRecord>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizAttemptRecord {
    pub id: String,
    pub quiz_id: String,
    pub quiz_title: String,
    pub status: String,
    pub score: f64,
    pub total_questions: i64,
    pub correct_count: i64,
    pub incorrect_count: i64,
    pub duration_seconds: i64,
    pub started_at: String,
    pub completed_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct QuizAnswerRecord {
    pub id: String,
    pub attempt_id: String,
    pub question_id: String,
    pub user_answer: String,
    pub is_correct: bool,
    pub answered_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RevisionMaterialRecord {
    pub id: String,
    pub material_type: String,
    pub title: String,
    pub content: String,
    pub language: String,
    pub subject_id: Option<String>,
    pub syllabus_node_id: Option<String>,
    pub source_refs_json: String,
    pub is_draft: bool,
    pub saved_note_id: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StudyGoalRecord {
    pub id: String,
    pub subject_id: Option<String>,
    pub title: String,
    pub daily_review_target: i64,
    pub daily_minutes_target: i64,
    pub weekly_minutes_target: i64,
    pub is_active: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DailyActivityPoint {
    pub date: String,
    pub reviews_count: i64,
    pub study_minutes: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubjectProgressItem {
    pub subject_id: String,
    pub subject_name: String,
    pub total_cards: i64,
    pub mastered_cards: i64,
    pub due_cards: i64,
    pub quiz_accuracy_pct: Option<f64>,
    pub estimated_retention_pct: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TopicProgressItem {
    pub syllabus_node_id: String,
    pub title: String,
    pub status: String,
    pub total_cards: i64,
    pub due_cards: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct UpcomingWorkloadPoint {
    pub date: String,
    pub due_count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StudyDashboardData {
    pub local_date: String,
    pub due_today_count: i64,
    pub new_cards_count: i64,
    pub overdue_count: i64,
    pub completed_reviews_today: i64,
    pub study_seconds_today: i64,
    pub total_active_cards: i64,
    pub draft_cards_count: i64,
    pub weekly_activity: Vec<DailyActivityPoint>,
    pub subject_progress: Vec<SubjectProgressItem>,
    pub topic_progress: Vec<TopicProgressItem>,
    pub upcoming_workload: Vec<UpcomingWorkloadPoint>,
    pub estimated_retention_pct: Option<f64>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct WeakTopicItem {
    pub label: String,
    pub quiz_accuracy_pct: Option<f64>,
    pub lapses_count: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct RepeatedWrongQuestionItem {
    pub question_id: String,
    pub quiz_id: String,
    pub question_text: String,
    pub wrong_count: i64,
    pub source_title: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct StudyAnalyticsData {
    pub daily_study_minutes: i64,
    pub weekly_study_minutes: i64,
    pub due_now_count: i64,
    pub completed_today_count: i64,
    pub review_completion_rate_pct: Option<f64>,
    pub overall_quiz_accuracy_pct: Option<f64>,
    pub estimated_retention_pct: Option<f64>,
    pub disclaimer: String,
    pub subject_progress: Vec<SubjectProgressItem>,
    pub weak_topics: Vec<WeakTopicItem>,
    pub repeatedly_incorrect: Vec<RepeatedWrongQuestionItem>,
    pub weekly_activity: Vec<DailyActivityPoint>,
    pub recent_attempts: Vec<QuizAttemptRecord>,
}

// ================================ HELPERS ================================

pub fn compute_duplicate_hash(front: &str, back: &str) -> String {
    let nf = front
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let nb = back
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let mut hasher = Sha256::new();
    hasher.update(nf.as_bytes());
    hasher.update(b"\n---\n");
    hasher.update(nb.as_bytes());
    hex_encode(&hasher.finalize())
}

fn hex_encode(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn row_to_flashcard(r: &Row<'_>) -> rusqlite::Result<FlashcardRecord> {
    Ok(FlashcardRecord {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        syllabus_node_id: r.get(2)?,
        folder_id: r.get(3)?,
        front: r.get(4)?,
        back: r.get(5)?,
        explanation: r.get(6)?,
        card_type: r.get(7)?,
        language: r.get(8)?,
        tags_csv: r.get(9)?,
        source_type: r.get(10)?,
        source_id: r.get(11)?,
        source_excerpt: r.get(12)?,
        is_draft: r.get::<_, i64>(13)? != 0,
        is_archived: r.get::<_, i64>(14)? != 0,
        deleted_at: r.get(15)?,
        duplicate_hash: r.get(16)?,
        state: r.get(17)?,
        reps: r.get(18)?,
        lapses: r.get(19)?,
        difficulty: r.get(20)?,
        stability: r.get(21)?,
        interval_days: r.get(22)?,
        due_at: r.get(23)?,
        last_reviewed_at: r.get(24)?,
        created_at: r.get(25)?,
        updated_at: r.get(26)?,
    })
}

const FLASHCARD_COLS: &str = "id, subject_id, syllabus_node_id, folder_id, front, back, explanation, card_type, language, tags_csv, source_type, source_id, source_excerpt, is_draft, is_archived, deleted_at, duplicate_hash, state, reps, lapses, difficulty, stability, interval_days, due_at, last_reviewed_at, created_at, updated_at";

// ================================ SUBJECTS & SYLLABUS ================================

pub fn list_subjects(conn: &Connection) -> Result<Vec<SubjectRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, exam_template, name, description, color, sort_order, created_at, updated_at FROM subjects ORDER BY sort_order ASC, name ASC")
        .map_err(|e| format!("Failed listing subjects: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok(SubjectRecord {
                id: r.get(0)?,
                exam_template: r.get(1)?,
                name: r.get(2)?,
                description: r.get(3)?,
                color: r.get(4)?,
                sort_order: r.get(5)?,
                created_at: r.get(6)?,
                updated_at: r.get(7)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_subject(
    conn: &Connection,
    exam_template: &str,
    name: &str,
    description: &str,
    color: Option<&str>,
) -> Result<SubjectRecord, String> {
    let clean_name = name.trim();
    if clean_name.is_empty() {
        return Err("Subject name cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let tpl = if exam_template.trim().is_empty() {
        "Custom"
    } else {
        exam_template.trim()
    };
    let col = color.unwrap_or("#38bdf8").trim().to_string();
    let next_order: i64 = conn
        .query_row("SELECT COALESCE(MAX(sort_order), 0) + 1 FROM subjects", [], |r| r.get(0))
        .unwrap_or(1);

    conn.execute(
        "INSERT INTO subjects (id, exam_template, name, description, color, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)",
        params![id, tpl, clean_name, description.trim(), col, next_order, now],
    )
    .map_err(|e| format!("Failed creating subject: {e}"))?;

    Ok(SubjectRecord {
        id,
        exam_template: tpl.to_string(),
        name: clean_name.to_string(),
        description: description.trim().to_string(),
        color: col,
        sort_order: next_order,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn delete_subject(conn: &Connection, subject_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a subject requires explicit confirmation".to_string());
    }
    conn.execute("DELETE FROM subjects WHERE id = ?1", params![subject_id.trim()])
        .map_err(|e| format!("Failed deleting subject: {e}"))?;
    Ok(())
}

pub fn list_syllabus_nodes(
    conn: &Connection,
    subject_id: Option<&str>,
) -> Result<Vec<SyllabusNodeRecord>, String> {
    let sql = "SELECT n.id, n.subject_id, n.parent_id, n.level_type, n.title, n.sort_order, n.target_hours, n.status,
                      (SELECT COUNT(*) FROM syllabus_links sl WHERE sl.syllabus_node_id = n.id AND sl.entity_type = 'note') AS ln,
                      (SELECT COUNT(*) FROM flashcards f WHERE f.syllabus_node_id = n.id AND f.deleted_at IS NULL) AS lc,
                      n.created_at, n.updated_at
               FROM syllabus_nodes n
               WHERE (?1 IS NULL OR n.subject_id = ?1)
               ORDER BY n.sort_order ASC, n.created_at ASC";
    let mut stmt = conn.prepare(sql).map_err(|e| e.to_string())?;
    let sid = subject_id.map(str::trim).filter(|s| !s.is_empty());
    let rows = stmt
        .query_map(params![sid], |r| {
            Ok(SyllabusNodeRecord {
                id: r.get(0)?,
                subject_id: r.get(1)?,
                parent_id: r.get(2)?,
                level_type: r.get(3)?,
                title: r.get(4)?,
                sort_order: r.get(5)?,
                target_hours: r.get(6)?,
                status: r.get(7)?,
                linked_notes_count: r.get(8)?,
                linked_cards_count: r.get(9)?,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_syllabus_node(
    conn: &Connection,
    subject_id: &str,
    parent_id: Option<&str>,
    level_type: &str,
    title: &str,
    target_hours: Option<f64>,
) -> Result<SyllabusNodeRecord, String> {
    let clean_title = title.trim();
    if clean_title.is_empty() {
        return Err("Syllabus node title cannot be empty".to_string());
    }
    let lvl = match level_type.trim().to_lowercase().as_str() {
        "exam" | "subject" | "chapter" | "topic" | "subtopic" => level_type.trim().to_lowercase(),
        _ => return Err("Invalid level_type; expected exam, subject, chapter, topic, or subtopic".to_string()),
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let sort_order: i64 = conn
        .query_row(
            "SELECT COALESCE(MAX(sort_order), 0) + 1 FROM syllabus_nodes WHERE subject_id = ?1",
            params![subject_id.trim()],
            |r| r.get(0),
        )
        .unwrap_or(1);

    conn.execute(
        "INSERT INTO syllabus_nodes (id, subject_id, parent_id, level_type, title, sort_order, target_hours, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'not_started', ?8, ?8)",
        params![
            id,
            subject_id.trim(),
            parent_id.map(str::trim).filter(|s| !s.is_empty()),
            lvl,
            clean_title,
            sort_order,
            target_hours.unwrap_or(0.0).max(0.0),
            now
        ],
    )
    .map_err(|e| format!("Failed creating syllabus node: {e}"))?;

    Ok(SyllabusNodeRecord {
        id,
        subject_id: subject_id.trim().to_string(),
        parent_id: parent_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()),
        level_type: lvl,
        title: clean_title.to_string(),
        sort_order,
        target_hours: target_hours.unwrap_or(0.0).max(0.0),
        status: "not_started".to_string(),
        linked_notes_count: 0,
        linked_cards_count: 0,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn update_syllabus_node(
    conn: &Connection,
    node_id: &str,
    title: Option<&str>,
    status: Option<&str>,
    target_hours: Option<f64>,
) -> Result<(), String> {
    let now = now_iso();
    if let Some(t) = title.map(str::trim).filter(|s| !s.is_empty()) {
        conn.execute(
            "UPDATE syllabus_nodes SET title = ?1, updated_at = ?2 WHERE id = ?3",
            params![t, now, node_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(st) = status {
        let s = st.trim();
        if !matches!(s, "not_started" | "in_progress" | "completed" | "revision") {
            return Err("Invalid syllabus status".to_string());
        }
        conn.execute(
            "UPDATE syllabus_nodes SET status = ?1, updated_at = ?2 WHERE id = ?3",
            params![s, now, node_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    if let Some(hrs) = target_hours {
        conn.execute(
            "UPDATE syllabus_nodes SET target_hours = ?1, updated_at = ?2 WHERE id = ?3",
            params![hrs.max(0.0), now, node_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn delete_syllabus_node(conn: &Connection, node_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a syllabus node requires explicit confirmation".to_string());
    }
    conn.execute("DELETE FROM syllabus_nodes WHERE id = ?1", params![node_id.trim()])
        .map_err(|e| format!("Failed deleting syllabus node: {e}"))?;
    Ok(())
}

/// Editable starter syllabus templates (UPSC, NEET, JEE, General, Custom).
pub fn seed_syllabus_template(conn: &Connection, template_name: &str) -> Result<Vec<SubjectRecord>, String> {
    let key = template_name.trim().to_uppercase();
    let specs: Vec<(&str, &str, &str, Vec<(&str, Vec<&str>)>)> = match key.as_str() {
        "UPSC" => vec![
            (
                "Indian Polity & Governance",
                "#38bdf8",
                "Editable UPSC GS-II starter structure",
                vec![
                    ("Constitutional Framework", vec!["Fundamental Rights", "DPSP & Fundamental Duties", "Parliament"]),
                    ("Governance & Judiciary", vec!["Supreme Court & Judicial Review", "Federalism"]),
                ],
            ),
            (
                "Modern Indian History & Culture",
                "#a78bfa",
                "Editable UPSC GS-I starter structure",
                vec![("Freedom Struggle", vec!["1857 Revolt", "Gandhian Phase", "Constitutional Reforms"])],
            ),
            (
                "Indian Economy",
                "#34d399",
                "Editable UPSC GS-III starter structure",
                vec![("Macroeconomics & Banking", vec!["RBI Monetary Policy", "Fiscal Deficit & Budgeting"])],
            ),
        ],
        "NEET" => vec![
            (
                "Biology (Botany & Zoology)",
                "#34d399",
                "Editable NEET Biology starter template",
                vec![
                    ("Cell Biology & Genetics", vec!["Cell Cycle & Division", "Molecular Basis of Inheritance"]),
                    ("Human Physiology", vec!["Neural Control", "Digestion & Circulation"]),
                ],
            ),
            (
                "Organic & Physical Chemistry",
                "#fbbf24",
                "Editable NEET Chemistry starter template",
                vec![("Equilibrium & Kinetics", vec!["Chemical Equilibrium", "Reaction Mechanisms"])],
            ),
        ],
        "JEE" => vec![
            (
                "Physics",
                "#38bdf8",
                "Editable JEE Physics starter template",
                vec![
                    ("Mechanics", vec!["Rotational Motion", "Work, Energy & Power"]),
                    ("Electromagnetism", vec!["Electrostatics", "Electromagnetic Induction"]),
                ],
            ),
            (
                "Mathematics",
                "#f472b6",
                "Editable JEE Mathematics starter template",
                vec![("Calculus & Algebra", vec!["Differential Calculus", "Matrices & Determinants"])],
            ),
        ],
        "GENERAL" => vec![(
            "Core Coursework",
            "#38bdf8",
            "Editable College / School general syllabus template",
            vec![("Module 1: Foundations", vec!["Core Concepts", "Practice Problems"])],
        )],
        _ => vec![(
            "Custom Study Subject",
            "#94a3b8",
            "Blank editable custom subject",
            vec![("Chapter 1", vec!["Topic 1"])],
        )],
    };

    let mut created = Vec::new();
    for (subj_name, color, desc, chapters) in specs {
        let subj = create_subject(conn, &key, subj_name, desc, Some(color))?;
        let exam_root = create_syllabus_node(conn, &subj.id, None, "exam", &format!("{key} — {subj_name}"), Some(10.0))?;
        for (chap_title, topics) in chapters {
            let chap = create_syllabus_node(conn, &subj.id, Some(&exam_root.id), "chapter", chap_title, Some(4.0))?;
            for topic_title in topics {
                let _ = create_syllabus_node(conn, &subj.id, Some(&chap.id), "topic", topic_title, Some(2.0))?;
            }
        }
        created.push(subj);
    }
    Ok(created)
}

#[derive(Debug, Deserialize)]
pub struct ImportSyllabusPayload {
    pub exam_template: Option<String>,
    pub subject_name: String,
    pub description: Option<String>,
    pub chapters: Vec<ImportSyllabusChapter>,
}

#[derive(Debug, Deserialize)]
pub struct ImportSyllabusChapter {
    pub title: String,
    pub topics: Option<Vec<String>>,
}

pub fn import_syllabus_json(conn: &Connection, raw_json: &str) -> Result<SubjectRecord, String> {
    let parsed: ImportSyllabusPayload =
        serde_json::from_str(raw_json).map_err(|e| format!("Invalid syllabus JSON: {e}"))?;
    let tpl = parsed.exam_template.as_deref().unwrap_or("Custom");
    let subj = create_subject(
        conn,
        tpl,
        &parsed.subject_name,
        parsed.description.as_deref().unwrap_or("Imported syllabus"),
        None,
    )?;
    for ch in parsed.chapters {
        let ch_node = create_syllabus_node(conn, &subj.id, None, "chapter", &ch.title, None)?;
        for t in ch.topics.unwrap_or_default() {
            let _ = create_syllabus_node(conn, &subj.id, Some(&ch_node.id), "topic", &t, None)?;
        }
    }
    Ok(subj)
}

pub fn link_entity_to_syllabus(
    conn: &Connection,
    syllabus_node_id: &str,
    entity_type: &str,
    entity_id: &str,
) -> Result<(), String> {
    let et = entity_type.trim();
    if !matches!(et, "note" | "flashcard" | "quiz" | "revision_material") {
        return Err("Invalid entity_type for syllabus link".to_string());
    }
    conn.execute(
        "INSERT OR IGNORE INTO syllabus_links (id, syllabus_node_id, entity_type, entity_id, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5)",
        params![Uuid::new_v4().to_string(), syllabus_node_id.trim(), et, entity_id.trim(), now_iso()],
    )
    .map_err(|e| format!("Failed linking entity to syllabus: {e}"))?;

    if et == "flashcard" {
        let subj_id: Option<String> = conn
            .query_row(
                "SELECT subject_id FROM syllabus_nodes WHERE id = ?1",
                params![syllabus_node_id.trim()],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);
        conn.execute(
            "UPDATE flashcards SET syllabus_node_id = ?1, subject_id = COALESCE(?2, subject_id), updated_at = ?3 WHERE id = ?4",
            params![syllabus_node_id.trim(), subj_id, now_iso(), entity_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn list_syllabus_links(conn: &Connection, syllabus_node_id: &str) -> Result<Vec<SyllabusLinkRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT sl.id, sl.syllabus_node_id, sl.entity_type, sl.entity_id,
                    COALESCE(
                        CASE sl.entity_type
                            WHEN 'note' THEN (SELECT title FROM notes WHERE id = sl.entity_id)
                            WHEN 'flashcard' THEN (SELECT front FROM flashcards WHERE id = sl.entity_id)
                            WHEN 'quiz' THEN (SELECT title FROM quizzes WHERE id = sl.entity_id)
                            WHEN 'revision_material' THEN (SELECT title FROM revision_materials WHERE id = sl.entity_id)
                        END,
                        sl.entity_id
                    ) AS title,
                    sl.created_at
             FROM syllabus_links sl
             WHERE sl.syllabus_node_id = ?1
             ORDER BY sl.created_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![syllabus_node_id.trim()], |r| {
            Ok(SyllabusLinkRecord {
                id: r.get(0)?,
                syllabus_node_id: r.get(1)?,
                entity_type: r.get(2)?,
                entity_id: r.get(3)?,
                entity_title: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

// ================================ FLASHCARDS CRUD & SEARCH ================================

pub fn create_flashcard(conn: &Connection, input: CreateFlashcardInput) -> Result<FlashcardRecord, String> {
    let front = input.front.trim();
    let back = input.back.trim();
    if front.is_empty() || back.is_empty() {
        return Err("Flashcard front and back cannot be empty".to_string());
    }
    let dup_hash = compute_duplicate_hash(front, back);
    if !input.allow_duplicate.unwrap_or(false) {
        let dup_exists: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcards WHERE duplicate_hash = ?1 AND deleted_at IS NULL",
                params![dup_hash],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if dup_exists > 0 {
            return Err("DUPLICATE_CARD: A flashcard with identical front and back already exists.".to_string());
        }
    }

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let card_type = input.card_type.as_deref().unwrap_or("basic").trim().to_string();
    let language = input.language.as_deref().unwrap_or("en").trim().to_string();
    let tags_csv = input.tags_csv.as_deref().unwrap_or("").trim().to_string();
    let explanation = input.explanation.as_deref().unwrap_or("").trim().to_string();
    let is_draft = input.is_draft.unwrap_or(false);

    conn.execute(
        "INSERT INTO flashcards
         (id, subject_id, syllabus_node_id, folder_id, front, back, explanation, card_type, language, tags_csv,
          source_type, source_id, source_excerpt, is_draft, is_archived, deleted_at, duplicate_hash,
          state, reps, lapses, difficulty, stability, interval_days, ease_factor, due_at, last_reviewed_at, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, NULL, ?15, 'new', 0, 0, 5.0, 0.0, 0.0, 2.5, ?16, NULL, ?16, ?16)",
        params![
            id,
            input.subject_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.syllabus_node_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.folder_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            front,
            back,
            explanation,
            card_type,
            language,
            tags_csv,
            input.source_type.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.source_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.source_excerpt.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            if is_draft { 1 } else { 0 },
            dup_hash,
            now
        ],
    )
    .map_err(|e| format!("Failed creating flashcard: {e}"))?;

    get_flashcard_by_id(conn, &id)
}

pub fn get_flashcard_by_id(conn: &Connection, card_id: &str) -> Result<FlashcardRecord, String> {
    let sql = format!("SELECT {FLASHCARD_COLS} FROM flashcards WHERE id = ?1");
    conn.query_row(&sql, params![card_id.trim()], row_to_flashcard)
        .map_err(|e| format!("Flashcard not found: {e}"))
}

pub fn bulk_create_flashcards(
    conn: &Connection,
    items: Vec<CreateFlashcardInput>,
) -> Result<BulkCreateFlashcardsReport, String> {
    let mut created = Vec::new();
    let mut skipped_duplicates = 0usize;
    for item in items {
        match create_flashcard(conn, item) {
            Ok(c) => created.push(c),
            Err(e) if e.starts_with("DUPLICATE_CARD:") => skipped_duplicates += 1,
            Err(e) => return Err(e),
        }
    }
    Ok(BulkCreateFlashcardsReport {
        created,
        skipped_duplicates,
    })
}

pub fn approve_draft_flashcards(conn: &Connection, card_ids: &[String]) -> Result<usize, String> {
    let now = now_iso();
    let mut count = 0usize;
    for cid in card_ids {
        let changed = conn
            .execute(
                "UPDATE flashcards SET is_draft = 0, updated_at = ?1 WHERE id = ?2 AND is_draft = 1",
                params![now, cid.trim()],
            )
            .map_err(|e| e.to_string())?;
        count += changed;
    }
    Ok(count)
}

pub fn update_flashcard(
    conn: &Connection,
    card_id: &str,
    front: &str,
    back: &str,
    explanation: &str,
    tags_csv: &str,
    subject_id: Option<&str>,
    syllabus_node_id: Option<&str>,
    language: Option<&str>,
) -> Result<FlashcardRecord, String> {
    let clean_f = front.trim();
    let clean_b = back.trim();
    if clean_f.is_empty() || clean_b.is_empty() {
        return Err("Flashcard front and back cannot be empty".to_string());
    }
    let dup_hash = compute_duplicate_hash(clean_f, clean_b);
    let now = now_iso();
    conn.execute(
        "UPDATE flashcards SET front = ?1, back = ?2, explanation = ?3, tags_csv = ?4, subject_id = ?5, syllabus_node_id = ?6, language = COALESCE(?7, language), duplicate_hash = ?8, updated_at = ?9 WHERE id = ?10",
        params![
            clean_f,
            clean_b,
            explanation.trim(),
            tags_csv.trim(),
            subject_id.map(str::trim).filter(|s| !s.is_empty()),
            syllabus_node_id.map(str::trim).filter(|s| !s.is_empty()),
            language.map(str::trim).filter(|s| !s.is_empty()),
            dup_hash,
            now,
            card_id.trim()
        ],
    )
    .map_err(|e| format!("Failed updating flashcard: {e}"))?;
    get_flashcard_by_id(conn, card_id)
}

pub fn set_flashcard_archived(conn: &Connection, card_id: &str, archived: bool) -> Result<(), String> {
    conn.execute(
        "UPDATE flashcards SET is_archived = ?1, updated_at = ?2 WHERE id = ?3",
        params![if archived { 1 } else { 0 }, now_iso(), card_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_flashcard(conn: &Connection, card_id: &str, permanent: bool, confirm: bool) -> Result<(), String> {
    if permanent {
        if !confirm {
            return Err("Permanent flashcard deletion requires confirmation".to_string());
        }
        conn.execute("DELETE FROM flashcards WHERE id = ?1", params![card_id.trim()])
            .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "UPDATE flashcards SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now_iso(), card_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn restore_flashcard(conn: &Connection, card_id: &str) -> Result<FlashcardRecord, String> {
    conn.execute(
        "UPDATE flashcards SET deleted_at = NULL, is_archived = 0, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), card_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_flashcard_by_id(conn, card_id)
}

pub fn search_flashcards(conn: &Connection, f: &FlashcardSearchFilter) -> Result<Vec<FlashcardRecord>, String> {
    let q = f.query.as_deref().map(str::trim).unwrap_or("");
    let limit = f.limit.unwrap_or(60).clamp(1, 200) as i64;
    let offset = f.offset.unwrap_or(0) as i64;
    let include_drafts = f.include_drafts.unwrap_or(true);
    let drafts_only = f.drafts_only.unwrap_or(false);
    let include_archived = f.include_archived.unwrap_or(false);
    let include_deleted = f.include_deleted.unwrap_or(false);

    let subj = f.subject_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let node = f.syllabus_node_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let folder = f.folder_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let tag = f.tag.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(|t| format!("%{t}%"));
    let st = f.state.as_deref().map(str::trim).filter(|s| !s.is_empty());

    if !q.is_empty() {
        let escaped = q.replace('"', "\"\"");
        let fts_q = format!("\"{escaped}\"*");
        let sql = format!(
            "SELECT {} FROM flashcards f
             INNER JOIN flashcards_fts fts ON fts.card_id = f.id
             WHERE flashcards_fts MATCH ?1
               AND (?2 = 1 OR f.deleted_at IS NULL)
               AND (?3 = 1 OR f.is_archived = 0)
               AND (?4 = 1 OR f.is_draft = 0)
               AND (?5 = 0 OR f.is_draft = 1)
               AND (?6 IS NULL OR f.subject_id = ?6)
               AND (?7 IS NULL OR f.syllabus_node_id = ?7)
               AND (?8 IS NULL OR f.folder_id = ?8)
               AND (?9 IS NULL OR f.tags_csv LIKE ?9)
               AND (?10 IS NULL OR f.state = ?10)
             ORDER BY f.updated_at DESC
             LIMIT ?11 OFFSET ?12",
            FLASHCARD_COLS
                .split(", ")
                .map(|c| format!("f.{c}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
        let mut stmt = conn.prepare(&sql).map_err(|e| format!("FTS card search failed: {e}"))?;
        let rows = stmt
            .query_map(
                params![
                    fts_q,
                    if include_deleted { 1 } else { 0 },
                    if include_archived { 1 } else { 0 },
                    if include_drafts { 1 } else { 0 },
                    if drafts_only { 1 } else { 0 },
                    subj,
                    node,
                    folder,
                    tag,
                    st,
                    limit,
                    offset
                ],
                row_to_flashcard,
            )
            .map_err(|e| e.to_string())?;
        return Ok(rows.filter_map(Result::ok).collect());
    }

    let sql = format!(
        "SELECT {FLASHCARD_COLS} FROM flashcards f
         WHERE (?1 = 1 OR f.deleted_at IS NULL)
           AND (?2 = 1 OR f.is_archived = 0)
           AND (?3 = 1 OR f.is_draft = 0)
           AND (?4 = 0 OR f.is_draft = 1)
           AND (?5 IS NULL OR f.subject_id = ?5)
           AND (?6 IS NULL OR f.syllabus_node_id = ?6)
           AND (?7 IS NULL OR f.folder_id = ?7)
           AND (?8 IS NULL OR f.tags_csv LIKE ?8)
           AND (?9 IS NULL OR f.state = ?9)
         ORDER BY f.updated_at DESC
         LIMIT ?10 OFFSET ?11"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![
                if include_deleted { 1 } else { 0 },
                if include_archived { 1 } else { 0 },
                if include_drafts { 1 } else { 0 },
                if drafts_only { 1 } else { 0 },
                subj,
                node,
                folder,
                tag,
                st,
                limit,
                offset
            ],
            row_to_flashcard,
        )
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FlashcardDeckExport {
    pub format: String,
    pub exported_at: String,
    pub cards: Vec<FlashcardExportItem>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FlashcardExportItem {
    pub front: String,
    pub back: String,
    pub explanation: String,
    pub card_type: String,
    pub language: String,
    pub tags_csv: String,
    pub source_type: Option<String>,
    pub source_title: Option<String>,
}

pub fn export_flashcards_json(conn: &Connection, subject_id: Option<&str>) -> Result<String, String> {
    let cards = search_flashcards(
        conn,
        &FlashcardSearchFilter {
            query: None,
            subject_id: subject_id.map(str::to_string),
            syllabus_node_id: None,
            folder_id: None,
            tag: None,
            state: None,
            include_drafts: Some(false),
            drafts_only: Some(false),
            include_archived: Some(false),
            include_deleted: Some(false),
            limit: Some(200),
            offset: Some(0),
        },
    )?;
    let payload = FlashcardDeckExport {
        format: "orbynotes-flashcards-v1".to_string(),
        exported_at: now_iso(),
        cards: cards
            .into_iter()
            .map(|c| FlashcardExportItem {
                front: c.front,
                back: c.back,
                explanation: c.explanation,
                card_type: c.card_type,
                language: c.language,
                tags_csv: c.tags_csv,
                source_type: c.source_type,
                source_title: c.source_id,
            })
            .collect(),
    };
    serde_json::to_string_pretty(&payload).map_err(|e| e.to_string())
}

pub fn import_flashcards_json(
    conn: &Connection,
    raw_json: &str,
    subject_id: Option<&str>,
) -> Result<BulkCreateFlashcardsReport, String> {
    let parsed: FlashcardDeckExport = serde_json::from_str(raw_json)
        .map_err(|e| format!("Invalid flashcard export JSON (expected orbynotes-flashcards-v1): {e}"))?;
    if parsed.format != "orbynotes-flashcards-v1" {
        return Err(format!("Unsupported flashcard format '{}'", parsed.format));
    }
    let inputs = parsed
        .cards
        .into_iter()
        .map(|c| CreateFlashcardInput {
            subject_id: subject_id.map(str::to_string),
            syllabus_node_id: None,
            folder_id: None,
            front: c.front,
            back: c.back,
            explanation: Some(c.explanation),
            card_type: Some(c.card_type),
            language: Some(c.language),
            tags_csv: Some(c.tags_csv),
            source_type: c.source_type.or_else(|| Some("import".to_string())),
            source_id: None,
            source_excerpt: None,
            is_draft: Some(false),
            allow_duplicate: Some(false),
        })
        .collect();
    bulk_create_flashcards(conn, inputs)
}

// ================================ SPACED REPETITION REVIEWS ================================

pub fn get_due_flashcards(
    conn: &Connection,
    tz_offset_mins: i32,
    subject_id: Option<&str>,
    syllabus_node_id: Option<&str>,
    include_new: bool,
    limit: usize,
) -> Result<Vec<FlashcardRecord>, String> {
    let (_, day_end_utc, _) = local_day_bounds_utc(Utc::now(), tz_offset_mins);
    let end_iso = day_end_utc.to_rfc3339();
    let subj = subject_id.map(str::trim).filter(|s| !s.is_empty());
    let node = syllabus_node_id.map(str::trim).filter(|s| !s.is_empty());

    let sql = format!(
        "SELECT {FLASHCARD_COLS} FROM flashcards
         WHERE deleted_at IS NULL
           AND is_archived = 0
           AND is_draft = 0
           AND state != 'suspended'
           AND (?1 IS NULL OR subject_id = ?1)
           AND (?2 IS NULL OR syllabus_node_id = ?2)
           AND (
               (state != 'new' AND due_at <= ?3)
               OR (?4 = 1 AND state = 'new')
           )
         ORDER BY CASE state WHEN 'learning' THEN 0 WHEN 'review' THEN 1 ELSE 2 END, due_at ASC
         LIMIT ?5"
    );
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(
            params![subj, node, end_iso, if include_new { 1 } else { 0 }, limit.clamp(1, 150) as i64],
            row_to_flashcard,
        )
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn review_flashcard(
    conn: &mut Connection,
    card_id: &str,
    rating_str: &str,
    session_id: Option<&str>,
    tz_offset_mins: i32,
) -> Result<FlashcardRecord, String> {
    let rating = FsrsRating::from_str(rating_str)?;
    let card = get_flashcard_by_id(conn, card_id)?;
    if card.deleted_at.is_some() || card.is_archived || card.is_draft {
        return Err("Draft, archived, or deleted cards cannot be reviewed.".to_string());
    }

    let snap = FsrsCardSnapshot {
        state: card.state.clone(),
        reps: card.reps,
        lapses: card.lapses,
        difficulty: card.difficulty,
        stability: card.stability,
        interval_days: card.interval_days,
        last_reviewed_at: card.last_reviewed_at.clone(),
        due_at: card.due_at.clone(),
    };
    let sched = schedule_review_at(&snap, rating, Utc::now())?;

    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE flashcards
         SET state = ?1, reps = ?2, lapses = ?3, difficulty = ?4, stability = ?5, interval_days = ?6,
             due_at = ?7, last_reviewed_at = ?8, updated_at = ?8
         WHERE id = ?9",
        params![
            sched.next_state,
            sched.reps,
            sched.lapses,
            sched.next_difficulty,
            sched.next_stability,
            sched.scheduled_days,
            sched.next_due_at,
            sched.reviewed_at,
            card.id
        ],
    )
    .map_err(|e| format!("Failed updating flashcard schedule: {e}"))?;

    tx.execute(
        "INSERT INTO flashcard_review_history
         (id, card_id, session_id, rating, reviewed_at, elapsed_days, scheduled_days,
          prev_state, next_state, prev_stability, next_stability, prev_difficulty, next_difficulty, timezone_offset_mins)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            Uuid::new_v4().to_string(),
            card.id,
            session_id.map(str::trim).filter(|s| !s.is_empty()),
            rating.as_str(),
            sched.reviewed_at,
            sched.elapsed_days,
            sched.scheduled_days,
            sched.prev_state,
            sched.next_state,
            sched.prev_stability,
            sched.next_stability,
            sched.prev_difficulty,
            sched.next_difficulty,
            tz_offset_mins
        ],
    )
    .map_err(|e| format!("Failed logging review history: {e}"))?;

    if let Some(sid) = session_id.map(str::trim).filter(|s| !s.is_empty()) {
        tx.execute(
            "UPDATE study_sessions SET completed_reviews = completed_reviews + 1, updated_at = ?1 WHERE id = ?2",
            params![sched.reviewed_at, sid],
        )
        .map_err(|e| e.to_string())?;
    }

    tx.commit().map_err(|e| e.to_string())?;
    get_flashcard_by_id(conn, &card.id)
}

pub fn manual_reschedule_flashcard(
    conn: &Connection,
    card_id: &str,
    due_at_iso: &str,
    new_state: Option<&str>,
) -> Result<FlashcardRecord, String> {
    DateTime::parse_from_rfc3339(due_at_iso.trim())
        .map_err(|_| "Invalid due_at timestamp; expected ISO-8601 / RFC3339 format.".to_string())?;
    let state = match new_state.map(str::trim) {
        Some(s) if matches!(s, "new" | "learning" | "review" | "suspended") => Some(s),
        Some(other) => return Err(format!("Invalid card state '{other}'")),
        None => None,
    };
    conn.execute(
        "UPDATE flashcards SET due_at = ?1, state = COALESCE(?2, state), updated_at = ?3 WHERE id = ?4",
        params![due_at_iso.trim(), state, now_iso(), card_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_flashcard_by_id(conn, card_id)
}

pub fn reset_flashcard_history(
    conn: &mut Connection,
    card_id: &str,
    confirm_reset: bool,
) -> Result<FlashcardRecord, String> {
    if !confirm_reset {
        return Err("Resetting flashcard review history requires explicit confirmation".to_string());
    }
    let now = now_iso();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "DELETE FROM flashcard_review_history WHERE card_id = ?1",
        params![card_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.execute(
        "UPDATE flashcards
         SET state = 'new', reps = 0, lapses = 0, difficulty = 5.0, stability = 0.0,
             interval_days = 0.0, due_at = ?1, last_reviewed_at = NULL, updated_at = ?1
         WHERE id = ?2",
        params![now, card_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    get_flashcard_by_id(conn, card_id)
}

// ================================ STUDY SESSIONS ================================

fn row_to_session(r: &Row<'_>) -> rusqlite::Result<StudySessionRecord> {
    Ok(StudySessionRecord {
        id: r.get(0)?,
        subject_id: r.get(1)?,
        syllabus_node_id: r.get(2)?,
        goal_text: r.get(3)?,
        notes: r.get(4)?,
        status: r.get(5)?,
        started_at: r.get(6)?,
        last_resumed_at: r.get(7)?,
        paused_at: r.get(8)?,
        completed_at: r.get(9)?,
        active_seconds: r.get(10)?,
        completed_reviews: r.get(11)?,
        created_at: r.get(12)?,
        updated_at: r.get(13)?,
    })
}

const SESSION_COLS: &str = "id, subject_id, syllabus_node_id, goal_text, notes, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, completed_reviews, created_at, updated_at";

pub fn get_study_session_by_id(conn: &Connection, id: &str) -> Result<StudySessionRecord, String> {
    conn.query_row(
        &format!("SELECT {SESSION_COLS} FROM study_sessions WHERE id = ?1"),
        params![id.trim()],
        row_to_session,
    )
    .map_err(|e| format!("Study session not found: {e}"))
}

pub fn get_open_study_session(conn: &Connection) -> Result<Option<StudySessionRecord>, String> {
    conn.query_row(
        &format!("SELECT {SESSION_COLS} FROM study_sessions WHERE status IN ('active', 'paused') ORDER BY updated_at DESC LIMIT 1"),
        [],
        row_to_session,
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn start_study_session(
    conn: &Connection,
    subject_id: Option<&str>,
    syllabus_node_id: Option<&str>,
    goal_text: Option<&str>,
) -> Result<StudySessionRecord, String> {
    if let Some(open) = get_open_study_session(conn)? {
        return Err(format!(
            "Study session '{}' is already {} — pause/finish it before starting another.",
            open.id, open.status
        ));
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO study_sessions
         (id, subject_id, syllabus_node_id, goal_text, notes, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, completed_reviews, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, '', 'active', ?5, ?5, NULL, NULL, 0, 0, ?5, ?5)",
        params![
            id,
            subject_id.map(str::trim).filter(|s| !s.is_empty()),
            syllabus_node_id.map(str::trim).filter(|s| !s.is_empty()),
            goal_text.unwrap_or("").trim(),
            now
        ],
    )
    .map_err(|e| format!("Failed starting study session: {e}"))?;
    get_study_session_by_id(conn, &id)
}

fn delta_secs_since(iso: Option<&str>, now: DateTime<Utc>) -> i64 {
    iso.and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| (now - dt.with_timezone(&Utc)).num_seconds().max(0))
        .unwrap_or(0)
}

pub fn pause_study_session_at(
    conn: &Connection,
    session_id: &str,
    now: DateTime<Utc>,
) -> Result<StudySessionRecord, String> {
    let sess = get_study_session_by_id(conn, session_id)?;
    if sess.status != "active" {
        return Err("Only an active study session can be paused.".to_string());
    }
    let delta = delta_secs_since(sess.last_resumed_at.as_deref(), now);
    let new_active = sess.active_seconds + delta;
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE study_sessions SET status = 'paused', active_seconds = ?1, paused_at = ?2, last_resumed_at = NULL, updated_at = ?2 WHERE id = ?3",
        params![new_active, now_s, sess.id],
    )
    .map_err(|e| e.to_string())?;
    get_study_session_by_id(conn, &sess.id)
}

pub fn resume_study_session_at(
    conn: &Connection,
    session_id: &str,
    now: DateTime<Utc>,
) -> Result<StudySessionRecord, String> {
    let sess = get_study_session_by_id(conn, session_id)?;
    if sess.status != "paused" {
        return Err("Only a paused study session can be resumed.".to_string());
    }
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE study_sessions SET status = 'active', last_resumed_at = ?1, paused_at = NULL, updated_at = ?1 WHERE id = ?2",
        params![now_s, sess.id],
    )
    .map_err(|e| e.to_string())?;
    get_study_session_by_id(conn, &sess.id)
}

pub fn finish_study_session_at(
    conn: &Connection,
    session_id: &str,
    notes: Option<&str>,
    now: DateTime<Utc>,
) -> Result<StudySessionRecord, String> {
    let sess = get_study_session_by_id(conn, session_id)?;
    if sess.status == "completed" {
        return Ok(sess);
    }
    // Paused time is NEVER counted as active study time
    let extra = if sess.status == "active" {
        delta_secs_since(sess.last_resumed_at.as_deref(), now)
    } else {
        0
    };
    let total_active = sess.active_seconds + extra;
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE study_sessions
         SET status = 'completed', active_seconds = ?1, notes = COALESCE(?2, notes),
             completed_at = ?3, last_resumed_at = NULL, updated_at = ?3
         WHERE id = ?4",
        params![total_active, notes.map(str::trim), now_s, sess.id],
    )
    .map_err(|e| e.to_string())?;
    get_study_session_by_id(conn, &sess.id)
}

pub fn update_study_session_notes(conn: &Connection, session_id: &str, notes: &str) -> Result<StudySessionRecord, String> {
    conn.execute(
        "UPDATE study_sessions SET notes = ?1, updated_at = ?2 WHERE id = ?3",
        params![notes, now_iso(), session_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_study_session_by_id(conn, session_id)
}

pub fn list_study_sessions(conn: &Connection, limit: usize) -> Result<Vec<StudySessionRecord>, String> {
    let mut stmt = conn
        .prepare(&format!("SELECT {SESSION_COLS} FROM study_sessions ORDER BY started_at DESC LIMIT ?1"))
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit.clamp(1, 100) as i64], row_to_session)
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

// ================================ QUIZZES & EVALUATION ================================

pub fn list_quizzes(conn: &Connection) -> Result<Vec<QuizRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT q.id, q.title, q.subject_id, q.syllabus_node_id, q.difficulty, q.language,
                    q.randomize_order, q.randomize_options, q.timer_seconds, q.mode,
                    (SELECT COUNT(*) FROM quiz_questions qq WHERE qq.quiz_id = q.id) AS qcnt,
                    q.created_at, q.updated_at
             FROM quizzes q ORDER BY q.created_at DESC LIMIT 60",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(QuizRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                subject_id: r.get(2)?,
                syllabus_node_id: r.get(3)?,
                difficulty: r.get(4)?,
                language: r.get(5)?,
                randomize_order: r.get::<_, i64>(6)? != 0,
                randomize_options: r.get::<_, i64>(7)? != 0,
                timer_seconds: r.get(8)?,
                mode: r.get(9)?,
                question_count: r.get(10)?,
                created_at: r.get(11)?,
                updated_at: r.get(12)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn get_quiz_detail(conn: &Connection, quiz_id: &str) -> Result<QuizDetail, String> {
    let quiz = conn
        .query_row(
            "SELECT q.id, q.title, q.subject_id, q.syllabus_node_id, q.difficulty, q.language,
                    q.randomize_order, q.randomize_options, q.timer_seconds, q.mode,
                    (SELECT COUNT(*) FROM quiz_questions qq WHERE qq.quiz_id = q.id),
                    q.created_at, q.updated_at
             FROM quizzes q WHERE q.id = ?1",
            params![quiz_id.trim()],
            |r| {
                Ok(QuizRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    subject_id: r.get(2)?,
                    syllabus_node_id: r.get(3)?,
                    difficulty: r.get(4)?,
                    language: r.get(5)?,
                    randomize_order: r.get::<_, i64>(6)? != 0,
                    randomize_options: r.get::<_, i64>(7)? != 0,
                    timer_seconds: r.get(8)?,
                    mode: r.get(9)?,
                    question_count: r.get(10)?,
                    created_at: r.get(11)?,
                    updated_at: r.get(12)?,
                })
            },
        )
        .map_err(|e| format!("Quiz not found: {e}"))?;

    let mut stmt = conn
        .prepare(
            "SELECT id, quiz_id, question_index, question_type, question_text, options_json,
                    correct_answer, explanation, source_type, source_id, source_title, source_excerpt,
                    page_number, start_ms, verified_against_source
             FROM quiz_questions WHERE quiz_id = ?1 ORDER BY question_index ASC",
        )
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![quiz.id], |r| {
            let opt_json: String = r.get(5)?;
            let options: Vec<String> = serde_json::from_str(&opt_json).unwrap_or_default();
            Ok(QuizQuestionRecord {
                id: r.get(0)?,
                quiz_id: r.get(1)?,
                question_index: r.get(2)?,
                question_type: r.get(3)?,
                question_text: r.get(4)?,
                options,
                correct_answer: r.get(6)?,
                explanation: r.get(7)?,
                source_type: r.get(8)?,
                source_id: r.get(9)?,
                source_title: r.get(10)?,
                source_excerpt: r.get(11)?,
                page_number: r.get(12)?,
                start_ms: r.get(13)?,
                verified_against_source: r.get::<_, i64>(14)? != 0,
            })
        })
        .map_err(|e| e.to_string())?;

    Ok(QuizDetail {
        quiz,
        questions: rows.filter_map(Result::ok).collect(),
    })
}

pub fn evaluate_quiz_answer_deterministic(
    question_type: &str,
    correct_answer: &str,
    user_answer: &str,
) -> bool {
    let norm_correct = correct_answer
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    let norm_user = user_answer
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();

    if norm_user.is_empty() || norm_correct.is_empty() {
        return false;
    }

    match question_type {
        "mcq" | "true_false" | "fill_blank" => norm_user == norm_correct,
        _ => {
            if norm_user == norm_correct || norm_user.contains(&norm_correct) {
                return true;
            }
            let correct_words: HashSet<&str> = norm_correct
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .collect();
            if correct_words.is_empty() {
                return false;
            }
            let user_words: HashSet<&str> = norm_user
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .collect();
            let overlap = correct_words.intersection(&user_words).count();
            (overlap as f64 / correct_words.len() as f64) >= 0.6
        }
    }
}

pub fn start_quiz_attempt(conn: &Connection, quiz_id: &str) -> Result<QuizAttemptRecord, String> {
    let detail = get_quiz_detail(conn, quiz_id)?;
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    let total = detail.questions.len() as i64;
    conn.execute(
        "INSERT INTO quiz_attempts (id, quiz_id, status, score, total_questions, correct_count, incorrect_count, duration_seconds, started_at, completed_at)
         VALUES (?1, ?2, 'in_progress', 0.0, ?3, 0, 0, 0, ?4, NULL)",
        params![id, detail.quiz.id, total, now],
    )
    .map_err(|e| format!("Failed starting quiz attempt: {e}"))?;

    Ok(QuizAttemptRecord {
        id,
        quiz_id: detail.quiz.id,
        quiz_title: detail.quiz.title,
        status: "in_progress".to_string(),
        score: 0.0,
        total_questions: total,
        correct_count: 0,
        incorrect_count: 0,
        duration_seconds: 0,
        started_at: now,
        completed_at: None,
    })
}

pub fn submit_quiz_answer(
    conn: &Connection,
    attempt_id: &str,
    question_id: &str,
    user_answer: &str,
    override_correct: Option<bool>,
) -> Result<QuizAnswerRecord, String> {
    let (q_type, correct_ans): (String, String) = conn
        .query_row(
            "SELECT question_type, correct_answer FROM quiz_questions WHERE id = ?1",
            params![question_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .map_err(|e| format!("Quiz question not found: {e}"))?;

    let is_correct = override_correct
        .unwrap_or_else(|| evaluate_quiz_answer_deterministic(&q_type, &correct_ans, user_answer));
    let id = Uuid::new_v4().to_string();
    let now = now_iso();

    conn.execute(
        "INSERT INTO quiz_answers (id, attempt_id, question_id, user_answer, is_correct, answered_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(attempt_id, question_id) DO UPDATE SET
           user_answer = excluded.user_answer,
           is_correct = excluded.is_correct,
           answered_at = excluded.answered_at",
        params![
            id,
            attempt_id.trim(),
            question_id.trim(),
            user_answer.trim(),
            if is_correct { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| format!("Failed saving quiz answer: {e}"))?;

    Ok(QuizAnswerRecord {
        id,
        attempt_id: attempt_id.trim().to_string(),
        question_id: question_id.trim().to_string(),
        user_answer: user_answer.trim().to_string(),
        is_correct,
        answered_at: now,
    })
}

pub fn complete_quiz_attempt(
    conn: &Connection,
    attempt_id: &str,
    duration_seconds: i64,
) -> Result<QuizAttemptRecord, String> {
    let (quiz_id, quiz_title, total_q): (String, String, i64) = conn
        .query_row(
            "SELECT qa.quiz_id, q.title, qa.total_questions
             FROM quiz_attempts qa JOIN quizzes q ON q.id = qa.quiz_id
             WHERE qa.id = ?1",
            params![attempt_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| format!("Quiz attempt not found: {e}"))?;

    let correct_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM quiz_answers WHERE attempt_id = ?1 AND is_correct = 1",
            params![attempt_id.trim()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let incorrect_count = (total_q - correct_count).max(0);
    let score = if total_q > 0 {
        ((correct_count as f64 / total_q as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };
    let now = now_iso();

    conn.execute(
        "UPDATE quiz_attempts
         SET status = 'completed', score = ?1, correct_count = ?2, incorrect_count = ?3, duration_seconds = ?4, completed_at = ?5
         WHERE id = ?6",
        params![score, correct_count, incorrect_count, duration_seconds.max(0), now, attempt_id.trim()],
    )
    .map_err(|e| format!("Failed completing quiz attempt: {e}"))?;

    let started_at: String = conn
        .query_row(
            "SELECT started_at FROM quiz_attempts WHERE id = ?1",
            params![attempt_id.trim()],
            |r| r.get(0),
        )
        .unwrap_or_else(|_| now.clone());

    Ok(QuizAttemptRecord {
        id: attempt_id.trim().to_string(),
        quiz_id,
        quiz_title,
        status: "completed".to_string(),
        score,
        total_questions: total_q,
        correct_count,
        incorrect_count,
        duration_seconds: duration_seconds.max(0),
        started_at,
        completed_at: Some(now),
    })
}

pub fn list_quiz_attempts(conn: &Connection, quiz_id: Option<&str>) -> Result<Vec<QuizAttemptRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT qa.id, qa.quiz_id, q.title, qa.status, qa.score, qa.total_questions,
                    qa.correct_count, qa.incorrect_count, qa.duration_seconds, qa.started_at, qa.completed_at
             FROM quiz_attempts qa JOIN quizzes q ON q.id = qa.quiz_id
             WHERE (?1 IS NULL OR qa.quiz_id = ?1)
             ORDER BY qa.started_at DESC LIMIT 40",
        )
        .map_err(|e| e.to_string())?;
    let qid = quiz_id.map(str::trim).filter(|s| !s.is_empty());
    let rows = stmt
        .query_map(params![qid], |r| {
            Ok(QuizAttemptRecord {
                id: r.get(0)?,
                quiz_id: r.get(1)?,
                quiz_title: r.get(2)?,
                status: r.get(3)?,
                score: r.get(4)?,
                total_questions: r.get(5)?,
                correct_count: r.get(6)?,
                incorrect_count: r.get(7)?,
                duration_seconds: r.get(8)?,
                started_at: r.get(9)?,
                completed_at: r.get(10)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn list_attempt_answers(conn: &Connection, attempt_id: &str) -> Result<Vec<QuizAnswerRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, attempt_id, question_id, user_answer, is_correct, answered_at FROM quiz_answers WHERE attempt_id = ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![attempt_id.trim()], |r| {
            Ok(QuizAnswerRecord {
                id: r.get(0)?,
                attempt_id: r.get(1)?,
                question_id: r.get(2)?,
                user_answer: r.get(3)?,
                is_correct: r.get::<_, i64>(4)? != 0,
                answered_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn create_retake_incorrect_quiz(conn: &mut Connection, attempt_id: &str) -> Result<QuizDetail, String> {
    let orig_quiz_id: String = conn
        .query_row(
            "SELECT quiz_id FROM quiz_attempts WHERE id = ?1",
            params![attempt_id.trim()],
            |r| r.get(0),
        )
        .map_err(|e| format!("Attempt not found: {e}"))?;
    let orig = get_quiz_detail(conn, &orig_quiz_id)?;
    let answers = list_attempt_answers(conn, attempt_id)?;
    let wrong_ids: HashSet<String> = answers
        .into_iter()
        .filter(|a| !a.is_correct)
        .map(|a| a.question_id)
        .collect();
    let answered_ids: HashSet<String> = {
        let mut s = HashSet::new();
        for a in list_attempt_answers(conn, attempt_id)? {
            s.insert(a.question_id);
        }
        s
    };

    let incorrect_qs: Vec<QuizQuestionRecord> = orig
        .questions
        .into_iter()
        .filter(|q| wrong_ids.contains(&q.id) || !answered_ids.contains(&q.id))
        .collect();
    if incorrect_qs.is_empty() {
        return Err("No incorrect or unanswered questions found in that attempt!".to_string());
    }

    let new_quiz_id = Uuid::new_v4().to_string();
    let now = now_iso();
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute(
        "INSERT INTO quizzes (id, title, subject_id, syllabus_node_id, difficulty, language, randomize_order, randomize_options, timer_seconds, mode, source_summary_json, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, '[]', ?11, ?11)",
        params![
            new_quiz_id,
            format!("Retake: {}", orig.quiz.title),
            orig.quiz.subject_id,
            orig.quiz.syllabus_node_id,
            orig.quiz.difficulty,
            orig.quiz.language,
            if orig.quiz.randomize_order { 1 } else { 0 },
            if orig.quiz.randomize_options { 1 } else { 0 },
            orig.quiz.timer_seconds,
            orig.quiz.mode,
            now
        ],
    )
    .map_err(|e| e.to_string())?;

    for (idx, q) in incorrect_qs.iter().enumerate() {
        tx.execute(
            "INSERT INTO quiz_questions (id, quiz_id, question_index, question_type, question_text, options_json, correct_answer, explanation, source_type, source_id, source_title, source_excerpt, page_number, start_ms, verified_against_source)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)",
            params![
                Uuid::new_v4().to_string(),
                new_quiz_id,
                idx as i64,
                q.question_type,
                q.question_text,
                serde_json::to_string(&q.options).unwrap_or_else(|_| "[]".to_string()),
                q.correct_answer,
                q.explanation,
                q.source_type,
                q.source_id,
                q.source_title,
                q.source_excerpt,
                q.page_number,
                q.start_ms,
                if q.verified_against_source { 1 } else { 0 }
            ],
        )
        .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    get_quiz_detail(conn, &new_quiz_id)
}

pub fn delete_quiz(conn: &Connection, quiz_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a quiz requires confirmation".to_string());
    }
    conn.execute("DELETE FROM quizzes WHERE id = ?1", params![quiz_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

// ================================ REVISION MATERIALS & GOALS ================================

pub fn save_revision_material(
    conn: &Connection,
    material_type: &str,
    title: &str,
    content: &str,
    language: &str,
    subject_id: Option<&str>,
    syllabus_node_id: Option<&str>,
    source_refs_json: &str,
    is_draft: bool,
) -> Result<RevisionMaterialRecord, String> {
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO revision_materials
         (id, material_type, title, content, language, subject_id, syllabus_node_id, source_refs_json, is_draft, saved_note_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, NULL, ?10, ?10)",
        params![
            id,
            material_type.trim(),
            title.trim(),
            content,
            language.trim(),
            subject_id.map(str::trim).filter(|s| !s.is_empty()),
            syllabus_node_id.map(str::trim).filter(|s| !s.is_empty()),
            source_refs_json,
            if is_draft { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| format!("Failed saving revision material: {e}"))?;
    get_revision_material_by_id(conn, &id)
}

pub fn get_revision_material_by_id(conn: &Connection, id: &str) -> Result<RevisionMaterialRecord, String> {
    conn.query_row(
        "SELECT id, material_type, title, content, language, subject_id, syllabus_node_id, source_refs_json, is_draft, saved_note_id, created_at, updated_at
         FROM revision_materials WHERE id = ?1",
        params![id.trim()],
        |r| {
            Ok(RevisionMaterialRecord {
                id: r.get(0)?,
                material_type: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                language: r.get(4)?,
                subject_id: r.get(5)?,
                syllabus_node_id: r.get(6)?,
                source_refs_json: r.get(7)?,
                is_draft: r.get::<_, i64>(8)? != 0,
                saved_note_id: r.get(9)?,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        },
    )
    .map_err(|e| format!("Revision material not found: {e}"))
}

pub fn update_revision_material(
    conn: &Connection,
    id: &str,
    title: &str,
    content: &str,
    is_draft: Option<bool>,
    saved_note_id: Option<&str>,
) -> Result<RevisionMaterialRecord, String> {
    let now = now_iso();
    conn.execute(
        "UPDATE revision_materials
         SET title = ?1, content = ?2, is_draft = COALESCE(?3, is_draft),
             saved_note_id = COALESCE(?4, saved_note_id), updated_at = ?5
         WHERE id = ?6",
        params![
            title.trim(),
            content,
            is_draft.map(|b| if b { 1 } else { 0 }),
            saved_note_id.map(str::trim).filter(|s| !s.is_empty()),
            now,
            id.trim()
        ],
    )
    .map_err(|e| e.to_string())?;
    get_revision_material_by_id(conn, id)
}

pub fn list_revision_materials(conn: &Connection, subject_id: Option<&str>) -> Result<Vec<RevisionMaterialRecord>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT id, material_type, title, content, language, subject_id, syllabus_node_id, source_refs_json, is_draft, saved_note_id, created_at, updated_at
             FROM revision_materials WHERE (?1 IS NULL OR subject_id = ?1) ORDER BY updated_at DESC LIMIT 60",
        )
        .map_err(|e| e.to_string())?;
    let sid = subject_id.map(str::trim).filter(|s| !s.is_empty());
    let rows = stmt
        .query_map(params![sid], |r| {
            Ok(RevisionMaterialRecord {
                id: r.get(0)?,
                material_type: r.get(1)?,
                title: r.get(2)?,
                content: r.get(3)?,
                language: r.get(4)?,
                subject_id: r.get(5)?,
                syllabus_node_id: r.get(6)?,
                source_refs_json: r.get(7)?,
                is_draft: r.get::<_, i64>(8)? != 0,
                saved_note_id: r.get(9)?,
                created_at: r.get(10)?,
                updated_at: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn delete_revision_material(conn: &Connection, id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting revision material requires confirmation".to_string());
    }
    conn.execute("DELETE FROM revision_materials WHERE id = ?1", params![id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn upsert_study_goal(
    conn: &Connection,
    subject_id: Option<&str>,
    title: &str,
    daily_review_target: i64,
    daily_minutes_target: i64,
    weekly_minutes_target: i64,
) -> Result<StudyGoalRecord, String> {
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO study_goals (id, subject_id, title, daily_review_target, daily_minutes_target, weekly_minutes_target, is_active, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 1, ?7, ?7)",
        params![
            id,
            subject_id.map(str::trim).filter(|s| !s.is_empty()),
            title.trim(),
            daily_review_target.max(1),
            daily_minutes_target.max(5),
            weekly_minutes_target.max(15),
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(StudyGoalRecord {
        id,
        subject_id: subject_id.map(|s| s.to_string()),
        title: title.trim().to_string(),
        daily_review_target: daily_review_target.max(1),
        daily_minutes_target: daily_minutes_target.max(5),
        weekly_minutes_target: weekly_minutes_target.max(15),
        is_active: true,
        created_at: now.clone(),
        updated_at: now,
    })
}

pub fn list_study_goals(conn: &Connection) -> Result<Vec<StudyGoalRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, subject_id, title, daily_review_target, daily_minutes_target, weekly_minutes_target, is_active, created_at, updated_at FROM study_goals ORDER BY updated_at DESC LIMIT 20")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(StudyGoalRecord {
                id: r.get(0)?,
                subject_id: r.get(1)?,
                title: r.get(2)?,
                daily_review_target: r.get(3)?,
                daily_minutes_target: r.get(4)?,
                weekly_minutes_target: r.get(5)?,
                is_active: r.get::<_, i64>(6)? != 0,
                created_at: r.get(7)?,
                updated_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

// ================================ DASHBOARD & ANALYTICS ================================

fn build_weekly_activity(conn: &Connection, now_utc: DateTime<Utc>, tz_offset_mins: i32) -> Vec<DailyActivityPoint> {
    let (today_start_utc, _, _) = local_day_bounds_utc(now_utc, tz_offset_mins);
    let fixed = FixedOffset::east_opt(tz_offset_mins.clamp(-840, 840) * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());

    let mut out = Vec::new();
    for d in (0..7).rev() {
        let day_start = today_start_utc - Duration::days(d);
        let day_end = day_start + Duration::days(1);
        let label = day_start.with_timezone(&fixed).format("%Y-%m-%d").to_string();

        let rev_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcard_review_history WHERE reviewed_at >= ?1 AND reviewed_at < ?2",
                params![day_start.to_rfc3339(), day_end.to_rfc3339()],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let secs: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(active_seconds), 0) FROM study_sessions WHERE started_at >= ?1 AND started_at < ?2",
                params![day_start.to_rfc3339(), day_end.to_rfc3339()],
                |r| r.get(0),
            )
            .unwrap_or(0);

        out.push(DailyActivityPoint {
            date: label,
            reviews_count: rev_count,
            study_minutes: (secs as f64 / 60.0).round() as i64,
        });
    }
    out
}

fn build_subject_progress(conn: &Connection, now_utc: DateTime<Utc>, day_end_iso: &str) -> Vec<SubjectProgressItem> {
    let subjects = list_subjects(conn).unwrap_or_default();
    let mut items = Vec::new();

    for subj in subjects {
        let total_cards: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcards WHERE subject_id = ?1 AND deleted_at IS NULL AND is_archived = 0 AND is_draft = 0",
                params![subj.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let mastered_cards: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcards WHERE subject_id = ?1 AND deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state = 'review' AND stability >= 7.0",
                params![subj.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let due_cards: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcards WHERE subject_id = ?1 AND deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state != 'suspended' AND due_at <= ?2",
                params![subj.id, day_end_iso],
                |r| r.get(0),
            )
            .unwrap_or(0);

        let quiz_acc: Option<f64> = conn
            .query_row(
                "SELECT AVG(CAST(qans.is_correct AS REAL)) * 100.0
                 FROM quiz_answers qans
                 JOIN quiz_questions qq ON qq.id = qans.question_id
                 JOIN quizzes q ON q.id = qq.quiz_id
                 WHERE q.subject_id = ?1",
                params![subj.id],
                |r| r.get(0),
            )
            .optional()
            .unwrap_or(None);

        // Real mean FSRS retrievability across reviewed cards in this subject
        let mut stmt = conn
            .prepare("SELECT stability, last_reviewed_at FROM flashcards WHERE subject_id = ?1 AND deleted_at IS NULL AND reps > 0 AND last_reviewed_at IS NOT NULL")
            .ok();
        let mut ret_sum = 0.0;
        let mut ret_n = 0usize;
        if let Some(ref mut st) = stmt {
            if let Ok(rows) = st.query_map(params![subj.id], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?))) {
                for pair in rows.filter_map(Result::ok) {
                    if let Ok(dt) = DateTime::parse_from_rfc3339(&pair.1) {
                        let elapsed = (now_utc - dt.with_timezone(&Utc)).num_seconds().max(0) as f64 / 86400.0;
                        ret_sum += compute_retrievability(elapsed, pair.0) * 100.0;
                        ret_n += 1;
                    }
                }
            }
        }

        items.push(SubjectProgressItem {
            subject_id: subj.id,
            subject_name: subj.name,
            total_cards,
            mastered_cards,
            due_cards,
            quiz_accuracy_pct: quiz_acc.map(|v| (v * 10.0).round() / 10.0),
            estimated_retention_pct: if ret_n > 0 {
                Some(((ret_sum / ret_n as f64) * 10.0).round() / 10.0)
            } else {
                None
            },
        });
    }
    items
}

pub fn get_study_dashboard(conn: &Connection, tz_offset_mins: i32) -> Result<StudyDashboardData, String> {
    let now_utc = Utc::now();
    let (day_start_utc, day_end_utc, local_date) = local_day_bounds_utc(now_utc, tz_offset_mins);
    let now_iso_str = now_utc.to_rfc3339();
    let start_iso = day_start_utc.to_rfc3339();
    let end_iso = day_end_utc.to_rfc3339();

    let due_today_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state != 'suspended' AND state != 'new' AND due_at <= ?1",
            params![end_iso],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let overdue_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state != 'suspended' AND state != 'new' AND due_at < ?1",
            params![now_iso_str],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let new_cards_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state = 'new'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let completed_reviews_today: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcard_review_history WHERE reviewed_at >= ?1 AND reviewed_at < ?2",
            params![start_iso, end_iso],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let study_seconds_today: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(active_seconds), 0) FROM study_sessions WHERE started_at >= ?1 AND started_at < ?2",
            params![start_iso, end_iso],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let total_active_cards: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let draft_cards_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_draft = 1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let weekly_activity = build_weekly_activity(conn, now_utc, tz_offset_mins);
    let subject_progress = build_subject_progress(conn, now_utc, &end_iso);

    let mut topic_stmt = conn
        .prepare(
            "SELECT id, title, status FROM syllabus_nodes WHERE level_type IN ('chapter', 'topic') ORDER BY sort_order ASC LIMIT 25",
        )
        .map_err(|e| e.to_string())?;
    let topic_progress: Vec<TopicProgressItem> = topic_stmt
        .query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .map(|(nid, title, status)| {
            let tc: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM flashcards WHERE syllabus_node_id = ?1 AND deleted_at IS NULL AND is_draft = 0",
                    params![nid],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            let dc: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM flashcards WHERE syllabus_node_id = ?1 AND deleted_at IS NULL AND is_draft = 0 AND due_at <= ?2",
                    params![nid, end_iso],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            TopicProgressItem {
                syllabus_node_id: nid,
                title,
                status,
                total_cards: tc,
                due_cards: dc,
            }
        })
        .collect();

    let fixed = FixedOffset::east_opt(tz_offset_mins.clamp(-840, 840) * 60)
        .unwrap_or_else(|| FixedOffset::east_opt(0).unwrap());
    let mut upcoming_workload = Vec::new();
    for d in 0..7 {
        let ws = day_start_utc + Duration::days(d);
        let we = ws + Duration::days(1);
        let cnt: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state != 'suspended' AND due_at >= ?1 AND due_at < ?2",
                params![ws.to_rfc3339(), we.to_rfc3339()],
                |r| r.get(0),
            )
            .unwrap_or(0);
        upcoming_workload.push(UpcomingWorkloadPoint {
            date: ws.with_timezone(&fixed).format("%Y-%m-%d").to_string(),
            due_count: cnt,
        });
    }

    let mut ret_stmt = conn
        .prepare("SELECT stability, last_reviewed_at FROM flashcards WHERE deleted_at IS NULL AND reps > 0 AND last_reviewed_at IS NOT NULL")
        .map_err(|e| e.to_string())?;
    let mut ret_sum = 0.0;
    let mut ret_n = 0usize;
    for pair in ret_stmt
        .query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
    {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&pair.1) {
            let elapsed = (now_utc - dt.with_timezone(&Utc)).num_seconds().max(0) as f64 / 86400.0;
            ret_sum += compute_retrievability(elapsed, pair.0) * 100.0;
            ret_n += 1;
        }
    }

    Ok(StudyDashboardData {
        local_date,
        due_today_count,
        new_cards_count,
        overdue_count,
        completed_reviews_today,
        study_seconds_today,
        total_active_cards,
        draft_cards_count,
        weekly_activity,
        subject_progress,
        topic_progress,
        upcoming_workload,
        estimated_retention_pct: if ret_n > 0 {
            Some(((ret_sum / ret_n as f64) * 10.0).round() / 10.0)
        } else {
            None
        },
    })
}

pub fn get_study_analytics(conn: &Connection, tz_offset_mins: i32) -> Result<StudyAnalyticsData, String> {
    let dash = get_study_dashboard(conn, tz_offset_mins)?;
    let weekly_minutes: i64 = dash.weekly_activity.iter().map(|p| p.study_minutes).sum();
    let denom = dash.due_today_count + dash.completed_reviews_today;
    let completion_rate = if denom > 0 {
        Some(((dash.completed_reviews_today as f64 / denom as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let overall_quiz_acc: Option<f64> = conn
        .query_row("SELECT AVG(CAST(is_correct AS REAL)) * 100.0 FROM quiz_answers", [], |r| r.get(0))
        .optional()
        .unwrap_or(None)
        .map(|v: f64| (v * 10.0).round() / 10.0);

    let mut weak_topics = Vec::new();
    for sp in &dash.subject_progress {
        let lapses: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(lapses), 0) FROM flashcards WHERE subject_id = ?1 AND deleted_at IS NULL",
                params![sp.subject_id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        let low_acc = sp.quiz_accuracy_pct.map(|a| a < 65.0).unwrap_or(false);
        if low_acc || lapses >= 2 {
            weak_topics.push(WeakTopicItem {
                label: sp.subject_name.clone(),
                quiz_accuracy_pct: sp.quiz_accuracy_pct,
                lapses_count: lapses,
            });
        }
    }

    let mut rep_stmt = conn
        .prepare(
            "SELECT qq.id, qq.quiz_id, qq.question_text, COUNT(*) AS wc, qq.source_title
             FROM quiz_answers qa
             JOIN quiz_questions qq ON qq.id = qa.question_id
             WHERE qa.is_correct = 0
             GROUP BY qq.id
             HAVING wc >= 2
             ORDER BY wc DESC LIMIT 15",
        )
        .map_err(|e| e.to_string())?;
    let repeatedly_incorrect: Vec<RepeatedWrongQuestionItem> = rep_stmt
        .query_map([], |r| {
            Ok(RepeatedWrongQuestionItem {
                question_id: r.get(0)?,
                quiz_id: r.get(1)?,
                question_text: r.get(2)?,
                wrong_count: r.get(3)?,
                source_title: r.get(4)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(StudyAnalyticsData {
        daily_study_minutes: (dash.study_seconds_today as f64 / 60.0).round() as i64,
        weekly_study_minutes: weekly_minutes,
        due_now_count: dash.due_today_count,
        completed_today_count: dash.completed_reviews_today,
        review_completion_rate_pct: completion_rate,
        overall_quiz_accuracy_pct: overall_quiz_acc,
        estimated_retention_pct: dash.estimated_retention_pct,
        disclaimer: "Quiz Accuracy measures recorded quiz answers only; Long-Term Retention is an FSRS mathematical estimate across reviewed cards and does not claim mastery from a single quiz.".to_string(),
        subject_progress: dash.subject_progress,
        weak_topics,
        repeatedly_incorrect,
        weekly_activity: dash.weekly_activity,
        recent_attempts: list_quiz_attempts(conn, None)?,
    })
}
