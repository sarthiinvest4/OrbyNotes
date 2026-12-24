-- OrbyNotes Migration 008: Phase 7 Personal Productivity, Tasks, Projects, Goals & Calendar
-- Integrates safely with Phase 0-6 tables (notes, study_sessions, research_projects, concepts, documents).

CREATE TABLE IF NOT EXISTS goals (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    category TEXT NOT NULL DEFAULT 'personal' CHECK(category IN ('personal', 'professional', 'learning', 'financial', 'health', 'custom')),
    horizon TEXT NOT NULL DEFAULT 'quarterly' CHECK(horizon IN ('long_term', 'quarterly', 'monthly', 'weekly', 'daily')),
    target_metric TEXT NOT NULL DEFAULT '',
    current_value REAL NOT NULL DEFAULT 0.0,
    target_value REAL NOT NULL DEFAULT 100.0,
    target_date TEXT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'completed', 'paused', 'archived')),
    success_criteria TEXT NOT NULL DEFAULT '',
    linked_note_id TEXT NULL REFERENCES notes(id) ON DELETE SET NULL,
    linked_concept_id TEXT NULL REFERENCES concepts(id) ON DELETE SET NULL,
    confirmed_complete INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_goals_status ON goals(status, horizon, target_date);

CREATE TABLE IF NOT EXISTS goal_milestones (
    id TEXT PRIMARY KEY,
    goal_id TEXT NOT NULL REFERENCES goals(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    target_date TEXT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_gm_goal ON goal_milestones(goal_id);

CREATE TABLE IF NOT EXISTS projects (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    objective TEXT NOT NULL DEFAULT '',
    start_date TEXT NULL,
    target_date TEXT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('planning', 'active', 'on_hold', 'completed', 'archived')),
    priority TEXT NOT NULL DEFAULT 'medium' CHECK(priority IN ('low', 'medium', 'high', 'critical')),
    linked_goal_id TEXT NULL REFERENCES goals(id) ON DELETE SET NULL,
    linked_research_project_id TEXT NULL REFERENCES research_projects(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_projects_status ON projects(status, priority);

CREATE TABLE IF NOT EXISTS project_milestones (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    due_date TEXT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0,
    completed_at TEXT NULL,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pm_project ON project_milestones(project_id);

CREATE TABLE IF NOT EXISTS project_links (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL CHECK(entity_type IN ('note', 'document', 'concept', 'study_session')),
    entity_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(project_id, entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_pl_project ON project_links(project_id, entity_type);

CREATE TABLE IF NOT EXISTS tasks (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    priority TEXT NOT NULL DEFAULT 'medium' CHECK(priority IN ('low', 'medium', 'high', 'critical')),
    status TEXT NOT NULL DEFAULT 'inbox' CHECK(status IN ('inbox', 'next', 'in_progress', 'waiting', 'completed', 'cancelled')),
    start_date TEXT NULL,
    due_date TEXT NULL,
    completed_at TEXT NULL,
    estimated_mins INTEGER NOT NULL DEFAULT 0,
    actual_mins INTEGER NOT NULL DEFAULT 0,
    tags_csv TEXT NOT NULL DEFAULT '',
    project_id TEXT NULL REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT NULL REFERENCES goals(id) ON DELETE SET NULL,
    linked_note_id TEXT NULL REFERENCES notes(id) ON DELETE SET NULL,
    linked_research_project_id TEXT NULL REFERENCES research_projects(id) ON DELETE SET NULL,
    recurrence_rule TEXT NULL, -- 'none' | 'daily' | 'weekly' | 'monthly'
    is_draft INTEGER NOT NULL DEFAULT 0,
    is_archived INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_tasks_status_due ON tasks(deleted_at, is_archived, is_draft, status, due_date);
CREATE INDEX IF NOT EXISTS idx_tasks_project ON tasks(project_id, status);
CREATE INDEX IF NOT EXISTS idx_tasks_goal ON tasks(goal_id, status);

CREATE TABLE IF NOT EXISTS task_subtasks (
    id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    title TEXT NOT NULL,
    is_completed INTEGER NOT NULL DEFAULT 0,
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_subtasks_task ON task_subtasks(task_id, sort_order);

CREATE TABLE IF NOT EXISTS task_dependencies (
    id TEXT PRIMARY KEY,
    task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    depends_on_task_id TEXT NOT NULL REFERENCES tasks(id) ON DELETE CASCADE,
    created_at TEXT NOT NULL,
    UNIQUE(task_id, depends_on_task_id),
    CHECK(task_id != depends_on_task_id)
);

CREATE TABLE IF NOT EXISTS calendar_events (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    event_type TEXT NOT NULL DEFAULT 'event' CHECK(event_type IN ('event', 'time_block', 'milestone', 'study')),
    start_at TEXT NOT NULL,
    end_at TEXT NOT NULL,
    is_all_day INTEGER NOT NULL DEFAULT 0,
    recurrence_rule TEXT NULL, -- 'none' | 'daily' | 'weekly' | 'monthly'
    timezone_offset_mins INTEGER NOT NULL DEFAULT 0,
    linked_task_id TEXT NULL REFERENCES tasks(id) ON DELETE SET NULL,
    linked_project_id TEXT NULL REFERENCES projects(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cal_range ON calendar_events(start_at, end_at);

CREATE TABLE IF NOT EXISTS habits (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    habit_kind TEXT NOT NULL DEFAULT 'positive' CHECK(habit_kind IN ('positive', 'reduction')),
    frequency TEXT NOT NULL DEFAULT 'daily' CHECK(frequency IN ('daily', 'weekly', 'custom')),
    target_per_week INTEGER NOT NULL DEFAULT 7,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'paused', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_habits_status ON habits(status);

CREATE TABLE IF NOT EXISTS habit_logs (
    id TEXT PRIMARY KEY,
    habit_id TEXT NOT NULL REFERENCES habits(id) ON DELETE CASCADE,
    log_date TEXT NOT NULL, -- YYYY-MM-DD in user local timezone
    completed_count INTEGER NOT NULL DEFAULT 1,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(habit_id, log_date)
);

CREATE INDEX IF NOT EXISTS idx_habit_logs_date ON habit_logs(habit_id, log_date DESC);

CREATE TABLE IF NOT EXISTS reminders (
    id TEXT PRIMARY KEY,
    target_type TEXT NOT NULL CHECK(target_type IN ('task', 'event', 'goal', 'habit', 'study', 'custom')),
    target_id TEXT NULL,
    title TEXT NOT NULL,
    remind_at TEXT NOT NULL,
    snoozed_until TEXT NULL,
    status TEXT NOT NULL DEFAULT 'scheduled' CHECK(status IN ('scheduled', 'snoozed', 'dismissed', 'triggered')),
    dedup_key TEXT NOT NULL UNIQUE,
    timezone_offset_mins INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_reminders_due ON reminders(status, remind_at);

CREATE TABLE IF NOT EXISTS focus_sessions (
    id TEXT PRIMARY KEY,
    task_id TEXT NULL REFERENCES tasks(id) ON DELETE SET NULL,
    project_id TEXT NULL REFERENCES projects(id) ON DELETE SET NULL,
    goal_id TEXT NULL REFERENCES goals(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'paused', 'completed')),
    started_at TEXT NOT NULL,
    last_resumed_at TEXT NULL,
    paused_at TEXT NULL,
    completed_at TEXT NULL,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_focus_status ON focus_sessions(status, started_at DESC);

CREATE TABLE IF NOT EXISTS daily_plans (
    id TEXT PRIMARY KEY,
    plan_date TEXT NOT NULL UNIQUE, -- YYYY-MM-DD local date
    priorities_json TEXT NOT NULL DEFAULT '[]',
    time_blocks_json TEXT NOT NULL DEFAULT '[]',
    eod_review TEXT NOT NULL DEFAULT '',
    is_approved INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS productivity_history (
    id TEXT PRIMARY KEY,
    action_type TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    details_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_prod_hist_time ON productivity_history(created_at DESC);

CREATE VIRTUAL TABLE IF NOT EXISTS tasks_fts USING fts5(
    task_id UNINDEXED,
    title,
    description,
    tags_csv,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS tasks_ai AFTER INSERT ON tasks BEGIN
    INSERT INTO tasks_fts(task_id, title, description, tags_csv)
    VALUES (new.id, new.title, new.description, new.tags_csv);
END;

CREATE TRIGGER IF NOT EXISTS tasks_ad AFTER DELETE ON tasks BEGIN
    DELETE FROM tasks_fts WHERE task_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS tasks_au AFTER UPDATE ON tasks BEGIN
    DELETE FROM tasks_fts WHERE task_id = old.id;
    INSERT INTO tasks_fts(task_id, title, description, tags_csv)
    VALUES (new.id, new.title, new.description, new.tags_csv);
END;
