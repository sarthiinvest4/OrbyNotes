-- OrbyNotes Migration 006: Phase 5 Smart Study, Flashcards & Spaced Repetition Engine
-- Preserves all Phase 0-4 data cleanly. Uses deterministic FSRS-4.5 fields and full source provenance.

CREATE TABLE IF NOT EXISTS subjects (
    id TEXT PRIMARY KEY,
    exam_template TEXT NOT NULL DEFAULT 'Custom', -- 'UPSC' | 'NEET' | 'JEE' | 'General' | 'Custom'
    name TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    color TEXT NOT NULL DEFAULT '#38bdf8',
    sort_order INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_subjects_template ON subjects(exam_template, sort_order);

CREATE TABLE IF NOT EXISTS syllabus_nodes (
    id TEXT PRIMARY KEY,
    subject_id TEXT NOT NULL REFERENCES subjects(id) ON DELETE CASCADE,
    parent_id TEXT NULL REFERENCES syllabus_nodes(id) ON DELETE CASCADE,
    level_type TEXT NOT NULL CHECK(level_type IN ('exam', 'subject', 'chapter', 'topic', 'subtopic')),
    title TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    target_hours REAL NOT NULL DEFAULT 0.0,
    status TEXT NOT NULL DEFAULT 'not_started' CHECK(status IN ('not_started', 'in_progress', 'completed', 'revision')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_syllabus_subject_parent ON syllabus_nodes(subject_id, parent_id, sort_order);

CREATE TABLE IF NOT EXISTS syllabus_links (
    id TEXT PRIMARY KEY,
    syllabus_node_id TEXT NOT NULL REFERENCES syllabus_nodes(id) ON DELETE CASCADE,
    entity_type TEXT NOT NULL CHECK(entity_type IN ('note', 'flashcard', 'quiz', 'revision_material')),
    entity_id TEXT NOT NULL,
    created_at TEXT NOT NULL,
    UNIQUE(syllabus_node_id, entity_type, entity_id)
);

CREATE INDEX IF NOT EXISTS idx_syllabus_links_entity ON syllabus_links(entity_type, entity_id);

CREATE TABLE IF NOT EXISTS flashcards (
    id TEXT PRIMARY KEY,
    subject_id TEXT NULL REFERENCES subjects(id) ON DELETE SET NULL,
    syllabus_node_id TEXT NULL REFERENCES syllabus_nodes(id) ON DELETE SET NULL,
    folder_id TEXT NULL REFERENCES folders(id) ON DELETE SET NULL,
    front TEXT NOT NULL,
    back TEXT NOT NULL,
    explanation TEXT NOT NULL DEFAULT '',
    card_type TEXT NOT NULL DEFAULT 'basic', -- 'basic' | 'cloze' | 'concept' | 'formula'
    language TEXT NOT NULL DEFAULT 'en',     -- 'en' | 'hi' | 'mixed'
    tags_csv TEXT NOT NULL DEFAULT '',
    source_type TEXT NULL,                   -- 'note' | 'pdf' | 'ocr' | 'voice' | 'manual'
    source_id TEXT NULL,
    source_excerpt TEXT NULL,
    is_draft INTEGER NOT NULL DEFAULT 0,     -- AI-generated cards start as 1 (draft) until approved
    is_archived INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NULL,
    duplicate_hash TEXT NOT NULL,
    state TEXT NOT NULL DEFAULT 'new' CHECK(state IN ('new', 'learning', 'review', 'suspended')),
    reps INTEGER NOT NULL DEFAULT 0,
    lapses INTEGER NOT NULL DEFAULT 0,
    difficulty REAL NOT NULL DEFAULT 5.0,
    stability REAL NOT NULL DEFAULT 0.0,
    interval_days REAL NOT NULL DEFAULT 0.0,
    ease_factor REAL NOT NULL DEFAULT 2.5,
    due_at TEXT NOT NULL,
    last_reviewed_at TEXT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_fc_due_state ON flashcards(deleted_at, is_archived, is_draft, state, due_at);
CREATE INDEX IF NOT EXISTS idx_fc_subject ON flashcards(subject_id, syllabus_node_id);
CREATE INDEX IF NOT EXISTS idx_fc_dup_hash ON flashcards(duplicate_hash, deleted_at);
CREATE INDEX IF NOT EXISTS idx_fc_source ON flashcards(source_type, source_id);

CREATE VIRTUAL TABLE IF NOT EXISTS flashcards_fts USING fts5(
    card_id UNINDEXED,
    front,
    back,
    explanation,
    tags_csv,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS flashcards_ai AFTER INSERT ON flashcards BEGIN
    INSERT INTO flashcards_fts(card_id, front, back, explanation, tags_csv)
    VALUES (new.id, new.front, new.back, new.explanation, new.tags_csv);
END;

CREATE TRIGGER IF NOT EXISTS flashcards_ad AFTER DELETE ON flashcards BEGIN
    DELETE FROM flashcards_fts WHERE card_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS flashcards_au AFTER UPDATE ON flashcards BEGIN
    DELETE FROM flashcards_fts WHERE card_id = old.id;
    INSERT INTO flashcards_fts(card_id, front, back, explanation, tags_csv)
    VALUES (new.id, new.front, new.back, new.explanation, new.tags_csv);
END;

CREATE TABLE IF NOT EXISTS study_sessions (
    id TEXT PRIMARY KEY,
    subject_id TEXT NULL REFERENCES subjects(id) ON DELETE SET NULL,
    syllabus_node_id TEXT NULL REFERENCES syllabus_nodes(id) ON DELETE SET NULL,
    goal_text TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'paused', 'completed')),
    started_at TEXT NOT NULL,
    last_resumed_at TEXT NULL,
    paused_at TEXT NULL,
    completed_at TEXT NULL,
    active_seconds INTEGER NOT NULL DEFAULT 0,
    completed_reviews INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_study_sessions_status ON study_sessions(status, started_at DESC);
CREATE INDEX IF NOT EXISTS idx_study_sessions_subject ON study_sessions(subject_id, syllabus_node_id);

CREATE TABLE IF NOT EXISTS flashcard_review_history (
    id TEXT PRIMARY KEY,
    card_id TEXT NOT NULL REFERENCES flashcards(id) ON DELETE CASCADE,
    session_id TEXT NULL REFERENCES study_sessions(id) ON DELETE SET NULL,
    rating TEXT NOT NULL CHECK(rating IN ('again', 'hard', 'good', 'easy')),
    reviewed_at TEXT NOT NULL,
    elapsed_days REAL NOT NULL,
    scheduled_days REAL NOT NULL,
    prev_state TEXT NOT NULL,
    next_state TEXT NOT NULL,
    prev_stability REAL NOT NULL,
    next_stability REAL NOT NULL,
    prev_difficulty REAL NOT NULL,
    next_difficulty REAL NOT NULL,
    timezone_offset_mins INTEGER NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_fcrh_card ON flashcard_review_history(card_id, reviewed_at DESC);
CREATE INDEX IF NOT EXISTS idx_fcrh_date ON flashcard_review_history(reviewed_at DESC);

CREATE TABLE IF NOT EXISTS quizzes (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    subject_id TEXT NULL REFERENCES subjects(id) ON DELETE SET NULL,
    syllabus_node_id TEXT NULL REFERENCES syllabus_nodes(id) ON DELETE SET NULL,
    difficulty TEXT NOT NULL DEFAULT 'medium' CHECK(difficulty IN ('easy', 'medium', 'hard')),
    language TEXT NOT NULL DEFAULT 'en',
    randomize_order INTEGER NOT NULL DEFAULT 1,
    randomize_options INTEGER NOT NULL DEFAULT 1,
    timer_seconds INTEGER NULL,
    mode TEXT NOT NULL DEFAULT 'end_of_quiz' CHECK(mode IN ('immediate', 'end_of_quiz')),
    source_summary_json TEXT NOT NULL DEFAULT '[]',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_quizzes_subject ON quizzes(subject_id, created_at DESC);

CREATE TABLE IF NOT EXISTS quiz_questions (
    id TEXT PRIMARY KEY,
    quiz_id TEXT NOT NULL REFERENCES quizzes(id) ON DELETE CASCADE,
    question_index INTEGER NOT NULL,
    question_type TEXT NOT NULL CHECK(question_type IN ('mcq', 'true_false', 'short_answer', 'fill_blank', 'conceptual')),
    question_text TEXT NOT NULL,
    options_json TEXT NOT NULL DEFAULT '[]',
    correct_answer TEXT NOT NULL,
    explanation TEXT NOT NULL,
    source_type TEXT NULL,
    source_id TEXT NULL,
    source_title TEXT NOT NULL DEFAULT '',
    source_excerpt TEXT NOT NULL DEFAULT '',
    page_number INTEGER NULL,
    start_ms INTEGER NULL,
    verified_against_source INTEGER NOT NULL DEFAULT 1
);

CREATE INDEX IF NOT EXISTS idx_qq_quiz ON quiz_questions(quiz_id, question_index);

CREATE TABLE IF NOT EXISTS quiz_attempts (
    id TEXT PRIMARY KEY,
    quiz_id TEXT NOT NULL REFERENCES quizzes(id) ON DELETE CASCADE,
    status TEXT NOT NULL DEFAULT 'in_progress' CHECK(status IN ('in_progress', 'completed')),
    score REAL NOT NULL DEFAULT 0.0,
    total_questions INTEGER NOT NULL DEFAULT 0,
    correct_count INTEGER NOT NULL DEFAULT 0,
    incorrect_count INTEGER NOT NULL DEFAULT 0,
    duration_seconds INTEGER NOT NULL DEFAULT 0,
    started_at TEXT NOT NULL,
    completed_at TEXT NULL
);

CREATE INDEX IF NOT EXISTS idx_qa_quiz ON quiz_attempts(quiz_id, started_at DESC);

CREATE TABLE IF NOT EXISTS quiz_answers (
    id TEXT PRIMARY KEY,
    attempt_id TEXT NOT NULL REFERENCES quiz_attempts(id) ON DELETE CASCADE,
    question_id TEXT NOT NULL REFERENCES quiz_questions(id) ON DELETE CASCADE,
    user_answer TEXT NOT NULL,
    is_correct INTEGER NOT NULL DEFAULT 0,
    answered_at TEXT NOT NULL,
    UNIQUE(attempt_id, question_id)
);

CREATE INDEX IF NOT EXISTS idx_qans_attempt ON quiz_answers(attempt_id);
CREATE INDEX IF NOT EXISTS idx_qans_wrong ON quiz_answers(is_correct, question_id);

CREATE TABLE IF NOT EXISTS revision_materials (
    id TEXT PRIMARY KEY,
    material_type TEXT NOT NULL CHECK(material_type IN (
        'quick_revision', 'chapter_summary', 'definitions', 'key_facts',
        'formula_sheet', 'concept_explanation', 'qa_set', 'checklist'
    )),
    title TEXT NOT NULL,
    content TEXT NOT NULL,
    language TEXT NOT NULL DEFAULT 'en',
    subject_id TEXT NULL REFERENCES subjects(id) ON DELETE SET NULL,
    syllabus_node_id TEXT NULL REFERENCES syllabus_nodes(id) ON DELETE SET NULL,
    source_refs_json TEXT NOT NULL DEFAULT '[]',
    is_draft INTEGER NOT NULL DEFAULT 1,
    saved_note_id TEXT NULL REFERENCES notes(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rev_mat_subject ON revision_materials(subject_id, created_at DESC);

CREATE TABLE IF NOT EXISTS study_goals (
    id TEXT PRIMARY KEY,
    subject_id TEXT NULL REFERENCES subjects(id) ON DELETE SET NULL,
    title TEXT NOT NULL,
    daily_review_target INTEGER NOT NULL DEFAULT 20,
    daily_minutes_target INTEGER NOT NULL DEFAULT 45,
    weekly_minutes_target INTEGER NOT NULL DEFAULT 300,
    is_active INTEGER NOT NULL DEFAULT 1,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
