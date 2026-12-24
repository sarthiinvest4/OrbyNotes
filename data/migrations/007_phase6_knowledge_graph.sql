-- OrbyNotes Migration 007: Phase 6 Knowledge Graph, Smart Connections & PKM Workspace
-- Preserves all Phase 0-5 tables cleanly. Enforces stable IDs, uniqueness, FKs, and audit trails.

CREATE TABLE IF NOT EXISTS knowledge_entities (
    id TEXT PRIMARY KEY,
    entity_type TEXT NOT NULL CHECK(entity_type IN (
        'note', 'concept', 'topic', 'subject', 'document', 'flashcard', 'research_source', 'project'
    )),
    ref_id TEXT NULL,
    title TEXT NOT NULL,
    summary TEXT NOT NULL DEFAULT '',
    metadata_json TEXT NOT NULL DEFAULT '{}',
    is_archived INTEGER NOT NULL DEFAULT 0,
    deleted_at TEXT NULL,
    last_accessed_at TEXT NOT NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    UNIQUE(entity_type, ref_id)
);

CREATE INDEX IF NOT EXISTS idx_ke_type_status ON knowledge_entities(entity_type, deleted_at, is_archived);
CREATE INDEX IF NOT EXISTS idx_ke_accessed ON knowledge_entities(last_accessed_at DESC);

CREATE TABLE IF NOT EXISTS knowledge_relationships (
    id TEXT PRIMARY KEY,
    source_entity_id TEXT NOT NULL REFERENCES knowledge_entities(id) ON DELETE CASCADE,
    target_entity_id TEXT NOT NULL REFERENCES knowledge_entities(id) ON DELETE CASCADE,
    relationship_type TEXT NOT NULL CHECK(relationship_type IN (
        'related_to', 'references', 'depends_on', 'explains', 'contradicts',
        'part_of', 'example_of', 'prerequisite_of', 'supports', 'custom'
    )),
    custom_label TEXT NULL,
    is_bidirectional INTEGER NOT NULL DEFAULT 0,
    description TEXT NOT NULL DEFAULT '',
    confidence REAL NOT NULL DEFAULT 1.0,
    origin TEXT NOT NULL DEFAULT 'manual' CHECK(origin IN ('manual', 'wiki_link', 'ai_approved')),
    pair_key TEXT NOT NULL UNIQUE,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK(source_entity_id != target_entity_id)
);

CREATE INDEX IF NOT EXISTS idx_kr_source ON knowledge_relationships(source_entity_id, relationship_type);
CREATE INDEX IF NOT EXISTS idx_kr_target ON knowledge_relationships(target_entity_id, relationship_type);

CREATE TABLE IF NOT EXISTS concepts (
    id TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    normalized_name TEXT NOT NULL UNIQUE,
    category TEXT NOT NULL DEFAULT 'concept' CHECK(category IN (
        'concept', 'definition', 'terminology', 'entity', 'formula', 'process', 'event'
    )),
    definition TEXT NOT NULL DEFAULT '',
    language TEXT NOT NULL DEFAULT 'en',
    source_type TEXT NULL,
    source_id TEXT NULL,
    source_excerpt TEXT NULL,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'approved', 'rejected')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_concepts_status ON concepts(status, category);

CREATE TABLE IF NOT EXISTS entity_concepts (
    id TEXT PRIMARY KEY,
    entity_id TEXT NOT NULL REFERENCES knowledge_entities(id) ON DELETE CASCADE,
    concept_id TEXT NOT NULL REFERENCES concepts(id) ON DELETE CASCADE,
    evidence_excerpt TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(entity_id, concept_id)
);

CREATE INDEX IF NOT EXISTS idx_ec_concept ON entity_concepts(concept_id);

CREATE TABLE IF NOT EXISTS connection_suggestions (
    id TEXT PRIMARY KEY,
    suggestion_kind TEXT NOT NULL CHECK(suggestion_kind IN (
        'related_note', 'similar_concept', 'duplicate_overlap', 'missing_prerequisite', 'contradiction', 'merge_candidate'
    )),
    source_entity_id TEXT NOT NULL REFERENCES knowledge_entities(id) ON DELETE CASCADE,
    target_entity_id TEXT NOT NULL REFERENCES knowledge_entities(id) ON DELETE CASCADE,
    suggested_rel_type TEXT NOT NULL DEFAULT 'related_to',
    reason TEXT NOT NULL,
    evidence_excerpt TEXT NOT NULL DEFAULT '',
    conflict_nuance TEXT NULL,
    similarity_score REAL NOT NULL DEFAULT 0.0,
    status TEXT NOT NULL DEFAULT 'pending' CHECK(status IN ('pending', 'accepted', 'rejected', 'dismissed')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    CHECK(source_entity_id != target_entity_id)
);

CREATE INDEX IF NOT EXISTS idx_cs_status ON connection_suggestions(status, suggestion_kind, similarity_score DESC);

CREATE TABLE IF NOT EXISTS concept_maps (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    map_type TEXT NOT NULL DEFAULT 'concept_map' CHECK(map_type IN (
        'mind_map', 'flow_diagram', 'concept_map', 'process_map', 'revision_map'
    )),
    description TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS concept_map_nodes (
    id TEXT PRIMARY KEY,
    map_id TEXT NOT NULL REFERENCES concept_maps(id) ON DELETE CASCADE,
    label TEXT NOT NULL,
    notes TEXT NOT NULL DEFAULT '',
    group_label TEXT NULL,
    color TEXT NOT NULL DEFAULT '#38bdf8',
    x REAL NOT NULL DEFAULT 200.0,
    y REAL NOT NULL DEFAULT 150.0,
    linked_entity_id TEXT NULL REFERENCES knowledge_entities(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cmn_map ON concept_map_nodes(map_id);

CREATE TABLE IF NOT EXISTS concept_map_edges (
    id TEXT PRIMARY KEY,
    map_id TEXT NOT NULL REFERENCES concept_maps(id) ON DELETE CASCADE,
    source_node_id TEXT NOT NULL REFERENCES concept_map_nodes(id) ON DELETE CASCADE,
    target_node_id TEXT NOT NULL REFERENCES concept_map_nodes(id) ON DELETE CASCADE,
    label TEXT NOT NULL DEFAULT '',
    direction TEXT NOT NULL DEFAULT 'forward' CHECK(direction IN ('forward', 'backward', 'bidirectional')),
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_cme_map ON concept_map_edges(map_id);

CREATE TABLE IF NOT EXISTS research_projects (
    id TEXT PRIMARY KEY,
    title TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    hypothesis TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'active' CHECK(status IN ('active', 'review', 'completed', 'archived')),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS research_questions (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES research_projects(id) ON DELETE CASCADE,
    question_text TEXT NOT NULL,
    status TEXT NOT NULL DEFAULT 'open' CHECK(status IN ('open', 'investigating', 'answered')),
    answer_summary TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rq_project ON research_questions(project_id);

CREATE TABLE IF NOT EXISTS research_sources (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES research_projects(id) ON DELETE CASCADE,
    source_type TEXT NOT NULL,
    source_id TEXT NOT NULL,
    title TEXT NOT NULL,
    is_external INTEGER NOT NULL DEFAULT 0,
    url TEXT NULL,
    publisher_domain TEXT NULL,
    notes TEXT NOT NULL DEFAULT '',
    created_at TEXT NOT NULL,
    UNIQUE(project_id, source_type, source_id)
);

CREATE INDEX IF NOT EXISTS idx_rs_project ON research_sources(project_id);

CREATE TABLE IF NOT EXISTS research_findings (
    id TEXT PRIMARY KEY,
    project_id TEXT NOT NULL REFERENCES research_projects(id) ON DELETE CASCADE,
    question_id TEXT NULL REFERENCES research_questions(id) ON DELETE SET NULL,
    finding_type TEXT NOT NULL DEFAULT 'evidence' CHECK(finding_type IN ('evidence', 'hypothesis', 'contradiction', 'summary')),
    content TEXT NOT NULL,
    source_ref_id TEXT NULL REFERENCES research_sources(id) ON DELETE SET NULL,
    source_title TEXT NOT NULL DEFAULT '',
    source_excerpt TEXT NOT NULL DEFAULT '',
    is_verified INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_rf_project ON research_findings(project_id, created_at DESC);

CREATE TABLE IF NOT EXISTS knowledge_audit_history (
    id TEXT PRIMARY KEY,
    action_type TEXT NOT NULL,
    target_type TEXT NOT NULL,
    target_id TEXT NOT NULL,
    details_json TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_kah_time ON knowledge_audit_history(created_at DESC);

-- FTS5 search indexes for Knowledge Explorer & Concept Search
CREATE VIRTUAL TABLE IF NOT EXISTS entities_fts USING fts5(
    entity_id UNINDEXED,
    title,
    summary,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS ke_ai AFTER INSERT ON knowledge_entities BEGIN
    INSERT INTO entities_fts(entity_id, title, summary) VALUES (new.id, new.title, new.summary);
END;

CREATE TRIGGER IF NOT EXISTS ke_ad AFTER DELETE ON knowledge_entities BEGIN
    DELETE FROM entities_fts WHERE entity_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS ke_au AFTER UPDATE ON knowledge_entities BEGIN
    DELETE FROM entities_fts WHERE entity_id = old.id;
    INSERT INTO entities_fts(entity_id, title, summary) VALUES (new.id, new.title, new.summary);
END;

CREATE VIRTUAL TABLE IF NOT EXISTS concepts_fts USING fts5(
    concept_id UNINDEXED,
    name,
    definition,
    source_excerpt,
    tokenize='porter unicode61'
);

CREATE TRIGGER IF NOT EXISTS concepts_ai AFTER INSERT ON concepts BEGIN
    INSERT INTO concepts_fts(concept_id, name, definition, source_excerpt)
    VALUES (new.id, new.name, new.definition, COALESCE(new.source_excerpt, ''));
END;

CREATE TRIGGER IF NOT EXISTS concepts_ad AFTER DELETE ON concepts BEGIN
    DELETE FROM concepts_fts WHERE concept_id = old.id;
END;

CREATE TRIGGER IF NOT EXISTS concepts_au AFTER UPDATE ON concepts BEGIN
    DELETE FROM concepts_fts WHERE concept_id = old.id;
    INSERT INTO concepts_fts(concept_id, name, definition, source_excerpt)
    VALUES (new.id, new.name, new.definition, COALESCE(new.source_excerpt, ''));
END;
