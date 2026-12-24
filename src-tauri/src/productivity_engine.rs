use crate::notes_engine::now_iso;
use crate::srs_fsrs::local_day_bounds_utc;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

// ================================ DATA MODELS ================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct SubtaskRecord {
    pub id: String,
    pub task_id: String,
    pub title: String,
    pub is_completed: bool,
    pub sort_order: i64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TaskRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub priority: String,
    pub status: String,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub completed_at: Option<String>,
    pub estimated_mins: i64,
    pub actual_mins: i64,
    pub tags_csv: String,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub linked_note_id: Option<String>,
    pub linked_research_project_id: Option<String>,
    pub recurrence_rule: Option<String>,
    pub is_draft: bool,
    pub is_archived: bool,
    pub deleted_at: Option<String>,
    pub is_overdue: bool,
    pub subtasks: Vec<SubtaskRecord>,
    pub dependency_ids: Vec<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CreateTaskInput {
    pub title: String,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub status: Option<String>,
    pub start_date: Option<String>,
    pub due_date: Option<String>,
    pub estimated_mins: Option<i64>,
    pub tags_csv: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub linked_note_id: Option<String>,
    pub linked_research_project_id: Option<String>,
    pub recurrence_rule: Option<String>,
    pub is_draft: Option<bool>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TaskSearchFilter {
    pub query: Option<String>,
    pub status: Option<String>,
    pub priority: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub include_drafts: Option<bool>,
    pub drafts_only: Option<bool>,
    pub include_archived: Option<bool>,
    pub include_deleted: Option<bool>,
    pub limit: Option<usize>,
    pub offset: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectMilestoneRecord {
    pub id: String,
    pub project_id: String,
    pub title: String,
    pub due_date: Option<String>,
    pub is_completed: bool,
    pub completed_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectLinkItem {
    pub id: String,
    pub entity_type: String,
    pub entity_id: String,
    pub title: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectRecord {
    pub id: String,
    pub name: String,
    pub description: String,
    pub objective: String,
    pub start_date: Option<String>,
    pub target_date: Option<String>,
    pub status: String,
    pub priority: String,
    pub linked_goal_id: Option<String>,
    pub linked_research_project_id: Option<String>,
    pub total_tasks: i64,
    pub completed_tasks: i64,
    pub total_milestones: i64,
    pub completed_milestones: i64,
    pub progress_pct: f64,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProjectDetail {
    pub project: ProjectRecord,
    pub tasks: Vec<TaskRecord>,
    pub milestones: Vec<ProjectMilestoneRecord>,
    pub links: Vec<ProjectLinkItem>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GoalMilestoneRecord {
    pub id: String,
    pub goal_id: String,
    pub title: String,
    pub target_date: Option<String>,
    pub is_completed: bool,
    pub completed_at: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct GoalRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub category: String,
    pub horizon: String,
    pub target_metric: String,
    pub current_value: f64,
    pub target_value: f64,
    pub target_date: Option<String>,
    pub status: String,
    pub success_criteria: String,
    pub linked_note_id: Option<String>,
    pub linked_concept_id: Option<String>,
    pub confirmed_complete: bool,
    pub progress_pct: f64,
    pub milestones: Vec<GoalMilestoneRecord>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CalendarEventRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub event_type: String,
    pub start_at: String,
    pub end_at: String,
    pub is_all_day: bool,
    pub recurrence_rule: Option<String>,
    pub timezone_offset_mins: i32,
    pub linked_task_id: Option<String>,
    pub linked_project_id: Option<String>,
    pub has_conflict: bool,
    pub item_kind: String, // "event" | "task_due" | "milestone" | "study_session"
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct HabitRecord {
    pub id: String,
    pub title: String,
    pub description: String,
    pub habit_kind: String,
    pub frequency: String,
    pub target_per_week: i64,
    pub status: String,
    pub current_streak: i64,
    pub logs_last_7_days: i64,
    pub completion_rate_30d_pct: f64,
    pub recent_dates: Vec<String>,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ReminderRecord {
    pub id: String,
    pub target_type: String,
    pub target_id: Option<String>,
    pub title: String,
    pub remind_at: String,
    pub snoozed_until: Option<String>,
    pub status: String,
    pub timezone_offset_mins: i32,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct FocusSessionRecord {
    pub id: String,
    pub task_id: Option<String>,
    pub project_id: Option<String>,
    pub goal_id: Option<String>,
    pub title: String,
    pub status: String,
    pub started_at: String,
    pub last_resumed_at: Option<String>,
    pub paused_at: Option<String>,
    pub completed_at: Option<String>,
    pub active_seconds: i64,
    pub notes: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DailyPlanRecord {
    pub plan_date: String,
    pub priorities: Vec<String>,
    pub time_blocks_json: String,
    pub eod_review: String,
    pub is_approved: bool,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct DailyPlannerView {
    pub plan_date: String,
    pub today_tasks: Vec<TaskRecord>,
    pub overdue_tasks: Vec<TaskRecord>,
    pub events: Vec<CalendarEventRecord>,
    pub due_reminders: Vec<ReminderRecord>,
    pub study_revisions_due: i64,
    pub plan: DailyPlanRecord,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProductivityAuditRecord {
    pub id: String,
    pub action_type: String,
    pub entity_type: String,
    pub entity_id: String,
    pub details_json: String,
    pub created_at: String,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ProductivityDashboardData {
    pub local_date: String,
    pub open_tasks_count: i64,
    pub completed_tasks_count: i64,
    pub overdue_tasks_count: i64,
    pub draft_tasks_count: i64,
    pub task_completion_rate_pct: Option<f64>,
    pub scheduled_minutes_total: i64,
    pub tracked_active_minutes_total: i64,
    pub estimated_task_minutes_open: i64,
    pub actual_task_minutes_logged: i64,
    pub active_projects: Vec<ProjectRecord>,
    pub goals: Vec<GoalRecord>,
    pub habits: Vec<HabitRecord>,
    pub upcoming_events: Vec<CalendarEventRecord>,
    pub recent_history: Vec<ProductivityAuditRecord>,
}

// ================================ AUDIT & DATE HELPERS ================================

pub fn log_productivity_history(
    conn: &Connection,
    action_type: &str,
    entity_type: &str,
    entity_id: &str,
    details: serde_json::Value,
) {
    let _ = conn.execute(
        "INSERT INTO productivity_history (id, action_type, entity_type, entity_id, details_json, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            Uuid::new_v4().to_string(),
            action_type,
            entity_type,
            entity_id,
            details.to_string(),
            now_iso()
        ],
    );
}

fn shift_iso_by_recurrence(iso: &str, rule: &str) -> Option<String> {
    let dt = DateTime::parse_from_rfc3339(iso).ok()?.with_timezone(&Utc);
    let next = match rule.trim().to_lowercase().as_str() {
        "daily" => dt + Duration::days(1),
        "weekly" => dt + Duration::days(7),
        "monthly" => dt + Duration::days(30),
        _ => return None,
    };
    Some(next.to_rfc3339())
}

// ================================ TASK ENGINE ================================

fn load_task_subtasks_and_deps(
    conn: &Connection,
    task_id: &str,
) -> (Vec<SubtaskRecord>, Vec<String>) {
    let subtasks = conn
        .prepare("SELECT id, task_id, title, is_completed, sort_order FROM task_subtasks WHERE task_id = ?1 ORDER BY sort_order ASC, created_at ASC")
        .ok()
        .map(|mut st| {
            st.query_map(params![task_id], |r| {
                Ok(SubtaskRecord {
                    id: r.get(0)?,
                    task_id: r.get(1)?,
                    title: r.get(2)?,
                    is_completed: r.get::<_, i64>(3)? != 0,
                    sort_order: r.get(4)?,
                })
            })
            .ok()
            .map(|rows| rows.filter_map(Result::ok).collect())
            .unwrap_or_default()
        })
        .unwrap_or_default();

    let deps = conn
        .prepare("SELECT depends_on_task_id FROM task_dependencies WHERE task_id = ?1")
        .ok()
        .map(|mut st| {
            st.query_map(params![task_id], |r| r.get::<_, String>(0))
                .ok()
                .map(|rows| rows.filter_map(Result::ok).collect())
                .unwrap_or_default()
        })
        .unwrap_or_default();

    (subtasks, deps)
}

pub fn get_task_by_id(conn: &Connection, task_id: &str) -> Result<TaskRecord, String> {
    let now_utc = Utc::now();
    let row = conn
        .query_row(
            "SELECT id, title, description, priority, status, start_date, due_date, completed_at,
                    estimated_mins, actual_mins, tags_csv, project_id, goal_id, linked_note_id,
                    linked_research_project_id, recurrence_rule, is_draft, is_archived, deleted_at, created_at, updated_at
             FROM tasks WHERE id = ?1",
            params![task_id.trim()],
            |r| {
                let due: Option<String> = r.get(6)?;
                let status: String = r.get(4)?;
                let is_overdue = match due.as_deref().and_then(|d| DateTime::parse_from_rfc3339(d).ok()) {
                    Some(ddt) if !matches!(status.as_str(), "completed" | "cancelled") => {
                        ddt.with_timezone(&Utc) < now_utc
                    }
                    _ => false,
                };
                Ok(TaskRecord {
                    id: r.get(0)?,
                    title: r.get(1)?,
                    description: r.get(2)?,
                    priority: r.get(3)?,
                    status,
                    start_date: r.get(5)?,
                    due_date: due,
                    completed_at: r.get(7)?,
                    estimated_mins: r.get(8)?,
                    actual_mins: r.get(9)?,
                    tags_csv: r.get(10)?,
                    project_id: r.get(11)?,
                    goal_id: r.get(12)?,
                    linked_note_id: r.get(13)?,
                    linked_research_project_id: r.get(14)?,
                    recurrence_rule: r.get(15)?,
                    is_draft: r.get::<_, i64>(16)? != 0,
                    is_archived: r.get::<_, i64>(17)? != 0,
                    deleted_at: r.get(18)?,
                    is_overdue,
                    subtasks: Vec::new(),
                    dependency_ids: Vec::new(),
                    created_at: r.get(19)?,
                    updated_at: r.get(20)?,
                })
            },
        )
        .map_err(|e| format!("Task not found: {e}"))?;

    let (subtasks, deps) = load_task_subtasks_and_deps(conn, &row.id);
    Ok(TaskRecord {
        subtasks,
        dependency_ids: deps,
        ..row
    })
}

pub fn create_task(conn: &Connection, input: CreateTaskInput) -> Result<TaskRecord, String> {
    let clean = input.title.trim();
    if clean.is_empty() {
        return Err("Task title cannot be empty".to_string());
    }
    let prio = match input.priority.as_deref().unwrap_or("medium").trim().to_lowercase().as_str() {
        "low" | "medium" | "high" | "critical" => input.priority.as_deref().unwrap_or("medium").trim().to_lowercase(),
        other => return Err(format!("Invalid priority '{other}'")),
    };
    let status = match input.status.as_deref().unwrap_or("inbox").trim().to_lowercase().as_str() {
        "inbox" | "next" | "in_progress" | "waiting" | "cancelled" => {
            input.status.as_deref().unwrap_or("inbox").trim().to_lowercase()
        }
        "completed" => return Err("New tasks cannot start completed without user completion action.".to_string()),
        other => return Err(format!("Invalid status '{other}'")),
    };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO tasks
         (id, title, description, priority, status, start_date, due_date, completed_at, estimated_mins, actual_mins,
          tags_csv, project_id, goal_id, linked_note_id, linked_research_project_id, recurrence_rule,
          is_draft, is_archived, deleted_at, sort_order, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, NULL, ?8, 0, ?9, ?10, ?11, ?12, ?13, ?14, ?15, 0, NULL, 0, ?16, ?16)",
        params![
            id,
            clean,
            input.description.as_deref().unwrap_or("").trim(),
            prio,
            status,
            input.start_date.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.due_date.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.estimated_mins.unwrap_or(0).max(0),
            input.tags_csv.as_deref().unwrap_or("").trim(),
            input.project_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.goal_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.linked_note_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.linked_research_project_id.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            input.recurrence_rule.as_deref().map(str::trim).filter(|s| !s.is_empty()),
            if input.is_draft.unwrap_or(false) { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| format!("Failed creating task: {e}"))?;
    log_productivity_history(conn, "create_task", "task", &id, serde_json::json!({ "title": clean }));
    get_task_by_id(conn, &id)
}

pub fn update_task(
    conn: &Connection,
    task_id: &str,
    title: &str,
    description: &str,
    priority: &str,
    due_date: Option<&str>,
    estimated_mins: i64,
    tags_csv: &str,
    project_id: Option<&str>,
    goal_id: Option<&str>,
    recurrence_rule: Option<&str>,
) -> Result<TaskRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Task title cannot be empty".to_string());
    }
    conn.execute(
        "UPDATE tasks
         SET title = ?1, description = ?2, priority = ?3, due_date = ?4, estimated_mins = ?5,
             tags_csv = ?6, project_id = ?7, goal_id = ?8, recurrence_rule = ?9, updated_at = ?10
         WHERE id = ?11",
        params![
            clean,
            description.trim(),
            priority.trim().to_lowercase(),
            due_date.map(str::trim).filter(|s| !s.is_empty()),
            estimated_mins.max(0),
            tags_csv.trim(),
            project_id.map(str::trim).filter(|s| !s.is_empty()),
            goal_id.map(str::trim).filter(|s| !s.is_empty()),
            recurrence_rule.map(str::trim).filter(|s| !s.is_empty()),
            now_iso(),
            task_id.trim()
        ],
    )
    .map_err(|e| e.to_string())?;
    get_task_by_id(conn, task_id)
}

pub fn set_task_status(
    conn: &Connection,
    task_id: &str,
    new_status: &str,
) -> Result<TaskRecord, String> {
    let st = new_status.trim().to_lowercase();
    if !matches!(st.as_str(), "inbox" | "next" | "in_progress" | "waiting" | "completed" | "cancelled") {
        return Err(format!("Invalid task status '{st}'"));
    }
    let existing = get_task_by_id(conn, task_id)?;
    let now = now_iso();

    if st == "completed" {
        // Check unfinished blocking dependencies
        let open_blockers: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM task_dependencies td
                 JOIN tasks dep ON dep.id = td.depends_on_task_id
                 WHERE td.task_id = ?1 AND dep.status != 'completed' AND dep.deleted_at IS NULL",
                params![existing.id],
                |r| r.get(0),
            )
            .unwrap_or(0);
        if open_blockers > 0 {
            return Err("BLOCKED_BY_DEPENDENCY: Complete prerequisite tasks before marking this task completed.".to_string());
        }
        conn.execute(
            "UPDATE tasks SET status = 'completed', completed_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now, existing.id],
        )
        .map_err(|e| e.to_string())?;

        // Spawn next occurrence cleanly for recurring tasks
        if let Some(rule) = existing.recurrence_rule.as_deref().filter(|r| matches!(*r, "daily" | "weekly" | "monthly")) {
            let next_due = existing
                .due_date
                .as_deref()
                .and_then(|d| shift_iso_by_recurrence(d, rule))
                .or_else(|| shift_iso_by_recurrence(&now, rule));
            let _ = create_task(
                conn,
                CreateTaskInput {
                    title: existing.title.clone(),
                    description: Some(existing.description.clone()),
                    priority: Some(existing.priority.clone()),
                    status: Some("next".to_string()),
                    start_date: None,
                    due_date: next_due,
                    estimated_mins: Some(existing.estimated_mins),
                    tags_csv: Some(existing.tags_csv.clone()),
                    project_id: existing.project_id.clone(),
                    goal_id: existing.goal_id.clone(),
                    linked_note_id: existing.linked_note_id.clone(),
                    linked_research_project_id: existing.linked_research_project_id.clone(),
                    recurrence_rule: Some(rule.to_string()),
                    is_draft: Some(false),
                },
            );
        }
    } else {
        conn.execute(
            "UPDATE tasks SET status = ?1, completed_at = NULL, updated_at = ?2 WHERE id = ?3",
            params![st, now, existing.id],
        )
        .map_err(|e| e.to_string())?;
    }

    log_productivity_history(
        conn,
        "task_status_changed",
        "task",
        &existing.id,
        serde_json::json!({ "from": existing.status, "to": st }),
    );
    get_task_by_id(conn, &existing.id)
}

pub fn approve_draft_task(conn: &Connection, task_id: &str) -> Result<TaskRecord, String> {
    conn.execute(
        "UPDATE tasks SET is_draft = 0, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), task_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    log_productivity_history(conn, "approve_draft_task", "task", task_id.trim(), serde_json::json!({}));
    get_task_by_id(conn, task_id)
}

pub fn delete_task(conn: &Connection, task_id: &str, permanent: bool, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a task requires explicit confirmation".to_string());
    }
    if permanent {
        conn.execute("DELETE FROM tasks WHERE id = ?1", params![task_id.trim()])
            .map_err(|e| e.to_string())?;
    } else {
        conn.execute(
            "UPDATE tasks SET deleted_at = ?1, updated_at = ?1 WHERE id = ?2",
            params![now_iso(), task_id.trim()],
        )
        .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn add_subtask(conn: &Connection, task_id: &str, title: &str) -> Result<TaskRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Subtask title cannot be empty".to_string());
    }
    conn.execute(
        "INSERT INTO task_subtasks (id, task_id, title, is_completed, sort_order, created_at) VALUES (?1, ?2, ?3, 0, 0, ?4)",
        params![Uuid::new_v4().to_string(), task_id.trim(), clean, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    get_task_by_id(conn, task_id)
}

pub fn toggle_subtask(conn: &Connection, subtask_id: &str) -> Result<TaskRecord, String> {
    let task_id: String = conn
        .query_row("SELECT task_id FROM task_subtasks WHERE id = ?1", params![subtask_id.trim()], |r| r.get(0))
        .map_err(|e| format!("Subtask not found: {e}"))?;
    conn.execute(
        "UPDATE task_subtasks SET is_completed = CASE WHEN is_completed = 1 THEN 0 ELSE 1 END WHERE id = ?1",
        params![subtask_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_task_by_id(conn, &task_id)
}

pub fn add_task_dependency(conn: &Connection, task_id: &str, depends_on_task_id: &str) -> Result<TaskRecord, String> {
    conn.execute(
        "INSERT OR IGNORE INTO task_dependencies (id, task_id, depends_on_task_id, created_at) VALUES (?1, ?2, ?3, ?4)",
        params![Uuid::new_v4().to_string(), task_id.trim(), depends_on_task_id.trim(), now_iso()],
    )
    .map_err(|e| format!("Failed adding task dependency: {e}"))?;
    get_task_by_id(conn, task_id)
}

pub fn search_tasks(conn: &Connection, f: &TaskSearchFilter) -> Result<Vec<TaskRecord>, String> {
    let q = f.query.as_deref().map(str::trim).unwrap_or("");
    let st = f.status.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let pr = f.priority.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let pid = f.project_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let gid = f.goal_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
    let inc_drafts = if f.include_drafts.unwrap_or(true) { 1 } else { 0 };
    let drafts_only = if f.drafts_only.unwrap_or(false) { 1 } else { 0 };
    let inc_arch = if f.include_archived.unwrap_or(false) { 1 } else { 0 };
    let inc_del = if f.include_deleted.unwrap_or(false) { 1 } else { 0 };
    let limit = f.limit.unwrap_or(80).clamp(1, 200) as i64;
    let offset = f.offset.unwrap_or(0) as i64;

    let ids: Vec<String> = if !q.is_empty() {
        let fts_q = format!("\"{}\"*", q.replace('"', "\"\""));
        let mut stmt = conn
            .prepare(
                "SELECT t.id FROM tasks t
                 JOIN tasks_fts f ON f.task_id = t.id
                 WHERE tasks_fts MATCH ?1
                   AND (?2 = 1 OR t.deleted_at IS NULL)
                   AND (?3 = 1 OR t.is_archived = 0)
                   AND (?4 = 1 OR t.is_draft = 0)
                   AND (?5 = 0 OR t.is_draft = 1)
                   AND (?6 IS NULL OR t.status = ?6)
                   AND (?7 IS NULL OR t.priority = ?7)
                   AND (?8 IS NULL OR t.project_id = ?8)
                   AND (?9 IS NULL OR t.goal_id = ?9)
                 ORDER BY t.sort_order ASC, t.due_date ASC NULLS LAST, t.updated_at DESC
                 LIMIT ?10 OFFSET ?11",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<String> = stmt
            .query_map(
                params![fts_q, inc_del, inc_arch, inc_drafts, drafts_only, st, pr, pid, gid, limit, offset],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        rows
    } else {
        let mut stmt = conn
            .prepare(
                "SELECT t.id FROM tasks t
                 WHERE (?1 = 1 OR t.deleted_at IS NULL)
                   AND (?2 = 1 OR t.is_archived = 0)
                   AND (?3 = 1 OR t.is_draft = 0)
                   AND (?4 = 0 OR t.is_draft = 1)
                   AND (?5 IS NULL OR t.status = ?5)
                   AND (?6 IS NULL OR t.priority = ?6)
                   AND (?7 IS NULL OR t.project_id = ?7)
                   AND (?8 IS NULL OR t.goal_id = ?8)
                 ORDER BY t.sort_order ASC, t.due_date ASC NULLS LAST, t.updated_at DESC
                 LIMIT ?9 OFFSET ?10",
            )
            .map_err(|e| e.to_string())?;
        let rows: Vec<String> = stmt
            .query_map(
                params![inc_del, inc_arch, inc_drafts, drafts_only, st, pr, pid, gid, limit, offset],
                |r| r.get(0),
            )
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();
        rows
    };

    Ok(ids.into_iter().filter_map(|id| get_task_by_id(conn, &id).ok()).collect())
}

// ================================ PROJECTS & GOALS ================================

pub fn create_project(
    conn: &Connection,
    name: &str,
    description: &str,
    objective: &str,
    target_date: Option<&str>,
    priority: &str,
    linked_goal_id: Option<&str>,
    linked_research_project_id: Option<&str>,
) -> Result<ProjectDetail, String> {
    let clean = name.trim();
    if clean.is_empty() {
        return Err("Project name cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO projects
         (id, name, description, objective, start_date, target_date, status, priority, linked_goal_id, linked_research_project_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'active', ?7, ?8, ?9, ?10, ?10)",
        params![
            id,
            clean,
            description.trim(),
            objective.trim(),
            now,
            target_date.map(str::trim).filter(|s| !s.is_empty()),
            priority.trim().to_lowercase(),
            linked_goal_id.map(str::trim).filter(|s| !s.is_empty()),
            linked_research_project_id.map(str::trim).filter(|s| !s.is_empty()),
            now
        ],
    )
    .map_err(|e| format!("Failed creating project: {e}"))?;
    get_project_detail(conn, &id)
}

fn hydrate_project_row(conn: &Connection, id: &str) -> Result<ProjectRecord, String> {
    let base = conn
        .query_row(
            "SELECT id, name, description, objective, start_date, target_date, status, priority, linked_goal_id, linked_research_project_id, created_at, updated_at
             FROM projects WHERE id = ?1",
            params![id],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, Option<String>>(4)?,
                    r.get::<_, Option<String>>(5)?,
                    r.get::<_, String>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, Option<String>>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, String>(11)?,
                ))
            },
        )
        .map_err(|e| format!("Project not found: {e}"))?;

    let total_tasks: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND deleted_at IS NULL AND is_draft = 0",
            params![base.0],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let completed_tasks: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE project_id = ?1 AND deleted_at IS NULL AND is_draft = 0 AND status = 'completed'",
            params![base.0],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let total_milestones: i64 = conn
        .query_row("SELECT COUNT(*) FROM project_milestones WHERE project_id = ?1", params![base.0], |r| r.get(0))
        .unwrap_or(0);
    let completed_milestones: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM project_milestones WHERE project_id = ?1 AND is_completed = 1",
            params![base.0],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let denom = total_tasks + total_milestones;
    let progress_pct = if denom > 0 {
        (((completed_tasks + completed_milestones) as f64 / denom as f64) * 1000.0).round() / 10.0
    } else {
        0.0
    };

    Ok(ProjectRecord {
        id: base.0,
        name: base.1,
        description: base.2,
        objective: base.3,
        start_date: base.4,
        target_date: base.5,
        status: base.6,
        priority: base.7,
        linked_goal_id: base.8,
        linked_research_project_id: base.9,
        total_tasks,
        completed_tasks,
        total_milestones,
        completed_milestones,
        progress_pct,
        created_at: base.10,
        updated_at: base.11,
    })
}

pub fn list_projects(conn: &Connection) -> Result<Vec<ProjectRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM projects WHERE status != 'archived' ORDER BY updated_at DESC LIMIT 60")
        .map_err(|e| e.to_string())?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(ids.into_iter().filter_map(|id| hydrate_project_row(conn, &id).ok()).collect())
}

pub fn get_project_detail(conn: &Connection, project_id: &str) -> Result<ProjectDetail, String> {
    let project = hydrate_project_row(conn, project_id.trim())?;
    let tasks = search_tasks(
        conn,
        &TaskSearchFilter {
            query: None,
            status: None,
            priority: None,
            project_id: Some(project.id.clone()),
            goal_id: None,
            include_drafts: Some(true),
            drafts_only: Some(false),
            include_archived: Some(false),
            include_deleted: Some(false),
            limit: Some(120),
            offset: Some(0),
        },
    )?;

    let mut m_stmt = conn
        .prepare("SELECT id, project_id, title, due_date, is_completed, completed_at FROM project_milestones WHERE project_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let milestones = m_stmt
        .query_map(params![project.id], |r| {
            Ok(ProjectMilestoneRecord {
                id: r.get(0)?,
                project_id: r.get(1)?,
                title: r.get(2)?,
                due_date: r.get(3)?,
                is_completed: r.get::<_, i64>(4)? != 0,
                completed_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut l_stmt = conn
        .prepare(
            "SELECT pl.id, pl.entity_type, pl.entity_id,
                    COALESCE(
                        CASE pl.entity_type
                            WHEN 'note' THEN (SELECT title FROM notes WHERE id = pl.entity_id)
                            WHEN 'document' THEN (SELECT title FROM documents WHERE id = pl.entity_id)
                            WHEN 'concept' THEN (SELECT name FROM concepts WHERE id = pl.entity_id)
                            WHEN 'study_session' THEN (SELECT goal_text FROM study_sessions WHERE id = pl.entity_id)
                        END,
                        pl.entity_id
                    )
             FROM project_links pl WHERE pl.project_id = ?1 ORDER BY pl.created_at DESC",
        )
        .map_err(|e| e.to_string())?;
    let links = l_stmt
        .query_map(params![project.id], |r| {
            Ok(ProjectLinkItem {
                id: r.get(0)?,
                entity_type: r.get(1)?,
                entity_id: r.get(2)?,
                title: r.get(3)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(ProjectDetail {
        project,
        tasks,
        milestones,
        links,
    })
}

pub fn add_project_milestone(conn: &Connection, project_id: &str, title: &str, due_date: Option<&str>) -> Result<ProjectDetail, String> {
    conn.execute(
        "INSERT INTO project_milestones (id, project_id, title, due_date, is_completed, completed_at, created_at) VALUES (?1, ?2, ?3, ?4, 0, NULL, ?5)",
        params![Uuid::new_v4().to_string(), project_id.trim(), title.trim(), due_date.map(str::trim).filter(|s| !s.is_empty()), now_iso()],
    )
    .map_err(|e| e.to_string())?;
    get_project_detail(conn, project_id)
}

pub fn toggle_project_milestone(conn: &Connection, milestone_id: &str) -> Result<ProjectDetail, String> {
    let project_id: String = conn
        .query_row("SELECT project_id FROM project_milestones WHERE id = ?1", params![milestone_id.trim()], |r| r.get(0))
        .map_err(|e| format!("Milestone not found: {e}"))?;
    let now = now_iso();
    conn.execute(
        "UPDATE project_milestones SET is_completed = CASE WHEN is_completed = 1 THEN 0 ELSE 1 END, completed_at = CASE WHEN is_completed = 0 THEN ?1 ELSE NULL END WHERE id = ?2",
        params![now, milestone_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_project_detail(conn, &project_id)
}

pub fn link_project_entity(conn: &Connection, project_id: &str, entity_type: &str, entity_id: &str) -> Result<ProjectDetail, String> {
    conn.execute(
        "INSERT OR IGNORE INTO project_links (id, project_id, entity_type, entity_id, created_at) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![Uuid::new_v4().to_string(), project_id.trim(), entity_type.trim(), entity_id.trim(), now_iso()],
    )
    .map_err(|e| e.to_string())?;
    get_project_detail(conn, project_id)
}

pub fn delete_project(conn: &Connection, project_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a project requires confirmation".to_string());
    }
    conn.execute("DELETE FROM projects WHERE id = ?1", params![project_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn create_goal(
    conn: &Connection,
    title: &str,
    description: &str,
    category: &str,
    horizon: &str,
    target_metric: &str,
    target_value: f64,
    target_date: Option<&str>,
    success_criteria: &str,
    linked_note_id: Option<&str>,
    linked_concept_id: Option<&str>,
) -> Result<GoalRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Goal title cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO goals
         (id, title, description, category, horizon, target_metric, current_value, target_value, target_date, status, success_criteria, linked_note_id, linked_concept_id, confirmed_complete, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0.0, ?7, ?8, 'active', ?9, ?10, ?11, 0, ?12, ?12)",
        params![
            id,
            clean,
            description.trim(),
            category.trim().to_lowercase(),
            horizon.trim().to_lowercase(),
            target_metric.trim(),
            target_value.max(1.0),
            target_date.map(str::trim).filter(|s| !s.is_empty()),
            success_criteria.trim(),
            linked_note_id.map(str::trim).filter(|s| !s.is_empty()),
            linked_concept_id.map(str::trim).filter(|s| !s.is_empty()),
            now
        ],
    )
    .map_err(|e| format!("Failed creating goal: {e}"))?;
    get_goal_by_id(conn, &id)
}

pub fn get_goal_by_id(conn: &Connection, goal_id: &str) -> Result<GoalRecord, String> {
    let row = conn
        .query_row(
            "SELECT id, title, description, category, horizon, target_metric, current_value, target_value, target_date, status, success_criteria, linked_note_id, linked_concept_id, confirmed_complete, created_at, updated_at
             FROM goals WHERE id = ?1",
            params![goal_id.trim()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, f64>(6)?,
                    r.get::<_, f64>(7)?,
                    r.get::<_, Option<String>>(8)?,
                    r.get::<_, String>(9)?,
                    r.get::<_, String>(10)?,
                    r.get::<_, Option<String>>(11)?,
                    r.get::<_, Option<String>>(12)?,
                    r.get::<_, i64>(13)? != 0,
                    r.get::<_, String>(14)?,
                    r.get::<_, String>(15)?,
                ))
            },
        )
        .map_err(|e| format!("Goal not found: {e}"))?;

    let mut m_stmt = conn
        .prepare("SELECT id, goal_id, title, target_date, is_completed, completed_at FROM goal_milestones WHERE goal_id = ?1 ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let milestones: Vec<GoalMilestoneRecord> = m_stmt
        .query_map(params![row.0], |r| {
            Ok(GoalMilestoneRecord {
                id: r.get(0)?,
                goal_id: r.get(1)?,
                title: r.get(2)?,
                target_date: r.get(3)?,
                is_completed: r.get::<_, i64>(4)? != 0,
                completed_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let total_t: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks WHERE goal_id = ?1 AND deleted_at IS NULL AND is_draft = 0", params![row.0], |r| r.get(0))
        .unwrap_or(0);
    let done_t: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks WHERE goal_id = ?1 AND deleted_at IS NULL AND is_draft = 0 AND status = 'completed'", params![row.0], |r| r.get(0))
        .unwrap_or(0);
    let total_m = milestones.len() as i64;
    let done_m = milestones.iter().filter(|m| m.is_completed).count() as i64;

    let progress_pct = if total_t + total_m > 0 {
        (((done_t + done_m) as f64 / (total_t + total_m) as f64) * 1000.0).round() / 10.0
    } else if row.7 > 0.0 {
        ((row.6 / row.7) * 1000.0).clamp(0.0, 1000.0).round() / 10.0
    } else {
        0.0
    };

    Ok(GoalRecord {
        id: row.0,
        title: row.1,
        description: row.2,
        category: row.3,
        horizon: row.4,
        target_metric: row.5,
        current_value: row.6,
        target_value: row.7,
        target_date: row.8,
        status: row.9,
        success_criteria: row.10,
        linked_note_id: row.11,
        linked_concept_id: row.12,
        confirmed_complete: row.13,
        progress_pct,
        milestones,
        created_at: row.14,
        updated_at: row.15,
    })
}

pub fn list_goals(conn: &Connection) -> Result<Vec<GoalRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id FROM goals WHERE status != 'archived' ORDER BY updated_at DESC LIMIT 50")
        .map_err(|e| e.to_string())?;
    let ids: Vec<String> = stmt
        .query_map([], |r| r.get(0))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();
    Ok(ids.into_iter().filter_map(|id| get_goal_by_id(conn, &id).ok()).collect())
}

pub fn confirm_goal_completion(
    conn: &Connection,
    goal_id: &str,
    confirm_complete: bool,
) -> Result<GoalRecord, String> {
    if !confirm_complete {
        return Err("Explicit confirmation is required before marking a goal completed.".to_string());
    }
    conn.execute(
        "UPDATE goals SET status = 'completed', confirmed_complete = 1, updated_at = ?1 WHERE id = ?2",
        params![now_iso(), goal_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    log_productivity_history(conn, "goal_completed", "goal", goal_id.trim(), serde_json::json!({}));
    get_goal_by_id(conn, goal_id)
}

pub fn add_goal_milestone(conn: &Connection, goal_id: &str, title: &str, target_date: Option<&str>) -> Result<GoalRecord, String> {
    conn.execute(
        "INSERT INTO goal_milestones (id, goal_id, title, target_date, is_completed, completed_at, created_at) VALUES (?1, ?2, ?3, ?4, 0, NULL, ?5)",
        params![Uuid::new_v4().to_string(), goal_id.trim(), title.trim(), target_date, now_iso()],
    )
    .map_err(|e| e.to_string())?;
    get_goal_by_id(conn, goal_id)
}

pub fn toggle_goal_milestone(conn: &Connection, milestone_id: &str) -> Result<GoalRecord, String> {
    let gid: String = conn
        .query_row("SELECT goal_id FROM goal_milestones WHERE id = ?1", params![milestone_id.trim()], |r| r.get(0))
        .map_err(|e| format!("Goal milestone not found: {e}"))?;
    conn.execute(
        "UPDATE goal_milestones SET is_completed = CASE WHEN is_completed = 1 THEN 0 ELSE 1 END, completed_at = CASE WHEN is_completed = 0 THEN ?1 ELSE NULL END WHERE id = ?2",
        params![now_iso(), milestone_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_goal_by_id(conn, &gid)
}

pub fn update_goal_value(conn: &Connection, goal_id: &str, current_value: f64) -> Result<GoalRecord, String> {
    conn.execute(
        "UPDATE goals SET current_value = ?1, updated_at = ?2 WHERE id = ?3",
        params![current_value.max(0.0), now_iso(), goal_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_goal_by_id(conn, goal_id)
}

// ================================ CALENDAR & CONFLICTS ================================

pub fn create_calendar_event(
    conn: &Connection,
    title: &str,
    description: &str,
    event_type: &str,
    start_at: &str,
    end_at: &str,
    is_all_day: bool,
    recurrence_rule: Option<&str>,
    tz_offset_mins: i32,
    linked_task_id: Option<&str>,
    linked_project_id: Option<&str>,
) -> Result<CalendarEventRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Event title cannot be empty".to_string());
    }
    let s_dt = DateTime::parse_from_rfc3339(start_at.trim())
        .map_err(|_| "Invalid start_at timestamp; expected RFC3339".to_string())?;
    let e_dt = DateTime::parse_from_rfc3339(end_at.trim())
        .map_err(|_| "Invalid end_at timestamp; expected RFC3339".to_string())?;
    if e_dt < s_dt {
        return Err("Event end time must not precede start time".to_string());
    }

    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO calendar_events
         (id, title, description, event_type, start_at, end_at, is_all_day, recurrence_rule, timezone_offset_mins, linked_task_id, linked_project_id, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?12)",
        params![
            id,
            clean,
            description.trim(),
            event_type.trim(),
            start_at.trim(),
            end_at.trim(),
            if is_all_day { 1 } else { 0 },
            recurrence_rule.map(str::trim).filter(|s| !s.is_empty()),
            tz_offset_mins,
            linked_task_id.map(str::trim).filter(|s| !s.is_empty()),
            linked_project_id.map(str::trim).filter(|s| !s.is_empty()),
            now
        ],
    )
    .map_err(|e| format!("Failed creating calendar event: {e}"))?;

    Ok(CalendarEventRecord {
        id,
        title: clean.to_string(),
        description: description.trim().to_string(),
        event_type: event_type.trim().to_string(),
        start_at: start_at.trim().to_string(),
        end_at: end_at.trim().to_string(),
        is_all_day,
        recurrence_rule: recurrence_rule.map(str::to_string),
        timezone_offset_mins: tz_offset_mins,
        linked_task_id: linked_task_id.map(str::to_string),
        linked_project_id: linked_project_id.map(str::to_string),
        has_conflict: false,
        item_kind: "event".to_string(),
    })
}

pub fn reschedule_calendar_event(
    conn: &Connection,
    event_id: &str,
    new_start_at: &str,
    new_end_at: &str,
) -> Result<(), String> {
    let s_dt = DateTime::parse_from_rfc3339(new_start_at.trim())
        .map_err(|_| "Invalid start_at timestamp".to_string())?;
    let e_dt = DateTime::parse_from_rfc3339(new_end_at.trim())
        .map_err(|_| "Invalid end_at timestamp".to_string())?;
    if e_dt < s_dt {
        return Err("end_at cannot be earlier than start_at".to_string());
    }
    conn.execute(
        "UPDATE calendar_events SET start_at = ?1, end_at = ?2, updated_at = ?3 WHERE id = ?4",
        params![new_start_at.trim(), new_end_at.trim(), now_iso(), event_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_calendar_event(conn: &Connection, event_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting an event requires confirmation".to_string());
    }
    conn.execute("DELETE FROM calendar_events WHERE id = ?1", params![event_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_calendar_items(
    conn: &Connection,
    range_start_iso: &str,
    range_end_iso: &str,
) -> Result<Vec<CalendarEventRecord>, String> {
    let r_start = DateTime::parse_from_rfc3339(range_start_iso.trim())
        .map_err(|_| "Invalid range_start".to_string())?
        .with_timezone(&Utc);
    let r_end = DateTime::parse_from_rfc3339(range_end_iso.trim())
        .map_err(|_| "Invalid range_end".to_string())?
        .with_timezone(&Utc);

    let mut out = Vec::new();
    let mut stmt = conn
        .prepare(
            "SELECT id, title, description, event_type, start_at, end_at, is_all_day, recurrence_rule, timezone_offset_mins, linked_task_id, linked_project_id
             FROM calendar_events
             WHERE start_at <= ?1",
        )
        .map_err(|e| e.to_string())?;

    let rows: Vec<CalendarEventRecord> = stmt
        .query_map(params![range_end_iso], |r| {
            Ok(CalendarEventRecord {
                id: r.get(0)?,
                title: r.get(1)?,
                description: r.get(2)?,
                event_type: r.get(3)?,
                start_at: r.get(4)?,
                end_at: r.get(5)?,
                is_all_day: r.get::<_, i64>(6)? != 0,
                recurrence_rule: r.get(7)?,
                timezone_offset_mins: r.get(8)?,
                linked_task_id: r.get(9)?,
                linked_project_id: r.get(10)?,
                has_conflict: false,
                item_kind: "event".to_string(),
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    for ev in rows {
        if let (Ok(mut st), Ok(mut en)) = (
            DateTime::parse_from_rfc3339(&ev.start_at).map(|d| d.with_timezone(&Utc)),
            DateTime::parse_from_rfc3339(&ev.end_at).map(|d| d.with_timezone(&Utc)),
        ) {
            let dur = en - st;
            let rule = ev.recurrence_rule.as_deref().unwrap_or("none");
            let step_days: Option<i64> = match rule {
                "daily" => Some(1),
                "weekly" => Some(7),
                "monthly" => Some(30),
                _ => None,
            };

            let mut iter = 0;
            loop {
                if en >= r_start && st <= r_end {
                    let mut clone = ev.clone();
                    clone.start_at = st.to_rfc3339();
                    clone.end_at = en.to_rfc3339();
                    out.push(clone);
                }
                match step_days {
                    Some(d) if st <= r_end && iter < 60 => {
                        st = st + Duration::days(d);
                        en = st + dur;
                        iter += 1;
                    }
                    _ => break,
                }
            }
        }
    }

    // Conflict detection among non-all-day events
    for i in 0..out.len() {
        if out[i].is_all_day {
            continue;
        }
        let s1 = DateTime::parse_from_rfc3339(&out[i].start_at).ok().map(|d| d.with_timezone(&Utc));
        let e1 = DateTime::parse_from_rfc3339(&out[i].end_at).ok().map(|d| d.with_timezone(&Utc));
        if let (Some(a1), Some(b1)) = (s1, e1) {
            for j in (i + 1)..out.len() {
                if out[j].is_all_day {
                    continue;
                }
                let s2 = DateTime::parse_from_rfc3339(&out[j].start_at).ok().map(|d| d.with_timezone(&Utc));
                let e2 = DateTime::parse_from_rfc3339(&out[j].end_at).ok().map(|d| d.with_timezone(&Utc));
                if let (Some(a2), Some(b2)) = (s2, e2) {
                    if a1 < b2 && a2 < b1 {
                        out[i].has_conflict = true;
                        out[j].has_conflict = true;
                    }
                }
            }
        }
    }

    // Task due dates rendered clearly separated (`item_kind = 'task_due'`)
    let mut t_stmt = conn
        .prepare(
            "SELECT id, title, due_date, project_id FROM tasks
             WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND due_date IS NOT NULL
               AND due_date >= ?1 AND due_date <= ?2",
        )
        .map_err(|e| e.to_string())?;
    for row in t_stmt
        .query_map(params![range_start_iso, range_end_iso], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?))
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
    {
        out.push(CalendarEventRecord {
            id: format!("task-due-{}", row.0),
            title: format!("Due: {}", row.1),
            description: "Task deadline".to_string(),
            event_type: "milestone".to_string(),
            start_at: row.2.clone(),
            end_at: row.2,
            is_all_day: false,
            recurrence_rule: None,
            timezone_offset_mins: 0,
            linked_task_id: Some(row.0),
            linked_project_id: row.3,
            has_conflict: false,
            item_kind: "task_due".to_string(),
        });
    }

    Ok(out)
}

// ================================ HABITS & REMINDERS ================================

pub fn create_habit(
    conn: &Connection,
    title: &str,
    description: &str,
    habit_kind: &str,
    frequency: &str,
    target_per_week: i64,
) -> Result<HabitRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Habit title cannot be empty".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO habits (id, title, description, habit_kind, frequency, target_per_week, status, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'active', ?7, ?7)",
        params![
            id,
            clean,
            description.trim(),
            if habit_kind.trim() == "reduction" { "reduction" } else { "positive" },
            frequency.trim(),
            target_per_week.clamp(1, 21),
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(list_habits(conn, 0)?.into_iter().find(|h| h.id == id).unwrap())
}

pub fn log_habit(conn: &Connection, habit_id: &str, log_date_local: &str, delta: i64, notes: &str) -> Result<(), String> {
    let id = Uuid::new_v4().to_string();
    conn.execute(
        "INSERT INTO habit_logs (id, habit_id, log_date, completed_count, notes, created_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(habit_id, log_date) DO UPDATE SET
           completed_count = MAX(0, habit_logs.completed_count + excluded.completed_count),
           notes = CASE WHEN excluded.notes != '' THEN excluded.notes ELSE habit_logs.notes END",
        params![id, habit_id.trim(), log_date_local.trim(), delta.max(1), notes.trim(), now_iso()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn list_habits(conn: &Connection, tz_offset_mins: i32) -> Result<Vec<HabitRecord>, String> {
    let (_, _, today_str) = local_day_bounds_utc(Utc::now(), tz_offset_mins);
    let today_date = NaiveDate::parse_from_str(&today_str, "%Y-%m-%d")
        .unwrap_or_else(|_| Utc::now().date_naive());

    let mut stmt = conn
        .prepare("SELECT id, title, description, habit_kind, frequency, target_per_week, status, created_at FROM habits WHERE status != 'archived' ORDER BY created_at ASC")
        .map_err(|e| e.to_string())?;
    let base: Vec<(String, String, String, String, String, i64, String, String)> = stmt
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(7)?)))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    let mut out = Vec::new();
    for (id, title, description, habit_kind, frequency, target_per_week, status, created_at) in base {
        let mut l_stmt = conn
            .prepare("SELECT log_date FROM habit_logs WHERE habit_id = ?1 AND completed_count > 0 ORDER BY log_date DESC LIMIT 35")
            .map_err(|e| e.to_string())?;
        let dates: Vec<String> = l_stmt
            .query_map(params![id], |r| r.get::<_, String>(0))
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .collect();

        let mut streak = 0i64;
        for d in 0..30 {
            let check = (today_date - Duration::days(d)).format("%Y-%m-%d").to_string();
            if dates.contains(&check) {
                streak += 1;
            } else if d > 0 {
                break;
            }
        }
        let week_start = (today_date - Duration::days(6)).format("%Y-%m-%d").to_string();
        let logs_7 = dates.iter().filter(|d| **d >= week_start).count() as i64;
        let rate_30 = ((dates.iter().take(30).count() as f64 / 30.0) * 1000.0).round() / 10.0;

        out.push(HabitRecord {
            id,
            title,
            description,
            habit_kind,
            frequency,
            target_per_week,
            status,
            current_streak: streak,
            logs_last_7_days: logs_7,
            completion_rate_30d_pct: rate_30,
            recent_dates: dates,
            created_at,
        });
    }
    Ok(out)
}

pub fn create_reminder(
    conn: &Connection,
    target_type: &str,
    target_id: Option<&str>,
    title: &str,
    remind_at: &str,
    tz_offset_mins: i32,
) -> Result<ReminderRecord, String> {
    let clean = title.trim();
    if clean.is_empty() {
        return Err("Reminder title cannot be empty".to_string());
    }
    let dedup = format!(
        "{}:{}:{}:{}",
        target_type.trim(),
        target_id.unwrap_or(""),
        clean.to_lowercase(),
        remind_at.trim()
    );
    let existing: i64 = conn
        .query_row("SELECT COUNT(*) FROM reminders WHERE dedup_key = ?1", params![dedup], |r| r.get(0))
        .unwrap_or(0);
    if existing > 0 {
        return Err("DUPLICATE_REMINDER: Identical reminder already scheduled.".to_string());
    }
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO reminders (id, target_type, target_id, title, remind_at, snoozed_until, status, dedup_key, timezone_offset_mins, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, NULL, 'scheduled', ?6, ?7, ?8, ?8)",
        params![id, target_type.trim(), target_id, clean, remind_at.trim(), dedup, tz_offset_mins, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(ReminderRecord {
        id,
        target_type: target_type.trim().to_string(),
        target_id: target_id.map(str::to_string),
        title: clean.to_string(),
        remind_at: remind_at.trim().to_string(),
        snoozed_until: None,
        status: "scheduled".to_string(),
        timezone_offset_mins: tz_offset_mins,
        created_at: now,
    })
}

pub fn list_reminders(conn: &Connection) -> Result<Vec<ReminderRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, target_type, target_id, title, remind_at, snoozed_until, status, timezone_offset_mins, created_at FROM reminders WHERE status != 'dismissed' ORDER BY COALESCE(snoozed_until, remind_at) ASC LIMIT 60")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok(ReminderRecord {
                id: r.get(0)?,
                target_type: r.get(1)?,
                target_id: r.get(2)?,
                title: r.get(3)?,
                remind_at: r.get(4)?,
                snoozed_until: r.get(5)?,
                status: r.get(6)?,
                timezone_offset_mins: r.get(7)?,
                created_at: r.get(8)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}

pub fn snooze_reminder(conn: &Connection, id: &str, mins: i64) -> Result<(), String> {
    let next = (Utc::now() + Duration::minutes(mins.clamp(5, 1440))).to_rfc3339();
    conn.execute(
        "UPDATE reminders SET status = 'snoozed', snoozed_until = ?1, updated_at = ?2 WHERE id = ?3",
        params![next, now_iso(), id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn dismiss_reminder(conn: &Connection, id: &str) -> Result<(), String> {
    conn.execute(
        "UPDATE reminders SET status = 'dismissed', updated_at = ?1 WHERE id = ?2",
        params![now_iso(), id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

// ================================ FOCUS TIMER & DAILY PLANNER ================================

pub fn start_focus_session(
    conn: &Connection,
    title: &str,
    task_id: Option<&str>,
    project_id: Option<&str>,
    goal_id: Option<&str>,
) -> Result<FocusSessionRecord, String> {
    let clean = if title.trim().is_empty() { "Focus Session" } else { title.trim() };
    let id = Uuid::new_v4().to_string();
    let now = now_iso();
    conn.execute(
        "INSERT INTO focus_sessions (id, task_id, project_id, goal_id, title, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, notes, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, 'active', ?6, ?6, NULL, NULL, 0, '', ?6, ?6)",
        params![id, task_id, project_id, goal_id, clean, now],
    )
    .map_err(|e| e.to_string())?;
    Ok(FocusSessionRecord {
        id,
        task_id: task_id.map(str::to_string),
        project_id: project_id.map(str::to_string),
        goal_id: goal_id.map(str::to_string),
        title: clean.to_string(),
        status: "active".to_string(),
        started_at: now.clone(),
        last_resumed_at: Some(now),
        paused_at: None,
        completed_at: None,
        active_seconds: 0,
        notes: String::new(),
    })
}

pub fn finish_focus_session(conn: &Connection, session_id: &str, notes: &str, now: DateTime<Utc>) -> Result<FocusSessionRecord, String> {
    let row: (Option<String>, String, Option<String>, i64) = conn
        .query_row(
            "SELECT task_id, status, last_resumed_at, active_seconds FROM focus_sessions WHERE id = ?1",
            params![session_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .map_err(|e| format!("Focus session not found: {e}"))?;

    let extra = if row.1 == "active" {
        row.2
            .as_deref()
            .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
            .map(|dt| (now - dt.with_timezone(&Utc)).num_seconds().max(0))
            .unwrap_or(0)
    } else {
        0
    };
    let total_secs = row.3 + extra;
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE focus_sessions SET status = 'completed', active_seconds = ?1, notes = ?2, completed_at = ?3, last_resumed_at = NULL, updated_at = ?3 WHERE id = ?4",
        params![total_secs, notes.trim(), now_s, session_id.trim()],
    )
    .map_err(|e| e.to_string())?;

    if let Some(tid) = row.0 {
        let mins = (total_secs as f64 / 60.0).round() as i64;
        let _ = conn.execute(
            "UPDATE tasks SET actual_mins = actual_mins + ?1, updated_at = ?2 WHERE id = ?3",
            params![mins.max(0), now_s, tid],
        );
    }

    conn.query_row(
        "SELECT id, task_id, project_id, goal_id, title, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, notes FROM focus_sessions WHERE id = ?1",
        params![session_id.trim()],
        |r| {
            Ok(FocusSessionRecord {
                id: r.get(0)?,
                task_id: r.get(1)?,
                project_id: r.get(2)?,
                goal_id: r.get(3)?,
                title: r.get(4)?,
                status: r.get(5)?,
                started_at: r.get(6)?,
                last_resumed_at: r.get(7)?,
                paused_at: r.get(8)?,
                completed_at: r.get(9)?,
                active_seconds: r.get(10)?,
                notes: r.get(11)?,
            })
        },
    )
    .map_err(|e| e.to_string())
}

pub fn save_daily_plan(
    conn: &Connection,
    plan_date: &str,
    priorities: &[String],
    time_blocks_json: &str,
    eod_review: &str,
    is_approved: bool,
) -> Result<DailyPlanRecord, String> {
    let now = now_iso();
    let p_json = serde_json::to_string(priorities).unwrap_or_else(|_| "[]".to_string());
    conn.execute(
        "INSERT INTO daily_plans (id, plan_date, priorities_json, time_blocks_json, eod_review, is_approved, created_at, updated_at)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?7)
         ON CONFLICT(plan_date) DO UPDATE SET
           priorities_json = excluded.priorities_json,
           time_blocks_json = excluded.time_blocks_json,
           eod_review = excluded.eod_review,
           is_approved = excluded.is_approved,
           updated_at = excluded.updated_at",
        params![
            Uuid::new_v4().to_string(),
            plan_date.trim(),
            p_json,
            time_blocks_json,
            eod_review.trim(),
            if is_approved { 1 } else { 0 },
            now
        ],
    )
    .map_err(|e| e.to_string())?;
    Ok(DailyPlanRecord {
        plan_date: plan_date.trim().to_string(),
        priorities: priorities.to_vec(),
        time_blocks_json: time_blocks_json.to_string(),
        eod_review: eod_review.trim().to_string(),
        is_approved,
    })
}

pub fn get_daily_planner(conn: &Connection, tz_offset_mins: i32) -> Result<DailyPlannerView, String> {
    let now_utc = Utc::now();
    let (day_start, day_end, local_date) = local_day_bounds_utc(now_utc, tz_offset_mins);
    let s_iso = day_start.to_rfc3339();
    let e_iso = day_end.to_rfc3339();

    let all_open = search_tasks(
        conn,
        &TaskSearchFilter {
            query: None,
            status: None,
            priority: None,
            project_id: None,
            goal_id: None,
            include_drafts: Some(false),
            drafts_only: Some(false),
            include_archived: Some(false),
            include_deleted: Some(false),
            limit: Some(120),
            offset: Some(0),
        },
    )?;

    let today_tasks: Vec<TaskRecord> = all_open
        .iter()
        .filter(|t| {
            t.status != "completed"
                && t.status != "cancelled"
                && t.due_date
                    .as_deref()
                    .map(|d| d >= s_iso.as_str() && d < e_iso.as_str())
                    .unwrap_or(t.status == "in_progress" || t.status == "next")
        })
        .cloned()
        .collect();
    let overdue_tasks: Vec<TaskRecord> = all_open.into_iter().filter(|t| t.is_overdue).collect();
    let events = list_calendar_items(conn, &s_iso, &e_iso)?;
    let due_reminders = list_reminders(conn)?
        .into_iter()
        .filter(|r| r.snoozed_until.as_deref().unwrap_or(&r.remind_at) <= e_iso.as_str())
        .collect();
    let study_revisions_due: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM flashcards WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND state != 'suspended' AND due_at <= ?1",
            params![e_iso],
            |r| r.get(0),
        )
        .unwrap_or(0);

    let plan = conn
        .query_row(
            "SELECT plan_date, priorities_json, time_blocks_json, eod_review, is_approved FROM daily_plans WHERE plan_date = ?1",
            params![local_date],
            |r| {
                let pj: String = r.get(1)?;
                Ok(DailyPlanRecord {
                    plan_date: r.get(0)?,
                    priorities: serde_json::from_str(&pj).unwrap_or_default(),
                    time_blocks_json: r.get(2)?,
                    eod_review: r.get(3)?,
                    is_approved: r.get::<_, i64>(4)? != 0,
                })
            },
        )
        .unwrap_or_else(|_| DailyPlanRecord {
            plan_date: local_date.clone(),
            priorities: Vec::new(),
            time_blocks_json: "[]".to_string(),
            eod_review: String::new(),
            is_approved: true,
        });

    Ok(DailyPlannerView {
        plan_date: local_date,
        today_tasks,
        overdue_tasks,
        events,
        due_reminders,
        study_revisions_due,
        plan,
    })
}

pub fn carry_forward_tasks(
    conn: &Connection,
    task_ids: &[String],
    new_due_iso: &str,
    confirm: bool,
) -> Result<usize, String> {
    if !confirm {
        return Err("Carrying forward tasks requires explicit confirmation".to_string());
    }
    let mut updated = 0usize;
    let now = now_iso();
    for tid in task_ids {
        let ch = conn
            .execute(
                "UPDATE tasks SET due_date = ?1, updated_at = ?2 WHERE id = ?3",
                params![new_due_iso.trim(), now, tid.trim()],
            )
            .map_err(|e| e.to_string())?;
        updated += ch;
    }
    Ok(updated)
}

pub fn get_productivity_dashboard(
    conn: &Connection,
    tz_offset_mins: i32,
) -> Result<ProductivityDashboardData, String> {
    let now_utc = Utc::now();
    let (day_start, day_end, local_date) = local_day_bounds_utc(now_utc, tz_offset_mins);
    let week_end = (day_end + Duration::days(7)).to_rfc3339();

    let open_tasks_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND status NOT IN ('completed','cancelled')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let completed_tasks_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND is_draft = 0 AND status = 'completed'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let overdue_tasks_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND status NOT IN ('completed','cancelled') AND due_date IS NOT NULL AND due_date < ?1",
            params![now_utc.to_rfc3339()],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let draft_tasks_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM tasks WHERE deleted_at IS NULL AND is_draft = 1", [], |r| r.get(0))
        .unwrap_or(0);

    let total_done_or_open = open_tasks_count + completed_tasks_count;
    let task_completion_rate_pct = if total_done_or_open > 0 {
        Some(((completed_tasks_count as f64 / total_done_or_open as f64) * 1000.0).round() / 10.0)
    } else {
        None
    };

    let estimated_task_minutes_open: i64 = conn
        .query_row(
            "SELECT COALESCE(SUM(estimated_mins), 0) FROM tasks WHERE deleted_at IS NULL AND is_archived = 0 AND is_draft = 0 AND status NOT IN ('completed','cancelled')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let actual_task_minutes_logged: i64 = conn
        .query_row("SELECT COALESCE(SUM(actual_mins), 0) FROM tasks WHERE deleted_at IS NULL", [], |r| r.get(0))
        .unwrap_or(0);

    let upcoming_events = list_calendar_items(conn, &day_start.to_rfc3339(), &week_end)?;
    let scheduled_minutes_total: i64 = upcoming_events
        .iter()
        .filter(|e| e.item_kind == "event" && !e.is_all_day)
        .filter_map(|e| {
            let s = DateTime::parse_from_rfc3339(&e.start_at).ok()?;
            let en = DateTime::parse_from_rfc3339(&e.end_at).ok()?;
            Some((en - s).num_minutes().max(0))
        })
        .sum();
    let focus_secs: i64 = conn
        .query_row("SELECT COALESCE(SUM(active_seconds), 0) FROM focus_sessions", [], |r| r.get(0))
        .unwrap_or(0);

    let mut h_stmt = conn
        .prepare("SELECT id, action_type, entity_type, entity_id, details_json, created_at FROM productivity_history ORDER BY created_at DESC LIMIT 15")
        .map_err(|e| e.to_string())?;
    let recent_history = h_stmt
        .query_map([], |r| {
            Ok(ProductivityAuditRecord {
                id: r.get(0)?,
                action_type: r.get(1)?,
                entity_type: r.get(2)?,
                entity_id: r.get(3)?,
                details_json: r.get(4)?,
                created_at: r.get(5)?,
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .collect();

    Ok(ProductivityDashboardData {
        local_date,
        open_tasks_count,
        completed_tasks_count,
        overdue_tasks_count,
        draft_tasks_count,
        task_completion_rate_pct,
        scheduled_minutes_total,
        tracked_active_minutes_total: (focus_secs as f64 / 60.0).round() as i64,
        estimated_task_minutes_open,
        actual_task_minutes_logged,
        active_projects: list_projects(conn)?,
        goals: list_goals(conn)?,
        habits: list_habits(conn, tz_offset_mins)?,
        upcoming_events,
        recent_history,
    })
}

pub fn bulk_update_task_status(conn: &Connection, task_ids: &[String], new_status: &str) -> Result<usize, String> {
    let mut changed = 0usize;
    for tid in task_ids {
        set_task_status(conn, tid, new_status)?;
        changed += 1;
    }
    Ok(changed)
}

pub fn set_habit_status(conn: &Connection, habit_id: &str, status: &str) -> Result<(), String> {
    let st = status.trim().to_lowercase();
    if !matches!(st.as_str(), "active" | "paused" | "archived") {
        return Err("Invalid habit status".to_string());
    }
    conn.execute(
        "UPDATE habits SET status = ?1, updated_at = ?2 WHERE id = ?3",
        params![st, now_iso(), habit_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_habit(conn: &Connection, habit_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a habit requires confirmation".to_string());
    }
    conn.execute("DELETE FROM habits WHERE id = ?1", params![habit_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_goal(conn: &Connection, goal_id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a goal requires confirmation".to_string());
    }
    conn.execute("DELETE FROM goals WHERE id = ?1", params![goal_id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn delete_reminder(conn: &Connection, id: &str, confirm: bool) -> Result<(), String> {
    if !confirm {
        return Err("Deleting a reminder requires confirmation".to_string());
    }
    conn.execute("DELETE FROM reminders WHERE id = ?1", params![id.trim()])
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub fn get_open_focus_session(conn: &Connection) -> Result<Option<FocusSessionRecord>, String> {
    conn.query_row(
        "SELECT id, task_id, project_id, goal_id, title, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, notes
         FROM focus_sessions WHERE status IN ('active', 'paused') ORDER BY updated_at DESC LIMIT 1",
        [],
        |r| {
            Ok(FocusSessionRecord {
                id: r.get(0)?,
                task_id: r.get(1)?,
                project_id: r.get(2)?,
                goal_id: r.get(3)?,
                title: r.get(4)?,
                status: r.get(5)?,
                started_at: r.get(6)?,
                last_resumed_at: r.get(7)?,
                paused_at: r.get(8)?,
                completed_at: r.get(9)?,
                active_seconds: r.get(10)?,
                notes: r.get(11)?,
            })
        },
    )
    .optional()
    .map_err(|e| e.to_string())
}

pub fn pause_focus_session(conn: &Connection, session_id: &str, now: DateTime<Utc>) -> Result<FocusSessionRecord, String> {
    let (st, last_res, active): (String, Option<String>, i64) = conn
        .query_row(
            "SELECT status, last_resumed_at, active_seconds FROM focus_sessions WHERE id = ?1",
            params![session_id.trim()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .map_err(|e| e.to_string())?;
    if st != "active" {
        return Err("Only an active focus session can be paused".to_string());
    }
    let delta = last_res
        .as_deref()
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| (now - dt.with_timezone(&Utc)).num_seconds().max(0))
        .unwrap_or(0);
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE focus_sessions SET status = 'paused', active_seconds = ?1, paused_at = ?2, last_resumed_at = NULL, updated_at = ?2 WHERE id = ?3",
        params![active + delta, now_s, session_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_open_focus_session(conn)?.ok_or_else(|| "Focus session reload failed".to_string())
}

pub fn resume_focus_session(conn: &Connection, session_id: &str, now: DateTime<Utc>) -> Result<FocusSessionRecord, String> {
    let now_s = now.to_rfc3339();
    conn.execute(
        "UPDATE focus_sessions SET status = 'active', last_resumed_at = ?1, paused_at = NULL, updated_at = ?1 WHERE id = ?2 AND status = 'paused'",
        params![now_s, session_id.trim()],
    )
    .map_err(|e| e.to_string())?;
    get_open_focus_session(conn)?.ok_or_else(|| "Focus session reload failed".to_string())
}

pub fn list_focus_sessions(conn: &Connection, limit: usize) -> Result<Vec<FocusSessionRecord>, String> {
    let mut stmt = conn
        .prepare("SELECT id, task_id, project_id, goal_id, title, status, started_at, last_resumed_at, paused_at, completed_at, active_seconds, notes FROM focus_sessions ORDER BY started_at DESC LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![limit.clamp(1, 50) as i64], |r| {
            Ok(FocusSessionRecord {
                id: r.get(0)?,
                task_id: r.get(1)?,
                project_id: r.get(2)?,
                goal_id: r.get(3)?,
                title: r.get(4)?,
                status: r.get(5)?,
                started_at: r.get(6)?,
                last_resumed_at: r.get(7)?,
                paused_at: r.get(8)?,
                completed_at: r.get(9)?,
                active_seconds: r.get(10)?,
                notes: r.get(11)?,
            })
        })
        .map_err(|e| e.to_string())?;
    Ok(rows.filter_map(Result::ok).collect())
}
