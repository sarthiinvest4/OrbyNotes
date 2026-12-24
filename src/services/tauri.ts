import { invoke } from "@tauri-apps/api/core";

export interface NoteRecord {
  id: string;
  title: string;
  content: string;
  file_path: string;
  folder_id: string | null;
  is_favorite: boolean;
  is_archived: boolean;
  word_count: number;
  tags: string[];
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface FolderRecord {
  id: string;
  name: string;
  parent_id: string | null;
  note_count: number;
  created_at: string;
  updated_at: string;
}

export interface TagRecord {
  id: string;
  name: string;
  note_count: number;
}

export interface SearchHit {
  note_id: string;
  title: string;
  file_path: string;
  folder_name: string | null;
  snippet: string;
  score: number;
  matched_by: string;
  updated_at: string;
}

export interface LinkSummary {
  note_id: string | null;
  title: string;
  is_broken: boolean;
}

export interface NoteSummaryItem {
  id: string;
  title: string;
  file_path: string;
  reason: string;
}

export interface NoteRelationships {
  note_id: string;
  outgoing_links: LinkSummary[];
  incoming_backlinks: NoteSummaryItem[];
  backlink_count: number;
  related_notes: NoteSummaryItem[];
}

export interface RecentSearchItem {
  id: string;
  query: string;
  searched_at: string;
}

export interface SaveNoteResponse {
  note: NoteRecord;
  message: string;
  created: boolean;
  unchanged: boolean;
}

export interface RenameNoteResponse {
  note: NoteRecord;
  updated_linking_notes: number;
}

export interface BackupFileEntry {
  relative_path: string;
  sha256: string;
  size_bytes: number;
}

export interface BackupManifest {
  backup_name: string;
  created_at: string;
  app_name: string;
  db_file: string;
  db_sha256: string;
  note_count: number;
  files: BackupFileEntry[];
}

export interface BackupSummary {
  backup_name: string;
  created_at: string;
  note_count: number;
  file_count: number;
  verified: boolean;
}

export interface ImportMarkdownInput {
  filename: string;
  content: string;
  folder_path?: string | null;
}

export interface ImportItemStatus {
  source_filename: string;
  success: boolean;
  saved_file_path: string | null;
  error: string | null;
}

export interface ImportReport {
  imported_count: number;
  failed_count: number;
  items: ImportItemStatus[];
}

export interface ExportedNoteFile {
  filename: string;
  content: string;
}

export interface ExportReport {
  exported_count: number;
  export_folder_name: string;
  files: ExportedNoteFile[];
}

export interface SystemStatus {
  app_name: string;
  offline_mode: boolean;
  sqlite_operational: boolean;
  sqlite_error: string | null;
  note_count: number;
  vault_dir: string;
  db_path: string;
}

export interface OllamaStatus {
  running: boolean;
  endpoint: string;
  llm_model: string;
  llm_available: boolean;
  embed_model: string;
  embed_available: boolean;
  installed_models: string[];
  error: string | null;
}

export interface OllamaChatResult {
  model: string;
  response: string;
}

export interface OllamaEmbedResult {
  model: string;
  dimensions: number;
  sample: number[];
}

export interface WhisperStatus {
  available: boolean;
  executable_path: string | null;
  model_path: string | null;
  multilingual_ready: boolean;
  supported_languages: string[];
  error: string | null;
  install_instructions: string;
}

export interface OcrStatus {
  available: boolean;
  executable_path: string | null;
  version: string | null;
  eng_available: boolean;
  hin_available: boolean;
  languages: string[];
  handwriting_status: string;
  error: string | null;
  install_instructions: string;
}

export interface DocumentRecord {
  id: string;
  title: string;
  original_file_path: string;
  document_type: "image" | "pdf" | "camera" | string;
  page_count: number;
  created_at: string;
  updated_at: string;
}

export interface DocumentPageView {
  id: string;
  document_id: string;
  page_number: number;
  original_image_path: string;
  processed_image_path: string | null;
  thumbnail_path: string | null;
  rotation: number;
  enhancement_mode: string;
  crop_json: string | null;
  width: number;
  height: number;
  extracted_text: string;
  corrected_text: string;
  language: string;
  confidence: number | null;
  processing_status: string;
}

export interface DocumentDetail {
  document: DocumentRecord;
  pages: DocumentPageView[];
  linked_note_ids: string[];
}

export interface NormalizedPoint {
  x: number;
  y: number;
}

export interface NormalizedQuad {
  tl: NormalizedPoint;
  tr: NormalizedPoint;
  br: NormalizedPoint;
  bl: NormalizedPoint;
}

export interface CropRect {
  x: number;
  y: number;
  width: number;
  height: number;
}

export interface DocumentDetectResult {
  detected: boolean;
  quad: NormalizedQuad | null;
  message: string;
}

export interface PageProcessOptions {
  rotation: number;
  enhancement: string;
  brightness: number;
  contrast: number;
  crop: CropRect | null;
  quad: NormalizedQuad | null;
}

export interface OcrExtractionResult {
  extracted_text: string;
  confidence: number | null;
  word_count: number;
  language: string;
  processing_time_ms: number;
  status: string;
  warning: string | null;
}

export interface BatchOcrSummary {
  document_id: string;
  processed_pages: number;
  cancelled: boolean;
  total_time_ms: number;
}

export interface OcrSearchHit {
  document_id: string;
  page_id: string;
  document_title: string;
  document_type: string;
  snippet: string;
  score: number;
  updated_at: string;
}

export interface RecordingRecord {
  id: string;
  title: string;
  file_path: string;
  audio_format: string;
  sample_rate: number;
  channels: number;
  duration_ms: number;
  file_size: number;
  created_at: string;
  updated_at: string;
  deleted_at: string | null;
}

export interface TranscriptionJobRecord {
  id: string;
  recording_id: string;
  model_name: string;
  language: string;
  status: string;
  error_message: string | null;
  started_at: string;
  completed_at: string | null;
}

export interface TranscriptSegmentRecord {
  id: string;
  recording_id: string;
  job_id: string | null;
  start_ms: number;
  end_ms: number;
  original_text: string;
  corrected_text: string;
  language: string;
  created_at: string;
  updated_at: string;
}

export interface RecordingDetail {
  recording: RecordingRecord;
  segments: TranscriptSegmentRecord[];
  jobs: TranscriptionJobRecord[];
  linked_note_ids: string[];
}

export interface WhisperModelInfo {
  name: string;
  path: string;
  size_mb: number;
  multilingual: boolean;
  recommended_for_8gb: boolean;
}

export interface TranscriptSearchHit {
  segment_id: string;
  recording_id: string;
  recording_title: string;
  start_ms: number;
  snippet: string;
  score: number;
}

export interface TranscriptionStatusSnapshot {
  running: boolean;
  active_recording_id: string | null;
  active_job_id: string | null;
  last_error: string | null;
}

export interface IndexingStatusSummary {
  total_indexed_notes: number;
  total_indexed_documents: number;
  total_indexed_recordings: number;
  total_chunks: number;
  total_embeddings: number;
  pending_sources: number;
  failed_jobs: number;
  last_indexed_at: string | null;
  embedding_model: string;
  embedding_dimensions: number | null;
  index_storage_bytes: number;
  paused: boolean;
  running: boolean;
}

export interface KnowledgeSourceItem {
  id: string;
  source_type: "note" | "pdf" | "ocr" | "voice" | string;
  source_id: string;
  title: string;
  content_hash: string;
  indexing_status: string;
  chunk_count: number;
  updated_at: string;
}

export interface IndexRunReport {
  processed_sources: number;
  skipped_unchanged: number;
  duplicate_content_detected: number;
  chunks_created: number;
  embeddings_created: number;
  failed_sources: number;
  paused_or_cancelled: boolean;
  detected_dimensions: number | null;
  warning: string | null;
}

export interface RetrievedSourceChunk {
  citation_key: string;
  chunk_id: string;
  source_row_id: string;
  source_type: "note" | "pdf" | "ocr" | "voice" | string;
  source_id: string;
  title: string;
  excerpt: string;
  content: string;
  content_hash: string;
  page_number: number | null;
  start_ms: number | null;
  end_ms: number | null;
  section: string | null;
  folder: string | null;
  tags: string[];
  score: number;
  match_mode: string;
  is_stale: boolean;
}

export interface HybridSearchResponse {
  results: RetrievedSourceChunk[];
  semantic_executed: boolean;
  keyword_executed: boolean;
  warning: string | null;
}

export interface RagAnswerResponse {
  conversation_id: string;
  message_id: string;
  answer: string;
  grounded: boolean;
  citations: RetrievedSourceChunk[];
  model_used: string;
  semantic_used: boolean;
  warning: string | null;
}

export interface ConversationRecord {
  id: string;
  title: string;
  created_at: string;
  updated_at: string;
}

export interface ChatMessageRecord {
  id: string;
  conversation_id: string;
  role: "user" | "assistant" | string;
  content: string;
  citations: RetrievedSourceChunk[];
  created_at: string;
}

export interface InternetPolicyStatus {
  internet_enabled: boolean;
  default_source: string;
  external_auto_ingest_allowed: boolean;
}

export interface ExternalWebResult {
  citation_key: string;
  title: string;
  url: string;
  publisher_domain: string;
  published_at: string | null;
  accessed_at: string;
  snippet: string;
  unverified: boolean;
}

export interface HybridResearchResponse {
  query: string;
  sanitized_outbound_query: string;
  consent_required: boolean;
  internet_used: boolean;
  private_answer: string;
  private_grounded: boolean;
  private_citations: RetrievedSourceChunk[];
  external_results: ExternalWebResult[];
  external_summary: string | null;
  combined_answer: string;
  warning: string | null;
}

export interface ExternalKnowledgeImportRecord {
  id: string;
  note_id: string;
  title: string;
  url: string;
  publisher_domain: string;
  published_at: string | null;
  accessed_at: string;
  query_used: string;
  created_at: string;
}

// ==================== PHASE 5: SMART STUDY TYPES ====================

export interface SubjectRecord {
  id: string;
  exam_template: string;
  name: string;
  description: string;
  color: string;
  sort_order: number;
  created_at: string;
  updated_at: string;
}

export interface SyllabusNodeRecord {
  id: string;
  subject_id: string;
  parent_id: string | null;
  level_type: "exam" | "subject" | "chapter" | "topic" | "subtopic" | string;
  title: string;
  sort_order: number;
  target_hours: number;
  status: "not_started" | "in_progress" | "completed" | "revision" | string;
  linked_notes_count: number;
  linked_cards_count: number;
  created_at: string;
  updated_at: string;
}

export interface SyllabusLinkRecord {
  id: string;
  syllabus_node_id: string;
  entity_type: "note" | "flashcard" | "quiz" | "revision_material" | string;
  entity_id: string;
  entity_title: string;
  created_at: string;
}

export interface FlashcardRecord {
  id: string;
  subject_id: string | null;
  syllabus_node_id: string | null;
  folder_id: string | null;
  front: string;
  back: string;
  explanation: string;
  card_type: string;
  language: string;
  tags_csv: string;
  source_type: string | null;
  source_id: string | null;
  source_excerpt: string | null;
  is_draft: boolean;
  is_archived: boolean;
  deleted_at: string | null;
  duplicate_hash: string;
  state: "new" | "learning" | "review" | "suspended" | string;
  reps: number;
  lapses: number;
  difficulty: number;
  stability: number;
  interval_days: number;
  due_at: string;
  last_reviewed_at: string | null;
  created_at: string;
  updated_at: string;
}

export interface CreateFlashcardInput {
  subject_id?: string | null;
  syllabus_node_id?: string | null;
  folder_id?: string | null;
  front: string;
  back: string;
  explanation?: string;
  card_type?: string;
  language?: string;
  tags_csv?: string;
  source_type?: string | null;
  source_id?: string | null;
  source_excerpt?: string | null;
  is_draft?: boolean;
  allow_duplicate?: boolean;
}

export interface BulkCreateFlashcardsReport {
  created: FlashcardRecord[];
  skipped_duplicates: number;
}

export interface FlashcardSearchFilter {
  query?: string | null;
  subject_id?: string | null;
  syllabus_node_id?: string | null;
  folder_id?: string | null;
  tag?: string | null;
  state?: string | null;
  include_drafts?: boolean;
  drafts_only?: boolean;
  include_archived?: boolean;
  include_deleted?: boolean;
  limit?: number;
  offset?: number;
}

export interface StudySessionRecord {
  id: string;
  subject_id: string | null;
  syllabus_node_id: string | null;
  goal_text: string;
  notes: string;
  status: "active" | "paused" | "completed" | string;
  started_at: string;
  last_resumed_at: string | null;
  paused_at: string | null;
  completed_at: string | null;
  active_seconds: number;
  completed_reviews: number;
  created_at: string;
  updated_at: string;
}

export interface QuizRecord {
  id: string;
  title: string;
  subject_id: string | null;
  syllabus_node_id: string | null;
  difficulty: string;
  language: string;
  randomize_order: boolean;
  randomize_options: boolean;
  timer_seconds: number | null;
  mode: "immediate" | "end_of_quiz" | string;
  question_count: number;
  created_at: string;
  updated_at: string;
}

export interface QuizQuestionRecord {
  id: string;
  quiz_id: string;
  question_index: number;
  question_type: "mcq" | "true_false" | "short_answer" | "fill_blank" | "conceptual" | string;
  question_text: string;
  options: string[];
  correct_answer: string;
  explanation: string;
  source_type: string | null;
  source_id: string | null;
  source_title: string;
  source_excerpt: string;
  page_number: number | null;
  start_ms: number | null;
  verified_against_source: boolean;
}

export interface QuizDetail {
  quiz: QuizRecord;
  questions: QuizQuestionRecord[];
}

export interface QuizAttemptRecord {
  id: string;
  quiz_id: string;
  quiz_title: string;
  status: string;
  score: number;
  total_questions: number;
  correct_count: number;
  incorrect_count: number;
  duration_seconds: number;
  started_at: string;
  completed_at: string | null;
}

export interface QuizAnswerRecord {
  id: string;
  attempt_id: string;
  question_id: string;
  user_answer: string;
  is_correct: boolean;
  answered_at: string;
}

export interface RevisionMaterialRecord {
  id: string;
  material_type: string;
  title: string;
  content: string;
  language: string;
  subject_id: string | null;
  syllabus_node_id: string | null;
  source_refs_json: string;
  is_draft: boolean;
  saved_note_id: string | null;
  created_at: string;
  updated_at: string;
}

export interface StudyGoalRecord {
  id: string;
  subject_id: string | null;
  title: string;
  daily_review_target: number;
  daily_minutes_target: number;
  weekly_minutes_target: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}

export interface DailyActivityPoint {
  date: string;
  reviews_count: number;
  study_minutes: number;
}

export interface SubjectProgressItem {
  subject_id: string;
  subject_name: string;
  total_cards: number;
  mastered_cards: number;
  due_cards: number;
  quiz_accuracy_pct: number | null;
  estimated_retention_pct: number | null;
}

export interface TopicProgressItem {
  syllabus_node_id: string;
  title: string;
  status: string;
  total_cards: number;
  due_cards: number;
}

export interface UpcomingWorkloadPoint {
  date: string;
  due_count: number;
}

export interface StudyDashboardData {
  local_date: string;
  due_today_count: number;
  new_cards_count: number;
  overdue_count: number;
  completed_reviews_today: number;
  study_seconds_today: number;
  total_active_cards: number;
  draft_cards_count: number;
  weekly_activity: DailyActivityPoint[];
  subject_progress: SubjectProgressItem[];
  topic_progress: TopicProgressItem[];
  upcoming_workload: UpcomingWorkloadPoint[];
  estimated_retention_pct: number | null;
}

export interface WeakTopicItem {
  label: string;
  quiz_accuracy_pct: number | null;
  lapses_count: number;
}

export interface RepeatedWrongQuestionItem {
  question_id: string;
  quiz_id: string;
  question_text: string;
  wrong_count: number;
  source_title: string;
}

export interface StudyAnalyticsData {
  daily_study_minutes: number;
  weekly_study_minutes: number;
  due_now_count: number;
  completed_today_count: number;
  review_completion_rate_pct: number | null;
  overall_quiz_accuracy_pct: number | null;
  estimated_retention_pct: number | null;
  disclaimer: string;
  subject_progress: SubjectProgressItem[];
  weak_topics: WeakTopicItem[];
  repeatedly_incorrect: RepeatedWrongQuestionItem[];
  weekly_activity: DailyActivityPoint[];
  recent_attempts: QuizAttemptRecord[];
}

export interface StudySourceInput {
  source_type: "note" | "pdf" | "ocr" | "voice" | string;
  source_id: string;
}

// ==================== PHASE 6: KNOWLEDGE GRAPH & PKM TYPES ====================

export interface KnowledgeEntityRecord {
  id: string;
  entity_type: string;
  ref_id: string | null;
  title: string;
  summary: string;
  is_archived: boolean;
  deleted_at: string | null;
  degree: number;
  incoming_count: number;
  outgoing_count: number;
  last_accessed_at: string;
  created_at: string;
  updated_at: string;
}

export interface KnowledgeRelationshipRecord {
  id: string;
  source_entity_id: string;
  source_title: string;
  target_entity_id: string;
  target_title: string;
  relationship_type: string;
  custom_label: string | null;
  is_bidirectional: boolean;
  description: string;
  confidence: number;
  origin: string;
  created_at: string;
  updated_at: string;
}

export interface GraphSubgraph {
  nodes: KnowledgeEntityRecord[];
  edges: KnowledgeRelationshipRecord[];
  total_entities_count: number;
  total_relationships_count: number;
  depth_used: number;
}

export interface ConceptRecord {
  id: string;
  name: string;
  category: string;
  definition: string;
  language: string;
  source_type: string | null;
  source_id: string | null;
  source_excerpt: string | null;
  status: "pending" | "approved" | "rejected" | string;
  created_at: string;
  updated_at: string;
}

export interface ConnectionSuggestionRecord {
  id: string;
  suggestion_kind: string;
  source_entity_id: string;
  source_title: string;
  target_entity_id: string;
  target_title: string;
  suggested_rel_type: string;
  reason: string;
  evidence_excerpt: string;
  conflict_nuance: string | null;
  similarity_score: number;
  status: "pending" | "accepted" | "rejected" | "dismissed" | string;
  created_at: string;
}

export interface KnowledgeAuditRecord {
  id: string;
  action_type: string;
  target_type: string;
  target_id: string;
  details_json: string;
  created_at: string;
}

export interface KnowledgeExplorerSnapshot {
  matched_entities: KnowledgeEntityRecord[];
  matched_concepts: ConceptRecord[];
  recently_accessed: KnowledgeEntityRecord[];
  most_connected: KnowledgeEntityRecord[];
  isolated_notes: KnowledgeEntityRecord[];
  recent_relationships: KnowledgeRelationshipRecord[];
  recent_audit: KnowledgeAuditRecord[];
}

export interface ConceptMapRecord {
  id: string;
  title: string;
  map_type: string;
  description: string;
  created_at: string;
  updated_at: string;
}

export interface ConceptMapNodeRecord {
  id: string;
  map_id: string;
  label: string;
  notes: string;
  group_label: string | null;
  color: string;
  x: number;
  y: number;
  linked_entity_id: string | null;
}

export interface ConceptMapEdgeRecord {
  id: string;
  map_id: string;
  source_node_id: string;
  target_node_id: string;
  label: string;
  direction: "forward" | "backward" | "bidirectional" | string;
}

export interface ConceptMapDetail {
  map: ConceptMapRecord;
  nodes: ConceptMapNodeRecord[];
  edges: ConceptMapEdgeRecord[];
}

export interface ResearchProjectRecord {
  id: string;
  title: string;
  description: string;
  hypothesis: string;
  status: string;
  created_at: string;
  updated_at: string;
}

export interface ResearchQuestionRecord {
  id: string;
  project_id: string;
  question_text: string;
  status: string;
  answer_summary: string;
  created_at: string;
}

export interface ResearchSourceRecord {
  id: string;
  project_id: string;
  source_type: string;
  source_id: string;
  title: string;
  is_external: boolean;
  url: string | null;
  publisher_domain: string | null;
  notes: string;
  created_at: string;
}

export interface ResearchFindingRecord {
  id: string;
  project_id: string;
  question_id: string | null;
  finding_type: string;
  content: string;
  source_ref_id: string | null;
  source_title: string;
  source_excerpt: string;
  is_verified: boolean;
  created_at: string;
}

export interface ResearchProjectDetail {
  project: ResearchProjectRecord;
  questions: ResearchQuestionRecord[];
  sources: ResearchSourceRecord[];
  findings: ResearchFindingRecord[];
}

// ==================== PHASE 7: PRODUCTIVITY, TASKS, PROJECTS, GOALS & CALENDAR ====================

export interface SubtaskRecord {
  id: string;
  task_id: string;
  title: string;
  is_completed: boolean;
  sort_order: number;
}

export interface TaskRecord {
  id: string;
  title: string;
  description: string;
  priority: "low" | "medium" | "high" | "critical" | string;
  status: "inbox" | "next" | "in_progress" | "waiting" | "completed" | "cancelled" | string;
  start_date: string | null;
  due_date: string | null;
  completed_at: string | null;
  estimated_mins: number;
  actual_mins: number;
  tags_csv: string;
  project_id: string | null;
  goal_id: string | null;
  linked_note_id: string | null;
  linked_research_project_id: string | null;
  recurrence_rule: string | null;
  is_draft: boolean;
  is_archived: boolean;
  deleted_at: string | null;
  is_overdue: boolean;
  subtasks: SubtaskRecord[];
  dependency_ids: string[];
  created_at: string;
  updated_at: string;
}

export interface CreateTaskInput {
  title: string;
  description?: string;
  priority?: string;
  status?: string;
  start_date?: string | null;
  due_date?: string | null;
  estimated_mins?: number;
  tags_csv?: string;
  project_id?: string | null;
  goal_id?: string | null;
  linked_note_id?: string | null;
  linked_research_project_id?: string | null;
  recurrence_rule?: string | null;
  is_draft?: boolean;
}

export interface TaskSearchFilter {
  query?: string | null;
  status?: string | null;
  priority?: string | null;
  project_id?: string | null;
  goal_id?: string | null;
  include_drafts?: boolean;
  drafts_only?: boolean;
  include_archived?: boolean;
  include_deleted?: boolean;
  limit?: number;
  offset?: number;
}

export interface ProjectMilestoneRecord {
  id: string;
  project_id: string;
  title: string;
  due_date: string | null;
  is_completed: boolean;
  completed_at: string | null;
}

export interface ProjectLinkItem {
  id: string;
  entity_type: string;
  entity_id: string;
  title: string;
}

export interface ProjectRecord {
  id: string;
  name: string;
  description: string;
  objective: string;
  start_date: string | null;
  target_date: string | null;
  status: string;
  priority: string;
  linked_goal_id: string | null;
  linked_research_project_id: string | null;
  total_tasks: number;
  completed_tasks: number;
  total_milestones: number;
  completed_milestones: number;
  progress_pct: number;
  created_at: string;
  updated_at: string;
}

export interface ProjectDetail {
  project: ProjectRecord;
  tasks: TaskRecord[];
  milestones: ProjectMilestoneRecord[];
  links: ProjectLinkItem[];
}

export interface GoalMilestoneRecord {
  id: string;
  goal_id: string;
  title: string;
  target_date: string | null;
  is_completed: boolean;
  completed_at: string | null;
}

export interface GoalRecord {
  id: string;
  title: string;
  description: string;
  category: string;
  horizon: string;
  target_metric: string;
  current_value: number;
  target_value: number;
  target_date: string | null;
  status: string;
  success_criteria: string;
  linked_note_id: string | null;
  linked_concept_id: string | null;
  confirmed_complete: boolean;
  progress_pct: number;
  milestones: GoalMilestoneRecord[];
  created_at: string;
  updated_at: string;
}

export interface CalendarEventRecord {
  id: string;
  title: string;
  description: string;
  event_type: string;
  start_at: string;
  end_at: string;
  is_all_day: boolean;
  recurrence_rule: string | null;
  timezone_offset_mins: number;
  linked_task_id: string | null;
  linked_project_id: string | null;
  has_conflict: boolean;
  item_kind: "event" | "task_due" | "milestone" | "study_session" | string;
}

export interface HabitRecord {
  id: string;
  title: string;
  description: string;
  habit_kind: "positive" | "reduction" | string;
  frequency: string;
  target_per_week: number;
  status: string;
  current_streak: number;
  logs_last_7_days: number;
  completion_rate_30d_pct: number;
  recent_dates: string[];
  created_at: string;
}

export interface ReminderRecord {
  id: string;
  target_type: string;
  target_id: string | null;
  title: string;
  remind_at: string;
  snoozed_until: string | null;
  status: string;
  timezone_offset_mins: number;
  created_at: string;
}

export interface FocusSessionRecord {
  id: string;
  task_id: string | null;
  project_id: string | null;
  goal_id: string | null;
  title: string;
  status: "active" | "paused" | "completed" | string;
  started_at: string;
  last_resumed_at: string | null;
  paused_at: string | null;
  completed_at: string | null;
  active_seconds: number;
  notes: string;
}

export interface DailyPlanRecord {
  plan_date: string;
  priorities: string[];
  time_blocks_json: string;
  eod_review: string;
  is_approved: boolean;
}

export interface DailyPlannerView {
  plan_date: string;
  today_tasks: TaskRecord[];
  overdue_tasks: TaskRecord[];
  events: CalendarEventRecord[];
  due_reminders: ReminderRecord[];
  study_revisions_due: number;
  plan: DailyPlanRecord;
}

export interface ProductivityAuditRecord {
  id: string;
  action_type: string;
  entity_type: string;
  entity_id: string;
  details_json: string;
  created_at: string;
}

export interface ProductivityDashboardData {
  local_date: string;
  open_tasks_count: number;
  completed_tasks_count: number;
  overdue_tasks_count: number;
  draft_tasks_count: number;
  task_completion_rate_pct: number | null;
  scheduled_minutes_total: number;
  tracked_active_minutes_total: number;
  estimated_task_minutes_open: number;
  actual_task_minutes_logged: number;
  active_projects: ProjectRecord[];
  goals: GoalRecord[];
  habits: HabitRecord[];
  upcoming_events: CalendarEventRecord[];
  recent_history: ProductivityAuditRecord[];
}

export interface DailyAiPlanSuggestion {
  plan_date: string;
  suggested_priorities: string[];
  summary_markdown: string;
  requires_approval: boolean;
}

// ==================== PHASE 8: PERSONAL FINANCE TYPES ====================

export interface FinanceLockStatus {
  lock_enabled: boolean;
  default_currency: string;
}

export interface FinanceAccountRecord {
  id: string;
  name: string;
  account_type: string;
  currency: string;
  opening_balance_minor: number;
  current_balance_minor: number;
  formatted_balance: string;
  institution: string;
  is_archived: boolean;
  created_at: string;
}

export interface FinanceCategoryRecord {
  id: string;
  name: string;
  category_type: "income" | "expense" | string;
  parent_id: string | null;
  is_default: boolean;
}

export interface FinanceTransactionRecord {
  id: string;
  tx_type: "income" | "expense" | "transfer" | string;
  title: string;
  amount_minor: number;
  formatted_amount: string;
  currency: string;
  tx_date: string;
  account_id: string;
  account_name: string;
  to_account_id: string | null;
  to_account_name: string | null;
  category_id: string | null;
  category_name: string | null;
  payment_method: string;
  description: string;
  tags_csv: string;
  notes: string;
  receipt_path: string | null;
  is_archived: boolean;
  created_at: string;
}

export interface CreateTransactionInput {
  tx_type: string;
  title: string;
  amount_decimal: string;
  currency?: string | null;
  tx_date: string;
  account_id: string;
  to_account_id?: string | null;
  category_id?: string | null;
  payment_method?: string;
  description?: string;
  tags_csv?: string;
  notes?: string;
  receipt_path?: string | null;
  allow_duplicate?: boolean;
}

export interface TransactionFilter {
  query?: string | null;
  tx_type?: string | null;
  account_id?: string | null;
  category_id?: string | null;
  start_date?: string | null;
  end_date?: string | null;
  limit?: number;
  offset?: number;
}

export interface BudgetCategoryAllocation {
  id: string;
  category_id: string;
  category_name: string;
  limit_minor: number;
  spent_minor: number;
  utilization_pct: number;
}

export interface FinanceBudgetRecord {
  id: string;
  name: string;
  period_type: string;
  period_key: string;
  start_date: string;
  end_date: string;
  overall_limit_minor: number;
  actual_spent_minor: number;
  remaining_minor: number;
  utilization_pct: number;
  overspent: boolean;
  currency: string;
  categories: BudgetCategoryAllocation[];
}

export interface SavingsGoalRecord {
  id: string;
  name: string;
  category: string;
  target_amount_minor: number;
  current_saved_minor: number;
  monthly_target_minor: number;
  progress_pct: number;
  currency: string;
  target_date: string | null;
  linked_account_id: string | null;
  linked_goal_id: string | null;
  status: string;
}

export interface DebtRecord {
  id: string;
  name: string;
  debt_type: string;
  lender: string;
  principal_minor: number;
  outstanding_minor: number;
  paid_pct: number;
  interest_rate_bps: number | null;
  emi_minor: number | null;
  due_day_of_month: number | null;
  currency: string;
  linked_project_id: string | null;
  status: string;
}

export interface RecurringRuleRecord {
  id: string;
  title: string;
  tx_type: string;
  amount_minor: number;
  currency: string;
  account_id: string;
  to_account_id: string | null;
  category_id: string | null;
  frequency: string;
  next_due_date: string;
  last_posted_date: string | null;
  status: string;
  require_confirmation: boolean;
  missed_count: number;
}

export interface CsvPreviewRow {
  line_number: number;
  tx_date: string;
  tx_type: string;
  title: string;
  amount_minor: number;
  category_name: string;
  is_duplicate: boolean;
  error: string | null;
}

export interface CsvImportReport {
  imported_count: number;
  skipped_duplicates: number;
  error_count: number;
}

export interface CategorySpendItem {
  category_name: string;
  spent_minor: number;
}

export interface MonthlyCashFlowPoint {
  month: string;
  income_minor: number;
  expense_minor: number;
  net_minor: number;
}

export interface FinanceDashboardData {
  currency: string;
  month_key: string;
  total_income_minor: number;
  total_expenses_minor: number;
  net_cash_flow_minor: number;
  cash_balance_minor: number;
  account_balance_total_minor: number;
  total_savings_minor: number;
  total_debt_outstanding_minor: number;
  net_worth_minor: number;
  category_spending: CategorySpendItem[];
  monthly_cash_flow: MonthlyCashFlowPoint[];
  accounts: FinanceAccountRecord[];
  budgets: FinanceBudgetRecord[];
  upcoming_recurring: RecurringRuleRecord[];
}

export interface FinanceAiInsightResponse {
  month_key: string;
  analysis_markdown: string;
  calculation_basis: string[];
  disclaimer: string;
}

export interface VaultFolderRecord {
  id: string;
  name: string;
  parent_id: string | null;
  created_at: string;
}

export interface VaultExtractedFieldRecord {
  id: string;
  vault_doc_id: string;
  field_name: string;
  display_value: string;
  confidence: number | null;
  page_number: number | null;
  is_sensitive: boolean;
  status: string;
  source_excerpt: string;
}

export interface VaultDocumentVersionRecord {
  id: string;
  vault_doc_id: string;
  version_num: number;
  sha256_hash: string;
  file_size_bytes: number;
  notes: string;
  created_at: string;
}

export interface VaultExpiryRecord {
  id: string;
  vault_doc_id: string;
  doc_title: string;
  lifecycle_type: string;
  expiry_date: string;
  renewal_status: string;
  renewed_at: string | null;
  notes: string;
  days_remaining: number;
}

export interface VaultReminderRecord {
  id: string;
  expiry_id: string;
  vault_doc_id: string;
  doc_title: string;
  days_before: number;
  remind_on_date: string;
  status: string;
}

export interface VaultDocumentRecord {
  id: string;
  linked_document_id: string | null;
  folder_id: string | null;
  title: string;
  original_filename: string;
  mime_ext: string;
  file_size_bytes: number;
  sha256_hash: string;
  category: string;
  ai_suggested_category: string | null;
  category_approved: boolean;
  description: string;
  tags: string;
  is_favorite: boolean;
  is_archived: boolean;
  deleted_at: string | null;
  active_version_num: number;
  created_at: string;
  updated_at: string;
}

export interface VaultDocumentDetail {
  document: VaultDocumentRecord;
  plain_text_preview: string;
  extracted_fields: VaultExtractedFieldRecord[];
  versions: VaultDocumentVersionRecord[];
  expiries: VaultExpiryRecord[];
}

export interface VaultVersionDiff {
  version_a: number;
  version_b: number;
  added_lines: string[];
  removed_lines: string[];
  disclaimer: string;
}

export interface VaultSearchFilter {
  query?: string | null;
  category?: string | null;
  folder_id?: string | null;
  mime_ext?: string | null;
  expiring_only: boolean;
  include_archived: boolean;
  limit?: number | null;
  offset?: number | null;
}

export interface VaultBackupManifest {
  created_at: string;
  document_count: number;
  total_bytes: number;
  verified_hashes: number;
}

export interface VaultAiAnswerResponse {
  vault_doc_id: string;
  answer: string;
  disclaimer: string;
}

export interface SyncStatusSummary {
  sync_enabled: boolean;
  server_url: string;
  account_id: string;
  device_id: string;
  device_name: string;
  recovery_fingerprint: string;
  last_pulled_seq: number;
  lamport_clock: number;
  pending_outbox_count: number;
  unresolved_conflicts_count: number;
  last_sync_at: string | null;
  last_sync_error: string | null;
  key_storage_note: string;
}

export interface SyncSetupResult {
  status: SyncStatusSummary;
  recovery_key_hex: string;
  bearer_token_preview: string;
}

export interface SyncConflictRecord {
  id: string;
  entity_type: string;
  entity_id: string;
  local_snapshot_json: string;
  remote_snapshot_json: string;
  remote_device_id: string;
  remote_lamport_clock: number;
  resolution_status: string;
  created_at: string;
}

export interface SyncRunReport {
  pushed_count: number;
  pulled_count: number;
  conflicts_detected: number;
  new_cursor_seq: number;
}

export interface SyncDeviceItem {
  device_id: string;
  device_name: string;
  platform: string;
  revoked: boolean;
  last_seen_at: string;
}

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

async function callBackend<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Tauri desktop runtime is not active. Launch with `npm run tauri dev` to connect to the Rust backend and SQLite."
    );
  }
  return invoke<T>(cmd, args);
}

export const tauriApi = {
  getSystemStatus: () => callBackend<SystemStatus>("get_system_status"),
  listNotes: () => callBackend<NoteRecord[]>("list_notes"),
  queryNotes: (params: {
    filter: string;
    folderId?: string | null;
    tagName?: string | null;
    sortBy?: "updated_at" | "created_at" | "title";
    sortDir?: "asc" | "desc";
    limit?: number;
    offset?: number;
  }) =>
    callBackend<NoteRecord[]>("query_notes", {
      filter: params.filter,
      folderId: params.folderId ?? null,
      tagName: params.tagName ?? null,
      sortBy: params.sortBy ?? "updated_at",
      sortDir: params.sortDir ?? "desc",
      limit: params.limit ?? 100,
      offset: params.offset ?? 0,
    }),
  getNote: (id: string) => callBackend<NoteRecord>("get_note", { id }),
  saveNote: (params: {
    id?: string | null;
    title: string;
    content: string;
    folderId?: string | null;
    tags?: string[] | null;
    targetFilename?: string | null;
    confirmOverwrite?: boolean;
  }) =>
    callBackend<SaveNoteResponse>("save_note", {
      id: params.id ?? null,
      title: params.title,
      content: params.content,
      folderId: params.folderId ?? null,
      tags: params.tags ?? null,
      targetFilename: params.targetFilename ?? null,
      confirmOverwrite: params.confirmOverwrite ?? false,
    }),
  renameNote: (id: string, newTitle: string) =>
    callBackend<RenameNoteResponse>("rename_note", { id, newTitle }),
  deleteNote: (id: string) => callBackend<void>("delete_note", { id }),
  restoreNote: (id: string) => callBackend<NoteRecord>("restore_note", { id }),
  permanentDeleteNote: (id: string, confirmDelete: boolean) =>
    callBackend<void>("permanent_delete_note", { id, confirmDelete }),
  toggleFavorite: (id: string) => callBackend<NoteRecord>("toggle_favorite", { id }),
  setArchived: (id: string, archived: boolean) =>
    callBackend<NoteRecord>("set_archived", { id, archived }),
  moveNoteToFolder: (noteId: string, folderId: string | null) =>
    callBackend<NoteRecord>("move_note_to_folder", { noteId, folderId }),

  listFolders: () => callBackend<FolderRecord[]>("list_folders"),
  createFolder: (name: string, parentId?: string | null) =>
    callBackend<FolderRecord>("create_folder", { name, parentId: parentId ?? null }),
  renameFolder: (folderId: string, newName: string) =>
    callBackend<FolderRecord>("rename_folder", { folderId, newName }),
  deleteFolder: (folderId: string, moveNotesToFolderId: string | null, confirm: boolean) =>
    callBackend<void>("delete_folder", { folderId, moveNotesToFolderId, confirm }),

  listTags: (search?: string) => callBackend<TagRecord[]>("list_tags", { search: search ?? null }),
  assignTagToNote: (noteId: string, tagName: string) =>
    callBackend<NoteRecord>("assign_tag_to_note", { noteId, tagName }),
  removeTagFromNote: (noteId: string, tagName: string) =>
    callBackend<NoteRecord>("remove_tag_from_note", { noteId, tagName }),

  searchNotes: (params: {
    query: string;
    titleOnly?: boolean;
    exactPhrase?: boolean;
    tagFilter?: string | null;
    folderFilter?: string | null;
    limit?: number;
  }) =>
    callBackend<SearchHit[]>("search_notes", {
      query: params.query,
      titleOnly: params.titleOnly ?? false,
      exactPhrase: params.exactPhrase ?? false,
      tagFilter: params.tagFilter ?? null,
      folderFilter: params.folderFilter ?? null,
      limit: params.limit ?? 50,
    }),
  listRecentSearches: () => callBackend<RecentSearchItem[]>("list_recent_searches"),
  clearRecentSearches: () => callBackend<void>("clear_recent_searches"),

  getNoteRelationships: (noteId: string) =>
    callBackend<NoteRelationships>("get_note_relationships", { noteId }),
  listOrphanNotes: () => callBackend<NoteSummaryItem[]>("list_orphan_notes"),
  autocompleteNoteTitles: (prefix: string) =>
    callBackend<NoteSummaryItem[]>("autocomplete_note_titles", { prefix }),

  createBackup: () => callBackend<BackupManifest>("create_backup"),
  listBackups: () => callBackend<BackupSummary[]>("list_backups"),
  verifyBackup: (backupName: string) =>
    callBackend<BackupManifest>("verify_backup", { backupName }),
  restoreBackup: (backupName: string, confirmRestore: boolean) =>
    callBackend<BackupManifest>("restore_backup", { backupName, confirmRestore }),

  importMarkdownFiles: (files: ImportMarkdownInput[]) =>
    callBackend<ImportReport>("import_markdown_files", { files }),
  exportNotes: (noteIds?: string[] | null) =>
    callBackend<ExportReport>("export_notes", { noteIds: noteIds ?? null }),

  checkOllamaStatus: () => callBackend<OllamaStatus>("check_ollama_status"),
  ollamaChat: (prompt: string, model?: string) =>
    callBackend<OllamaChatResult>("ollama_chat", { prompt, model: model ?? null }),
  ollamaEmbed: (text: string, model?: string) =>
    callBackend<OllamaEmbedResult>("ollama_embed", { text, model: model ?? null }),
  checkWhisperStatus: () => callBackend<WhisperStatus>("check_whisper_status"),
  checkOcrStatus: () => callBackend<OcrStatus>("check_ocr_status"),
  getOcrLanguages: () => callBackend<string[]>("get_ocr_languages"),
  extractTextFromImage: (pageId: string, language = "eng+hin", psm = 6) =>
    callBackend<OcrExtractionResult>("extract_text_from_image", { pageId, language, psm }),
  extractTextFromPdfPage: (params: {
    documentId: string;
    pageNumber: number;
    pngBase64: string;
    extractedPdfText?: string | null;
    forceOcr?: boolean;
    language?: string;
    psm?: number;
  }) =>
    callBackend<DocumentPageView>("extract_text_from_pdf_page", {
      documentId: params.documentId,
      pageNumber: params.pageNumber,
      pngBase64: params.pngBase64,
      extractedPdfText: params.extractedPdfText ?? null,
      forceOcr: params.forceOcr ?? false,
      language: params.language ?? "eng+hin",
      psm: params.psm ?? 6,
    }),
  processDocumentOcr: (params: {
    documentId: string;
    pageIds?: string[] | null;
    language?: string;
    psm?: number;
  }) =>
    callBackend<BatchOcrSummary>("process_document_ocr", {
      documentId: params.documentId,
      pageIds: params.pageIds ?? null,
      language: params.language ?? "eng+hin",
      psm: params.psm ?? 6,
    }),
  cancelOcrProcessing: () => callBackend<void>("cancel_ocr_processing"),
  listDocuments: () => callBackend<DocumentRecord[]>("list_documents"),
  getDocumentDetail: (documentId: string) =>
    callBackend<DocumentDetail>("get_document_detail", { documentId }),
  importDocumentImages: (paths: string[], title?: string | null) =>
    callBackend<DocumentDetail>("import_document_images", { paths, title: title ?? null }),
  importImageBytes: (params: {
    documentId?: string | null;
    title?: string | null;
    filename: string;
    base64Data: string;
    docType: "image" | "camera";
  }) =>
    callBackend<DocumentDetail>("import_image_bytes", {
      documentId: params.documentId ?? null,
      title: params.title ?? null,
      filename: params.filename,
      base64Data: params.base64Data,
      docType: params.docType,
    }),
  importPdfDocument: (path: string, pageCount?: number) =>
    callBackend<DocumentDetail>("import_pdf_document", { path, pageCount: pageCount ?? 0 }),
  importPdfBytes: (filename: string, base64Data: string, pageCount?: number) =>
    callBackend<DocumentDetail>("import_pdf_bytes", {
      filename,
      base64Data,
      pageCount: pageCount ?? 0,
    }),
  upsertPdfPageRender: (params: {
    documentId: string;
    pageNumber: number;
    pngBase64: string;
    extractedPdfText?: string | null;
  }) =>
    callBackend<DocumentPageView>("upsert_pdf_page_render", {
      documentId: params.documentId,
      pageNumber: params.pageNumber,
      pngBase64: params.pngBase64,
      extractedPdfText: params.extractedPdfText ?? null,
    }),
  detectDocumentCorners: (pageId: string) =>
    callBackend<DocumentDetectResult>("detect_document_corners", { pageId }),
  applyPageProcessing: (pageId: string, options: PageProcessOptions) =>
    callBackend<DocumentPageView>("apply_page_processing", { pageId, options }),
  removeDocumentPage: (documentId: string, pageId: string, confirm: boolean) =>
    callBackend<DocumentDetail>("remove_document_page", { documentId, pageId, confirm }),
  reorderDocumentPages: (documentId: string, orderedPageIds: string[]) =>
    callBackend<DocumentDetail>("reorder_document_pages", { documentId, orderedPageIds }),
  retakeDocumentPage: (pageId: string, pngBase64: string) =>
    callBackend<DocumentPageView>("retake_document_page", { pageId, pngBase64 }),
  saveOcrCorrection: (pageId: string, correctedText: string) =>
    callBackend<void>("save_ocr_correction", { pageId, correctedText }),
  saveOcrAsNote: (documentId: string, noteTitle?: string | null) =>
    callBackend<NoteRecord>("save_ocr_as_note", { documentId, noteTitle: noteTitle ?? null }),
  appendOcrToNote: (documentId: string, noteId: string, confirmAppend: boolean) =>
    callBackend<NoteRecord>("append_ocr_to_note", { documentId, noteId, confirmAppend }),
  linkDocumentToNote: (noteId: string, documentId: string) =>
    callBackend<void>("link_document_to_note", { noteId, documentId }),
  getNoteLinkedDocuments: (noteId: string) =>
    callBackend<DocumentRecord[]>("get_note_linked_documents", { noteId }),
  searchOcrDocuments: (query: string, limit = 30) =>
    callBackend<OcrSearchHit[]>("search_ocr_documents", { query, limit }),
  readDocumentImage: (pageId: string, variant: "thumbnail" | "original" | "processed") =>
    callBackend<string>("read_document_image", { pageId, variant }),
  readDocumentPdf: (documentId: string) =>
    callBackend<string>("read_document_pdf", { documentId }),
  getAvailableWhisperModels: () => callBackend<WhisperModelInfo[]>("get_available_whisper_models"),
  getTranscriptionStatus: () => callBackend<TranscriptionStatusSnapshot>("get_transcription_status"),
  cancelTranscription: () => callBackend<void>("cancel_transcription"),
  saveRecordingWav: (params: { title?: string | null; wavBase64: string; durationMs?: number }) =>
    callBackend<RecordingDetail>("save_recording_wav", {
      title: params.title ?? null,
      wavBase64: params.wavBase64,
      durationMs: params.durationMs ?? null,
    }),
  saveTempRecoveryWav: (wavBase64: string) =>
    callBackend<void>("save_temp_recovery_wav", { wavBase64 }),
  clearTempRecoveryWav: () => callBackend<void>("clear_temp_recovery_wav"),
  listRecordings: () => callBackend<RecordingRecord[]>("list_recordings"),
  getRecordingDetail: (recordingId: string) =>
    callBackend<RecordingDetail>("get_recording_detail", { recordingId }),
  renameRecording: (recordingId: string, newTitle: string) =>
    callBackend<RecordingRecord>("rename_recording", { recordingId, newTitle }),
  deleteRecording: (recordingId: string, confirmDelete: boolean) =>
    callBackend<void>("delete_recording", { recordingId, confirmDelete }),
  readRecordingAudio: (recordingId: string) =>
    callBackend<string>("read_recording_audio", { recordingId }),
  transcribeAudio: (params: {
    recordingId: string;
    language?: string;
    modelName?: string | null;
    confirmReplaceEdits?: boolean;
  }) =>
    callBackend<RecordingDetail>("transcribe_audio", {
      recordingId: params.recordingId,
      language: params.language ?? "auto",
      modelName: params.modelName ?? null,
      confirmReplaceEdits: params.confirmReplaceEdits ?? false,
    }),
  updateTranscriptSegment: (segmentId: string, correctedText: string) =>
    callBackend<void>("update_transcript_segment", { segmentId, correctedText }),
  mergeTranscriptSegments: (recordingId: string, firstSegmentId: string, secondSegmentId: string) =>
    callBackend<RecordingDetail>("merge_transcript_segments", {
      recordingId,
      firstSegmentId,
      secondSegmentId,
    }),
  splitTranscriptSegment: (segmentId: string, splitCharIndex: number) =>
    callBackend<RecordingDetail>("split_transcript_segment", { segmentId, splitCharIndex }),
  saveTranscriptAsNote: (params: {
    recordingId: string;
    noteTitle?: string | null;
    summaryDraft?: string | null;
  }) =>
    callBackend<NoteRecord>("save_transcript_as_note", {
      recordingId: params.recordingId,
      noteTitle: params.noteTitle ?? null,
      summaryDraft: params.summaryDraft ?? null,
    }),
  appendTranscriptToNote: (params: {
    recordingId: string;
    noteId: string;
    summaryDraft?: string | null;
    confirmAppend: boolean;
  }) =>
    callBackend<NoteRecord>("append_transcript_to_note", {
      recordingId: params.recordingId,
      noteId: params.noteId,
      summaryDraft: params.summaryDraft ?? null,
      confirmAppend: params.confirmAppend,
    }),
  linkRecordingToNote: (noteId: string, recordingId: string) =>
    callBackend<void>("link_recording_to_note", { noteId, recordingId }),
  getNoteLinkedRecordings: (noteId: string) =>
    callBackend<RecordingRecord[]>("get_note_linked_recordings", { noteId }),
  searchTranscripts: (query: string, limit = 30) =>
    callBackend<TranscriptSearchHit[]>("search_transcripts", { query, limit }),
  aiAssistTranscript: (recordingId: string, task: string) =>
    callBackend<OllamaChatResult>("ai_assist_transcript", { recordingId, task }),

  getIndexingStatus: () => callBackend<IndexingStatusSummary>("get_indexing_status"),
  listKnowledgeSources: () => callBackend<KnowledgeSourceItem[]>("list_knowledge_sources"),
  indexKnowledgeBase: (params?: {
    targetSourceId?: string | null;
    retryFailedOnly?: boolean;
    chunkSizeTokens?: number;
    chunkOverlapTokens?: number;
  }) =>
    callBackend<IndexRunReport>("index_knowledge_base", {
      targetSourceId: params?.targetSourceId ?? null,
      retryFailedOnly: params?.retryFailedOnly ?? false,
      chunkSizeTokens: params?.chunkSizeTokens ?? 480,
      chunkOverlapTokens: params?.chunkOverlapTokens ?? 64,
    }),
  pauseIndexing: () => callBackend<void>("pause_indexing"),
  resumeIndexing: () => callBackend<void>("resume_indexing"),
  cancelIndexing: () => callBackend<void>("cancel_indexing"),
  removeDeletedFromIndex: () => callBackend<number>("remove_deleted_from_index"),
  rebuildKnowledgeIndex: (confirmRebuild: boolean) =>
    callBackend<void>("rebuild_knowledge_index", { confirmRebuild }),

  searchKnowledgeBase: (params: {
    query: string;
    mode: "hybrid" | "semantic" | "keyword";
    sourceType?: string | null;
    folder?: string | null;
    tag?: string | null;
    topK?: number;
    semanticWeight?: number;
    keywordWeight?: number;
    minScore?: number;
  }) =>
    callBackend<HybridSearchResponse>("search_knowledge_base", {
      params: {
        query: params.query,
        mode: params.mode,
        source_type: params.sourceType ?? null,
        folder: params.folder ?? null,
        tag: params.tag ?? null,
        top_k: params.topK ?? 5,
        semantic_weight: params.semanticWeight ?? 1.2,
        keyword_weight: params.keywordWeight ?? 1.0,
        min_score: params.minScore ?? 0.2,
      },
    }),
  retrieveSources: (query: string, topK = 5) =>
    callBackend<RetrievedSourceChunk[]>("retrieve_sources", { query, topK }),
  askKnowledgeBase: (params: {
    conversationId?: string | null;
    question: string;
    mode?: "hybrid" | "semantic" | "keyword";
    sourceType?: string | null;
    folder?: string | null;
    tag?: string | null;
    topK?: number;
    semanticWeight?: number;
    keywordWeight?: number;
    minScore?: number;
  }) =>
    callBackend<RagAnswerResponse>("ask_knowledge_base", {
      conversationId: params.conversationId ?? null,
      question: params.question,
      mode: params.mode ?? "hybrid",
      sourceType: params.sourceType ?? null,
      folder: params.folder ?? null,
      tag: params.tag ?? null,
      topK: params.topK ?? 5,
      semanticWeight: params.semanticWeight ?? 1.2,
      keywordWeight: params.keywordWeight ?? 1.0,
      minScore: params.minScore ?? 0.22,
    }),
  cancelRagGeneration: () => callBackend<void>("cancel_rag_generation"),
  summarizeSource: (sourceId: string) =>
    callBackend<string>("summarize_source", { sourceId }),
  summarizeCollection: (sourceIds: string[]) =>
    callBackend<string>("summarize_collection", { sourceIds }),
  runKnowledgeTool: (params: {
    task: string;
    sourceIds: string[];
    targetLanguage?: string | null;
  }) =>
    callBackend<string>("run_knowledge_tool", {
      task: params.task,
      sourceIds: params.sourceIds,
      targetLanguage: params.targetLanguage ?? null,
    }),
  getRelatedContent: (sourceId: string, topK = 5) =>
    callBackend<RetrievedSourceChunk[]>("get_related_content", { sourceId, topK }),

  listConversations: () => callBackend<ConversationRecord[]>("list_conversations"),
  createConversation: (title?: string | null) =>
    callBackend<ConversationRecord>("create_conversation", { title: title ?? null }),
  renameConversation: (conversationId: string, newTitle: string) =>
    callBackend<void>("rename_conversation", { conversationId, newTitle }),
  deleteConversation: (conversationId: string, confirm: boolean) =>
    callBackend<void>("delete_conversation", { conversationId, confirm }),
  listChatMessages: (conversationId: string) =>
    callBackend<ChatMessageRecord[]>("list_chat_messages", { conversationId }),
  clearConversationMessages: (conversationId: string) =>
    callBackend<void>("clear_conversation_messages", { conversationId }),

  getInternetPolicy: () => callBackend<InternetPolicyStatus>("get_internet_policy"),
  setInternetPolicy: (enabled: boolean) =>
    callBackend<InternetPolicyStatus>("set_internet_policy", { enabled }),
  runHybridResearch: (params: {
    conversationId?: string | null;
    question: string;
    useInternet: boolean;
    sessionConsentGranted: boolean;
    mode?: string;
    sourceType?: string | null;
    folder?: string | null;
    tag?: string | null;
    topK?: number;
    semanticWeight?: number;
    keywordWeight?: number;
    minScore?: number;
  }) =>
    callBackend<HybridResearchResponse>("run_hybrid_research", {
      conversationId: params.conversationId ?? null,
      question: params.question,
      useInternet: params.useInternet,
      sessionConsentGranted: params.sessionConsentGranted,
      mode: params.mode ?? "hybrid",
      sourceType: params.sourceType ?? null,
      folder: params.folder ?? null,
      tag: params.tag ?? null,
      topK: params.topK ?? 5,
      semanticWeight: params.semanticWeight ?? 1.2,
      keywordWeight: params.keywordWeight ?? 1.0,
      minScore: params.minScore ?? 0.22,
    }),
  importExternalSourceAsNote: (
    result: ExternalWebResult,
    queryUsed: string,
    confirmImport: boolean
  ) =>
    callBackend<[NoteRecord, ExternalKnowledgeImportRecord]>(
      "import_external_source_as_note",
      { result, queryUsed, confirmImport }
    ),
  listImportedExternalKnowledge: () =>
    callBackend<ExternalKnowledgeImportRecord[]>("list_imported_external_knowledge"),
  deleteImportedExternalKnowledge: (importId: string, confirmDelete: boolean) =>
    callBackend<void>("delete_imported_external_knowledge", { importId, confirmDelete }),

  // Phase 5: Smart Study, Flashcards & Spaced Repetition
  studyListSubjects: () => callBackend<SubjectRecord[]>("study_list_subjects"),
  studyCreateSubject: (examTemplate: string, name: string, description: string, color?: string) =>
    callBackend<SubjectRecord>("study_create_subject", {
      examTemplate,
      name,
      description,
      color: color ?? null,
    }),
  studyDeleteSubject: (subjectId: string, confirm: boolean) =>
    callBackend<void>("study_delete_subject", { subjectId, confirm }),
  studySeedSyllabusTemplate: (templateName: string) =>
    callBackend<SubjectRecord[]>("study_seed_syllabus_template", { templateName }),
  studyListSyllabusNodes: (subjectId?: string | null) =>
    callBackend<SyllabusNodeRecord[]>("study_list_syllabus_nodes", { subjectId: subjectId ?? null }),
  studyCreateSyllabusNode: (
    subjectId: string,
    parentId: string | null,
    levelType: string,
    title: string,
    targetHours?: number
  ) =>
    callBackend<SyllabusNodeRecord>("study_create_syllabus_node", {
      subjectId,
      parentId,
      levelType,
      title,
      targetHours: targetHours ?? null,
    }),
  studyUpdateSyllabusNode: (
    nodeId: string,
    title?: string | null,
    status?: string | null,
    targetHours?: number | null
  ) =>
    callBackend<void>("study_update_syllabus_node", {
      nodeId,
      title: title ?? null,
      status: status ?? null,
      targetHours: targetHours ?? null,
    }),
  studyDeleteSyllabusNode: (nodeId: string, confirm: boolean) =>
    callBackend<void>("study_delete_syllabus_node", { nodeId, confirm }),
  studyImportSyllabusJson: (rawJson: string) =>
    callBackend<SubjectRecord>("study_import_syllabus_json", { rawJson }),
  studyLinkEntity: (syllabusNodeId: string, entityType: string, entityId: string) =>
    callBackend<void>("study_link_entity", { syllabusNodeId, entityType, entityId }),
  studyListSyllabusLinks: (syllabusNodeId: string) =>
    callBackend<SyllabusLinkRecord[]>("study_list_syllabus_links", { syllabusNodeId }),

  studyCreateFlashcard: (input: CreateFlashcardInput) =>
    callBackend<FlashcardRecord>("study_create_flashcard", { input }),
  studyBulkCreateFlashcards: (items: CreateFlashcardInput[]) =>
    callBackend<BulkCreateFlashcardsReport>("study_bulk_create_flashcards", { items }),
  studyApproveDraftFlashcards: (cardIds: string[]) =>
    callBackend<number>("study_approve_draft_flashcards", { cardIds }),
  studyUpdateFlashcard: (params: {
    cardId: string;
    front: string;
    back: string;
    explanation: string;
    tagsCsv: string;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    language?: string | null;
  }) =>
    callBackend<FlashcardRecord>("study_update_flashcard", {
      cardId: params.cardId,
      front: params.front,
      back: params.back,
      explanation: params.explanation,
      tagsCsv: params.tagsCsv,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      language: params.language ?? null,
    }),
  studySetFlashcardArchived: (cardId: string, archived: boolean) =>
    callBackend<void>("study_set_flashcard_archived", { cardId, archived }),
  studyDeleteFlashcard: (cardId: string, permanent: boolean, confirm: boolean) =>
    callBackend<void>("study_delete_flashcard", { cardId, permanent, confirm }),
  studyRestoreFlashcard: (cardId: string) =>
    callBackend<FlashcardRecord>("study_restore_flashcard", { cardId }),
  studySearchFlashcards: (filter: FlashcardSearchFilter) =>
    callBackend<FlashcardRecord[]>("study_search_flashcards", { filter }),
  studyExportFlashcardsJson: (subjectId?: string | null) =>
    callBackend<string>("study_export_flashcards_json", { subjectId: subjectId ?? null }),
  studyImportFlashcardsJson: (rawJson: string, subjectId?: string | null) =>
    callBackend<BulkCreateFlashcardsReport>("study_import_flashcards_json", {
      rawJson,
      subjectId: subjectId ?? null,
    }),

  studyGetDueFlashcards: (params: {
    tzOffsetMins: number;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    includeNew: boolean;
    limit?: number;
  }) =>
    callBackend<FlashcardRecord[]>("study_get_due_flashcards", {
      tzOffsetMins: params.tzOffsetMins,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      includeNew: params.includeNew,
      limit: params.limit ?? 50,
    }),
  studyReviewFlashcard: (
    cardId: string,
    rating: "again" | "hard" | "good" | "easy",
    sessionId: string | null,
    tzOffsetMins: number
  ) =>
    callBackend<FlashcardRecord>("study_review_flashcard", {
      cardId,
      rating,
      sessionId,
      tzOffsetMins,
    }),
  studyManualRescheduleFlashcard: (
    cardId: string,
    dueAtIso: string,
    newState?: string | null
  ) =>
    callBackend<FlashcardRecord>("study_manual_reschedule_flashcard", {
      cardId,
      dueAtIso,
      newState: newState ?? null,
    }),
  studyResetFlashcardHistory: (cardId: string, confirmReset: boolean) =>
    callBackend<FlashcardRecord>("study_reset_flashcard_history", { cardId, confirmReset }),

  studyGetOpenSession: () => callBackend<StudySessionRecord | null>("study_get_open_session"),
  studyStartSession: (
    subjectId?: string | null,
    syllabusNodeId?: string | null,
    goalText?: string | null
  ) =>
    callBackend<StudySessionRecord>("study_start_session", {
      subjectId: subjectId ?? null,
      syllabusNodeId: syllabusNodeId ?? null,
      goalText: goalText ?? null,
    }),
  studyPauseSession: (sessionId: string) =>
    callBackend<StudySessionRecord>("study_pause_session", { sessionId }),
  studyResumeSession: (sessionId: string) =>
    callBackend<StudySessionRecord>("study_resume_session", { sessionId }),
  studyFinishSession: (sessionId: string, notes?: string | null) =>
    callBackend<StudySessionRecord>("study_finish_session", {
      sessionId,
      notes: notes ?? null,
    }),
  studyUpdateSessionNotes: (sessionId: string, notes: string) =>
    callBackend<StudySessionRecord>("study_update_session_notes", { sessionId, notes }),
  studyListSessions: (limit = 25) =>
    callBackend<StudySessionRecord[]>("study_list_sessions", { limit }),

  studyListQuizzes: () => callBackend<QuizRecord[]>("study_list_quizzes"),
  studyGetQuizDetail: (quizId: string) =>
    callBackend<QuizDetail>("study_get_quiz_detail", { quizId }),
  studyStartQuizAttempt: (quizId: string) =>
    callBackend<QuizAttemptRecord>("study_start_quiz_attempt", { quizId }),
  studySubmitQuizAnswer: (
    attemptId: string,
    questionId: string,
    userAnswer: string,
    overrideCorrect?: boolean | null
  ) =>
    callBackend<QuizAnswerRecord>("study_submit_quiz_answer", {
      attemptId,
      questionId,
      userAnswer,
      overrideCorrect: overrideCorrect ?? null,
    }),
  studyCompleteQuizAttempt: (attemptId: string, durationSeconds: number) =>
    callBackend<QuizAttemptRecord>("study_complete_quiz_attempt", {
      attemptId,
      durationSeconds,
    }),
  studyListQuizAttempts: (quizId?: string | null) =>
    callBackend<QuizAttemptRecord[]>("study_list_quiz_attempts", { quizId: quizId ?? null }),
  studyListAttemptAnswers: (attemptId: string) =>
    callBackend<QuizAnswerRecord[]>("study_list_attempt_answers", { attemptId }),
  studyCreateRetakeIncorrectQuiz: (attemptId: string) =>
    callBackend<QuizDetail>("study_create_retake_incorrect_quiz", { attemptId }),
  studyDeleteQuiz: (quizId: string, confirm: boolean) =>
    callBackend<void>("study_delete_quiz", { quizId, confirm }),

  studySaveRevisionMaterial: (params: {
    materialType: string;
    title: string;
    content: string;
    language: string;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    sourceRefsJson?: string;
    isDraft?: boolean;
  }) =>
    callBackend<RevisionMaterialRecord>("study_save_revision_material", {
      materialType: params.materialType,
      title: params.title,
      content: params.content,
      language: params.language,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      sourceRefsJson: params.sourceRefsJson ?? "[]",
      isDraft: params.isDraft ?? true,
    }),
  studyUpdateRevisionMaterial: (params: {
    id: string;
    title: string;
    content: string;
    isDraft?: boolean | null;
    savedNoteId?: string | null;
  }) =>
    callBackend<RevisionMaterialRecord>("study_update_revision_material", {
      id: params.id,
      title: params.title,
      content: params.content,
      isDraft: params.isDraft ?? null,
      savedNoteId: params.savedNoteId ?? null,
    }),
  studyListRevisionMaterials: (subjectId?: string | null) =>
    callBackend<RevisionMaterialRecord[]>("study_list_revision_materials", {
      subjectId: subjectId ?? null,
    }),
  studyDeleteRevisionMaterial: (id: string, confirm: boolean) =>
    callBackend<void>("study_delete_revision_material", { id, confirm }),
  studyUpsertGoal: (params: {
    subjectId?: string | null;
    title: string;
    dailyReviewTarget: number;
    dailyMinutesTarget: number;
    weeklyMinutesTarget: number;
  }) =>
    callBackend<StudyGoalRecord>("study_upsert_goal", {
      subjectId: params.subjectId ?? null,
      title: params.title,
      dailyReviewTarget: params.dailyReviewTarget,
      dailyMinutesTarget: params.dailyMinutesTarget,
      weeklyMinutesTarget: params.weeklyMinutesTarget,
    }),
  studyListGoals: () => callBackend<StudyGoalRecord[]>("study_list_goals"),

  studyGetDashboard: (tzOffsetMins: number) =>
    callBackend<StudyDashboardData>("study_get_dashboard", { tzOffsetMins }),
  studyGetAnalytics: (tzOffsetMins: number) =>
    callBackend<StudyAnalyticsData>("study_get_analytics", { tzOffsetMins }),

  studyAiGenerateFlashcards: (params: {
    sources: StudySourceInput[];
    folderId?: string | null;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    language: string;
    count: number;
  }) =>
    callBackend<BulkCreateFlashcardsReport>("study_ai_generate_flashcards", {
      sources: params.sources,
      folderId: params.folderId ?? null,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      language: params.language,
      count: params.count,
    }),
  studyAiGenerateQuiz: (params: {
    title: string;
    sources: StudySourceInput[];
    folderId?: string | null;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    questionTypes: string[];
    difficulty: string;
    language: string;
    count: number;
    randomizeOrder: boolean;
    randomizeOptions: boolean;
    timerSeconds?: number | null;
    mode: string;
  }) =>
    callBackend<QuizDetail>("study_ai_generate_quiz", {
      title: params.title,
      sources: params.sources,
      folderId: params.folderId ?? null,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      questionTypes: params.questionTypes,
      difficulty: params.difficulty,
      language: params.language,
      count: params.count,
      randomizeOrder: params.randomizeOrder,
      randomizeOptions: params.randomizeOptions,
      timerSeconds: params.timerSeconds ?? null,
      mode: params.mode,
    }),
  studyAiGenerateRevisionMaterial: (params: {
    materialType: string;
    title: string;
    sources: StudySourceInput[];
    folderId?: string | null;
    subjectId?: string | null;
    syllabusNodeId?: string | null;
    language: string;
  }) =>
    callBackend<RevisionMaterialRecord>("study_ai_generate_revision_material", {
      materialType: params.materialType,
      title: params.title,
      sources: params.sources,
      folderId: params.folderId ?? null,
      subjectId: params.subjectId ?? null,
      syllabusNodeId: params.syllabusNodeId ?? null,
      language: params.language,
    }),

  // Phase 6: Knowledge Graph, Smart Connections & PKM
  kgSyncWorkspace: () => callBackend<number>("kg_sync_workspace"),
  kgGetNeighborhood: (params: {
    centerEntityId?: string | null;
    depth?: number;
    entityTypes?: string[];
    relationshipTypes?: string[];
    includeArchived?: boolean;
    maxNodes?: number;
  }) =>
    callBackend<GraphSubgraph>("kg_get_neighborhood", {
      centerEntityId: params.centerEntityId ?? null,
      depth: params.depth ?? 2,
      entityTypes: params.entityTypes ?? [],
      relationshipTypes: params.relationshipTypes ?? [],
      includeArchived: params.includeArchived ?? false,
      maxNodes: params.maxNodes ?? 80,
    }),
  kgGetEntity: (entityId: string) =>
    callBackend<KnowledgeEntityRecord>("kg_get_entity", { entityId }),
  kgCreateRelationship: (params: {
    sourceEntityId: string;
    targetEntityId: string;
    relationshipType: string;
    customLabel?: string | null;
    isBidirectional: boolean;
    description: string;
  }) =>
    callBackend<KnowledgeRelationshipRecord>("kg_create_relationship", {
      sourceEntityId: params.sourceEntityId,
      targetEntityId: params.targetEntityId,
      relationshipType: params.relationshipType,
      customLabel: params.customLabel ?? null,
      isBidirectional: params.isBidirectional,
      description: params.description,
    }),
  kgUpdateRelationship: (params: {
    relId: string;
    relationshipType: string;
    customLabel?: string | null;
    isBidirectional: boolean;
    description: string;
  }) =>
    callBackend<KnowledgeRelationshipRecord>("kg_update_relationship", {
      relId: params.relId,
      relationshipType: params.relationshipType,
      customLabel: params.customLabel ?? null,
      isBidirectional: params.isBidirectional,
      description: params.description,
    }),
  kgDeleteRelationship: (relId: string, confirm: boolean) =>
    callBackend<void>("kg_delete_relationship", { relId, confirm }),
  kgExploreKnowledge: (query?: string | null, limit = 25) =>
    callBackend<KnowledgeExplorerSnapshot>("kg_explore_knowledge", {
      query: query ?? null,
      limit,
    }),
  kgListConcepts: (statusFilter?: string | null, query?: string | null, limit = 60) =>
    callBackend<ConceptRecord[]>("kg_list_concepts", {
      statusFilter: statusFilter ?? null,
      query: query ?? null,
      limit,
    }),
  kgReviewConcept: (params: {
    conceptId: string;
    name?: string | null;
    definition?: string | null;
    category?: string | null;
    decision: "approved" | "rejected" | "pending";
  }) =>
    callBackend<ConceptRecord>("kg_review_concept", {
      conceptId: params.conceptId,
      name: params.name ?? null,
      definition: params.definition ?? null,
      category: params.category ?? null,
      decision: params.decision,
    }),
  kgDiscoverConnections: () => callBackend<number>("kg_discover_connections"),
  kgListSuggestions: (statusFilter?: string | null) =>
    callBackend<ConnectionSuggestionRecord[]>("kg_list_suggestions", {
      statusFilter: statusFilter ?? null,
    }),
  kgReviewSuggestion: (
    suggestionId: string,
    decision: "accepted" | "rejected" | "dismissed",
    relTypeOverride?: string | null
  ) =>
    callBackend<void>("kg_review_suggestion", {
      suggestionId,
      decision,
      relTypeOverride: relTypeOverride ?? null,
    }),
  kgAiExtractConcepts: (noteIds: string[], language: string) =>
    callBackend<ConceptRecord[]>("kg_ai_extract_concepts", { noteIds, language }),
  kgAiAnalyzeContradiction: (entityAId: string, entityBId: string) =>
    callBackend<ConnectionSuggestionRecord>("kg_ai_analyze_contradiction", {
      entityAId,
      entityBId,
    }),

  kgListConceptMaps: () => callBackend<ConceptMapRecord[]>("kg_list_concept_maps"),
  kgCreateConceptMap: (title: string, mapType: string, description: string) =>
    callBackend<ConceptMapDetail>("kg_create_concept_map", { title, mapType, description }),
  kgGetConceptMapDetail: (mapId: string) =>
    callBackend<ConceptMapDetail>("kg_get_concept_map_detail", { mapId }),
  kgUpsertConceptMapNode: (params: {
    mapId: string;
    nodeId?: string | null;
    label: string;
    notes: string;
    groupLabel?: string | null;
    color: string;
    x: number;
    y: number;
    linkedEntityId?: string | null;
  }) =>
    callBackend<ConceptMapDetail>("kg_upsert_concept_map_node", {
      mapId: params.mapId,
      nodeId: params.nodeId ?? null,
      label: params.label,
      notes: params.notes,
      groupLabel: params.groupLabel ?? null,
      color: params.color,
      x: params.x,
      y: params.y,
      linkedEntityId: params.linkedEntityId ?? null,
    }),
  kgDeleteConceptMapNode: (mapId: string, nodeId: string) =>
    callBackend<ConceptMapDetail>("kg_delete_concept_map_node", { mapId, nodeId }),
  kgCreateConceptMapEdge: (params: {
    mapId: string;
    sourceNodeId: string;
    targetNodeId: string;
    label: string;
    direction: string;
  }) =>
    callBackend<ConceptMapDetail>("kg_create_concept_map_edge", {
      mapId: params.mapId,
      sourceNodeId: params.sourceNodeId,
      targetNodeId: params.targetNodeId,
      label: params.label,
      direction: params.direction,
    }),
  kgDeleteConceptMapEdge: (mapId: string, edgeId: string) =>
    callBackend<ConceptMapDetail>("kg_delete_concept_map_edge", { mapId, edgeId }),

  kgListResearchProjects: () => callBackend<ResearchProjectRecord[]>("kg_list_research_projects"),
  kgCreateResearchProject: (title: string, description: string, hypothesis: string) =>
    callBackend<ResearchProjectDetail>("kg_create_research_project", {
      title,
      description,
      hypothesis,
    }),
  kgGetResearchProjectDetail: (projectId: string) =>
    callBackend<ResearchProjectDetail>("kg_get_research_project_detail", { projectId }),
  kgAddResearchQuestion: (projectId: string, questionText: string) =>
    callBackend<ResearchProjectDetail>("kg_add_research_question", {
      projectId,
      questionText,
    }),
  kgLinkResearchSource: (params: {
    projectId: string;
    sourceType: string;
    sourceId: string;
    title: string;
    isExternal: boolean;
    url?: string | null;
    publisherDomain?: string | null;
  }) =>
    callBackend<ResearchProjectDetail>("kg_link_research_source", {
      projectId: params.projectId,
      sourceType: params.sourceType,
      sourceId: params.sourceId,
      title: params.title,
      isExternal: params.isExternal,
      url: params.url ?? null,
      publisherDomain: params.publisherDomain ?? null,
    }),
  kgAddResearchFinding: (params: {
    projectId: string;
    questionId?: string | null;
    findingType: string;
    content: string;
    sourceRefId: string;
    sourceExcerpt: string;
    isVerified: boolean;
  }) =>
    callBackend<ResearchProjectDetail>("kg_add_research_finding", {
      projectId: params.projectId,
      questionId: params.questionId ?? null,
      findingType: params.findingType,
      content: params.content,
      sourceRefId: params.sourceRefId,
      sourceExcerpt: params.sourceExcerpt,
      isVerified: params.isVerified,
    }),
  kgAiGenerateResearchSummary: (projectId: string) =>
    callBackend<ResearchProjectDetail>("kg_ai_generate_research_summary", { projectId }),

  // Phase 7: Personal Productivity, Tasks, Projects, Goals & Calendar
  prodCreateTask: (input: CreateTaskInput) =>
    callBackend<TaskRecord>("prod_create_task", { input }),
  prodUpdateTask: (params: {
    taskId: string;
    title: string;
    description: string;
    priority: string;
    dueDate?: string | null;
    estimatedMins: number;
    tagsCsv: string;
    projectId?: string | null;
    goalId?: string | null;
    recurrenceRule?: string | null;
  }) =>
    callBackend<TaskRecord>("prod_update_task", {
      taskId: params.taskId,
      title: params.title,
      description: params.description,
      priority: params.priority,
      dueDate: params.dueDate ?? null,
      estimatedMins: params.estimatedMins,
      tagsCsv: params.tagsCsv,
      projectId: params.projectId ?? null,
      goalId: params.goalId ?? null,
      recurrenceRule: params.recurrenceRule ?? null,
    }),
  prodSetTaskStatus: (taskId: string, newStatus: string) =>
    callBackend<TaskRecord>("prod_set_task_status", { taskId, newStatus }),
  prodBulkUpdateTaskStatus: (taskIds: string[], newStatus: string) =>
    callBackend<number>("prod_bulk_update_task_status", { taskIds, newStatus }),
  prodApproveDraftTask: (taskId: string) =>
    callBackend<TaskRecord>("prod_approve_draft_task", { taskId }),
  prodDeleteTask: (taskId: string, permanent: boolean, confirm: boolean) =>
    callBackend<void>("prod_delete_task", { taskId, permanent, confirm }),
  prodAddSubtask: (taskId: string, title: string) =>
    callBackend<TaskRecord>("prod_add_subtask", { taskId, title }),
  prodToggleSubtask: (subtaskId: string) =>
    callBackend<TaskRecord>("prod_toggle_subtask", { subtaskId }),
  prodAddTaskDependency: (taskId: string, dependsOnTaskId: string) =>
    callBackend<TaskRecord>("prod_add_task_dependency", { taskId, dependsOnTaskId }),
  prodSearchTasks: (filter: TaskSearchFilter) =>
    callBackend<TaskRecord[]>("prod_search_tasks", { filter }),

  prodCreateProject: (params: {
    name: string;
    description: string;
    objective: string;
    targetDate?: string | null;
    priority: string;
    linkedGoalId?: string | null;
    linkedResearchProjectId?: string | null;
  }) =>
    callBackend<ProjectDetail>("prod_create_project", {
      name: params.name,
      description: params.description,
      objective: params.objective,
      targetDate: params.targetDate ?? null,
      priority: params.priority,
      linkedGoalId: params.linkedGoalId ?? null,
      linkedResearchProjectId: params.linkedResearchProjectId ?? null,
    }),
  prodListProjects: () => callBackend<ProjectRecord[]>("prod_list_projects"),
  prodGetProjectDetail: (projectId: string) =>
    callBackend<ProjectDetail>("prod_get_project_detail", { projectId }),
  prodAddProjectMilestone: (projectId: string, title: string, dueDate?: string | null) =>
    callBackend<ProjectDetail>("prod_add_project_milestone", {
      projectId,
      title,
      dueDate: dueDate ?? null,
    }),
  prodToggleProjectMilestone: (milestoneId: string) =>
    callBackend<ProjectDetail>("prod_toggle_project_milestone", { milestoneId }),
  prodLinkProjectEntity: (projectId: string, entityType: string, entityId: string) =>
    callBackend<ProjectDetail>("prod_link_project_entity", {
      projectId,
      entityType,
      entityId,
    }),
  prodDeleteProject: (projectId: string, confirm: boolean) =>
    callBackend<void>("prod_delete_project", { projectId, confirm }),

  prodCreateGoal: (params: {
    title: string;
    description: string;
    category: string;
    horizon: string;
    targetMetric: string;
    targetValue: number;
    targetDate?: string | null;
    successCriteria: string;
    linkedNoteId?: string | null;
    linkedConceptId?: string | null;
  }) =>
    callBackend<GoalRecord>("prod_create_goal", {
      title: params.title,
      description: params.description,
      category: params.category,
      horizon: params.horizon,
      targetMetric: params.targetMetric,
      targetValue: params.targetValue,
      targetDate: params.targetDate ?? null,
      successCriteria: params.successCriteria,
      linkedNoteId: params.linkedNoteId ?? null,
      linkedConceptId: params.linkedConceptId ?? null,
    }),
  prodListGoals: () => callBackend<GoalRecord[]>("prod_list_goals"),
  prodConfirmGoalCompletion: (goalId: string, confirmComplete: boolean) =>
    callBackend<GoalRecord>("prod_confirm_goal_completion", { goalId, confirmComplete }),
  prodAddGoalMilestone: (goalId: string, title: string, targetDate?: string | null) =>
    callBackend<GoalRecord>("prod_add_goal_milestone", {
      goalId,
      title,
      targetDate: targetDate ?? null,
    }),
  prodToggleGoalMilestone: (milestoneId: string) =>
    callBackend<GoalRecord>("prod_toggle_goal_milestone", { milestoneId }),
  prodUpdateGoalValue: (goalId: string, currentValue: number) =>
    callBackend<GoalRecord>("prod_update_goal_value", { goalId, currentValue }),
  prodDeleteGoal: (goalId: string, confirm: boolean) =>
    callBackend<void>("prod_delete_goal", { goalId, confirm }),

  prodCreateCalendarEvent: (params: {
    title: string;
    description: string;
    eventType: string;
    startAt: string;
    endAt: string;
    isAllDay: boolean;
    recurrenceRule?: string | null;
    tzOffsetMins: number;
    linkedTaskId?: string | null;
    linkedProjectId?: string | null;
  }) =>
    callBackend<CalendarEventRecord>("prod_create_calendar_event", {
      title: params.title,
      description: params.description,
      eventType: params.eventType,
      startAt: params.startAt,
      endAt: params.endAt,
      isAllDay: params.isAllDay,
      recurrenceRule: params.recurrenceRule ?? null,
      tzOffsetMins: params.tzOffsetMins,
      linkedTaskId: params.linkedTaskId ?? null,
      linkedProjectId: params.linkedProjectId ?? null,
    }),
  prodRescheduleCalendarEvent: (eventId: string, newStartAt: string, newEndAt: string) =>
    callBackend<void>("prod_reschedule_calendar_event", {
      eventId,
      newStartAt,
      newEndAt,
    }),
  prodDeleteCalendarEvent: (eventId: string, confirm: boolean) =>
    callBackend<void>("prod_delete_calendar_event", { eventId, confirm }),
  prodListCalendarItems: (rangeStartIso: string, rangeEndIso: string) =>
    callBackend<CalendarEventRecord[]>("prod_list_calendar_items", {
      rangeStartIso,
      rangeEndIso,
    }),

  prodCreateHabit: (params: {
    title: string;
    description: string;
    habitKind: string;
    frequency: string;
    targetPerWeek: number;
  }) =>
    callBackend<HabitRecord>("prod_create_habit", {
      title: params.title,
      description: params.description,
      habitKind: params.habitKind,
      frequency: params.frequency,
      targetPerWeek: params.targetPerWeek,
    }),
  prodLogHabit: (habitId: string, logDateLocal: string, delta: number, notes: string) =>
    callBackend<void>("prod_log_habit", { habitId, logDateLocal, delta, notes }),
  prodListHabits: (tzOffsetMins: number) =>
    callBackend<HabitRecord[]>("prod_list_habits", { tzOffsetMins }),
  prodSetHabitStatus: (habitId: string, status: string) =>
    callBackend<void>("prod_set_habit_status", { habitId, status }),
  prodDeleteHabit: (habitId: string, confirm: boolean) =>
    callBackend<void>("prod_delete_habit", { habitId, confirm }),

  prodCreateReminder: (params: {
    targetType: string;
    targetId?: string | null;
    title: string;
    remindAt: string;
    tzOffsetMins: number;
  }) =>
    callBackend<ReminderRecord>("prod_create_reminder", {
      targetType: params.targetType,
      targetId: params.targetId ?? null,
      title: params.title,
      remindAt: params.remindAt,
      tzOffsetMins: params.tzOffsetMins,
    }),
  prodListReminders: () => callBackend<ReminderRecord[]>("prod_list_reminders"),
  prodSnoozeReminder: (id: string, mins: number) =>
    callBackend<void>("prod_snooze_reminder", { id, mins }),
  prodDismissReminder: (id: string) => callBackend<void>("prod_dismiss_reminder", { id }),
  prodDeleteReminder: (id: string, confirm: boolean) =>
    callBackend<void>("prod_delete_reminder", { id, confirm }),

  prodGetOpenFocusSession: () =>
    callBackend<FocusSessionRecord | null>("prod_get_open_focus_session"),
  prodStartFocusSession: (params: {
    title: string;
    taskId?: string | null;
    projectId?: string | null;
    goalId?: string | null;
  }) =>
    callBackend<FocusSessionRecord>("prod_start_focus_session", {
      title: params.title,
      taskId: params.taskId ?? null,
      projectId: params.projectId ?? null,
      goalId: params.goalId ?? null,
    }),
  prodPauseFocusSession: (sessionId: string) =>
    callBackend<FocusSessionRecord>("prod_pause_focus_session", { sessionId }),
  prodResumeFocusSession: (sessionId: string) =>
    callBackend<FocusSessionRecord>("prod_resume_focus_session", { sessionId }),
  prodFinishFocusSession: (sessionId: string, notes: string) =>
    callBackend<FocusSessionRecord>("prod_finish_focus_session", { sessionId, notes }),
  prodListFocusSessions: (limit = 20) =>
    callBackend<FocusSessionRecord[]>("prod_list_focus_sessions", { limit }),

  prodGetDailyPlanner: (tzOffsetMins: number) =>
    callBackend<DailyPlannerView>("prod_get_daily_planner", { tzOffsetMins }),
  prodSaveDailyPlan: (params: {
    planDate: string;
    priorities: string[];
    timeBlocksJson: string;
    eodReview: string;
    isApproved: boolean;
  }) =>
    callBackend<DailyPlanRecord>("prod_save_daily_plan", {
      planDate: params.planDate,
      priorities: params.priorities,
      timeBlocksJson: params.timeBlocksJson,
      eodReview: params.eodReview,
      isApproved: params.isApproved,
    }),
  prodCarryForwardTasks: (taskIds: string[], newDueIso: string, confirm: boolean) =>
    callBackend<number>("prod_carry_forward_tasks", { taskIds, newDueIso, confirm }),
  prodGetDashboard: (tzOffsetMins: number) =>
    callBackend<ProductivityDashboardData>("prod_get_dashboard", { tzOffsetMins }),

  prodAiSuggestDailyPlan: (tzOffsetMins: number) =>
    callBackend<DailyAiPlanSuggestion>("prod_ai_suggest_daily_plan", { tzOffsetMins }),
  prodAiBreakGoalIntoTasks: (goalId: string) =>
    callBackend<TaskRecord[]>("prod_ai_break_goal_into_tasks", { goalId }),
  prodAiExtractNoteTasks: (noteId: string, projectId?: string | null, goalId?: string | null) =>
    callBackend<TaskRecord[]>("prod_ai_extract_note_tasks", {
      noteId,
      projectId: projectId ?? null,
      goalId: goalId ?? null,
    }),

  // Phase 8: Personal Finance
  finGetLockStatus: () => callBackend<FinanceLockStatus>("fin_get_lock_status"),
  finSetLock: (currentPin?: string | null, newPin?: string | null) =>
    callBackend<FinanceLockStatus>("fin_set_lock", {
      currentPin: currentPin ?? null,
      newPin: newPin ?? null,
    }),
  finVerifyLock: (pin: string) => callBackend<boolean>("fin_verify_lock", { pin }),
  finSetDefaultCurrency: (currency: string) =>
    callBackend<string>("fin_set_default_currency", { currency }),

  finCreateAccount: (params: {
    name: string;
    accountType: string;
    currency?: string | null;
    openingBalanceDecimal: string;
    institution: string;
  }) =>
    callBackend<FinanceAccountRecord>("fin_create_account", {
      name: params.name,
      accountType: params.accountType,
      currency: params.currency ?? null,
      openingBalanceDecimal: params.openingBalanceDecimal,
      institution: params.institution,
    }),
  finListAccounts: (includeArchived = false) =>
    callBackend<FinanceAccountRecord[]>("fin_list_accounts", { includeArchived }),
  finArchiveAccount: (accountId: string, archived: boolean) =>
    callBackend<void>("fin_archive_account", { accountId, archived }),
  finDeleteAccount: (accountId: string, confirm: boolean) =>
    callBackend<void>("fin_delete_account", { accountId, confirm }),

  finListCategories: () => callBackend<FinanceCategoryRecord[]>("fin_list_categories"),
  finCreateCategory: (name: string, categoryType: string, parentId?: string | null) =>
    callBackend<FinanceCategoryRecord>("fin_create_category", {
      name,
      categoryType,
      parentId: parentId ?? null,
    }),

  finCreateTransaction: (input: CreateTransactionInput) =>
    callBackend<FinanceTransactionRecord>("fin_create_transaction", { input }),
  finDeleteTransaction: (txId: string, confirm: boolean) =>
    callBackend<void>("fin_delete_transaction", { txId, confirm }),
  finSearchTransactions: (filter: TransactionFilter) =>
    callBackend<FinanceTransactionRecord[]>("fin_search_transactions", { filter }),

  finCreateBudget: (params: {
    name: string;
    periodType: string;
    startDate: string;
    endDate: string;
    overallLimitDecimal: string;
  }) =>
    callBackend<FinanceBudgetRecord>("fin_create_budget", {
      name: params.name,
      periodType: params.periodType,
      startDate: params.startDate,
      endDate: params.endDate,
      overallLimitDecimal: params.overallLimitDecimal,
    }),
  finSetBudgetCategoryLimit: (budgetId: string, categoryId: string, limitDecimal: string) =>
    callBackend<void>("fin_set_budget_category_limit", {
      budgetId,
      categoryId,
      limitDecimal,
    }),
  finListBudgets: () => callBackend<FinanceBudgetRecord[]>("fin_list_budgets"),

  finCreateSavingsGoal: (params: {
    name: string;
    category: string;
    targetDecimal: string;
    monthlyTargetDecimal: string;
    targetDate?: string | null;
    linkedAccountId?: string | null;
    linkedGoalId?: string | null;
  }) =>
    callBackend<SavingsGoalRecord>("fin_create_savings_goal", {
      name: params.name,
      category: params.category,
      targetDecimal: params.targetDecimal,
      monthlyTargetDecimal: params.monthlyTargetDecimal,
      targetDate: params.targetDate ?? null,
      linkedAccountId: params.linkedAccountId ?? null,
      linkedGoalId: params.linkedGoalId ?? null,
    }),
  finAddSavingsContribution: (params: {
    savingsGoalId: string;
    amountDecimal: string;
    linkedTxId?: string | null;
    confirmContribution: boolean;
    notes: string;
  }) =>
    callBackend<SavingsGoalRecord>("fin_add_savings_contribution", {
      savingsGoalId: params.savingsGoalId,
      amountDecimal: params.amountDecimal,
      linkedTxId: params.linkedTxId ?? null,
      confirmContribution: params.confirmContribution,
      notes: params.notes,
    }),
  finListSavingsGoals: () => callBackend<SavingsGoalRecord[]>("fin_list_savings_goals"),

  finCreateDebt: (params: {
    name: string;
    debtType: string;
    lender: string;
    principalDecimal: string;
    outstandingDecimal: string;
    interestRateBps?: number | null;
    emiDecimal?: string | null;
    dueDay?: number | null;
    linkedProjectId?: string | null;
  }) =>
    callBackend<DebtRecord>("fin_create_debt", {
      name: params.name,
      debtType: params.debtType,
      lender: params.lender,
      principalDecimal: params.principalDecimal,
      outstandingDecimal: params.outstandingDecimal,
      interestRateBps: params.interestRateBps ?? null,
      emiDecimal: params.emiDecimal ?? null,
      dueDay: params.dueDay ?? null,
      linkedProjectId: params.linkedProjectId ?? null,
    }),
  finRecordDebtPayment: (debtId: string, amountDecimal: string, notes: string) =>
    callBackend<DebtRecord>("fin_record_debt_payment", { debtId, amountDecimal, notes }),
  finListDebts: () => callBackend<DebtRecord[]>("fin_list_debts"),

  finCreateRecurringRule: (params: {
    title: string;
    txType: string;
    amountDecimal: string;
    accountId: string;
    toAccountId?: string | null;
    categoryId?: string | null;
    frequency: string;
    nextDueDate: string;
  }) =>
    callBackend<RecurringRuleRecord>("fin_create_recurring_rule", {
      title: params.title,
      txType: params.txType,
      amountDecimal: params.amountDecimal,
      accountId: params.accountId,
      toAccountId: params.toAccountId ?? null,
      categoryId: params.categoryId ?? null,
      frequency: params.frequency,
      nextDueDate: params.nextDueDate,
    }),
  finListRecurringRules: () => callBackend<RecurringRuleRecord[]>("fin_list_recurring_rules"),
  finToggleRecurringRuleStatus: (ruleId: string, status: string) =>
    callBackend<void>("fin_toggle_recurring_rule_status", { ruleId, status }),
  finPostRecurringOccurrence: (ruleId: string, confirmPost: boolean) =>
    callBackend<FinanceTransactionRecord>("fin_post_recurring_occurrence", {
      ruleId,
      confirmPost,
    }),

  finPreviewCsv: (csvText: string, defaultAccountId: string) =>
    callBackend<CsvPreviewRow[]>("fin_preview_csv", { csvText, defaultAccountId }),
  finCommitCsv: (csvText: string, defaultAccountId: string, confirmImport: boolean) =>
    callBackend<CsvImportReport>("fin_commit_csv", {
      csvText,
      defaultAccountId,
      confirmImport,
    }),
  finExportCsv: (startDate?: string | null, endDate?: string | null) =>
    callBackend<string>("fin_export_csv", {
      startDate: startDate ?? null,
      endDate: endDate ?? null,
    }),
  finGetDashboard: (monthKey: string) =>
    callBackend<FinanceDashboardData>("fin_get_dashboard", { monthKey }),
  finAiAnalyzeFinances: (monthKey: string, question: string) =>
    callBackend<FinanceAiInsightResponse>("fin_ai_analyze_finances", { monthKey, question }),

  vaultCreateFolder: (name: string, parentId?: string | null) =>
    callBackend<VaultFolderRecord>("vault_create_folder", {
      name,
      parentId: parentId ?? null,
    }),
  vaultListFolders: () => callBackend<VaultFolderRecord[]>("vault_list_folders"),
  vaultImportFile: (params: {
    sourcePath: string;
    title?: string | null;
    folderId?: string | null;
    category?: string | null;
    allowDuplicate?: boolean;
  }) =>
    callBackend<VaultDocumentDetail>("vault_import_file", {
      sourcePath: params.sourcePath,
      title: params.title ?? null,
      folderId: params.folderId ?? null,
      category: params.category ?? null,
      allowDuplicate: Boolean(params.allowDuplicate),
    }),
  vaultAttachVersion: (vaultDocId: string, sourcePath: string, notes: string) =>
    callBackend<VaultDocumentDetail>("vault_attach_version", { vaultDocId, sourcePath, notes }),
  vaultGetDetail: (vaultDocId: string, revealSensitive = false) =>
    callBackend<VaultDocumentDetail>("vault_get_detail", { vaultDocId, revealSensitive }),
  vaultSearchDocs: (filter: VaultSearchFilter) =>
    callBackend<VaultDocumentRecord[]>("vault_search_docs", { filter }),
  vaultUpdateDoc: (params: {
    vaultDocId: string;
    title?: string | null;
    category?: string | null;
    description?: string | null;
    folderId?: string | null;
    isFavorite?: boolean | null;
    plainTextOverride?: string | null;
  }) =>
    callBackend<VaultDocumentDetail>("vault_update_doc", {
      vaultDocId: params.vaultDocId,
      title: params.title ?? null,
      category: params.category ?? null,
      description: params.description ?? null,
      folderId: params.folderId ?? null,
      isFavorite: params.isFavorite ?? null,
      plainTextOverride: params.plainTextOverride ?? null,
    }),
  vaultReviewField: (fieldId: string, correctedValue: string | null, decision: "approved" | "rejected") =>
    callBackend<void>("vault_review_field", { fieldId, correctedValue, decision }),
  vaultCompareVersions: (vaultDocId: string, versionA: number, versionB: number) =>
    callBackend<VaultVersionDiff>("vault_compare_versions", { vaultDocId, versionA, versionB }),
  vaultAddExpiry: (params: {
    vaultDocId: string;
    lifecycleType: string;
    expiryDate: string;
    notes: string;
    intervalsDays: number[];
  }) =>
    callBackend<VaultExpiryRecord>("vault_add_expiry", {
      vaultDocId: params.vaultDocId,
      lifecycleType: params.lifecycleType,
      expiryDate: params.expiryDate,
      notes: params.notes,
      intervalsDays: params.intervalsDays,
    }),
  vaultListExpiries: () => callBackend<VaultExpiryRecord[]>("vault_list_expiries"),
  vaultMarkRenewed: (expiryId: string, confirmRenewed: boolean) =>
    callBackend<void>("vault_mark_renewed", { expiryId, confirmRenewed }),
  vaultListReminders: () => callBackend<VaultReminderRecord[]>("vault_list_reminders"),
  vaultVerifyIntegrity: () => callBackend<VaultBackupManifest>("vault_verify_integrity"),
  vaultDeleteDoc: (vaultDocId: string, confirm: boolean) =>
    callBackend<void>("vault_delete_doc", { vaultDocId, confirm }),
  vaultLinkFinance: (params: {
    vaultDocId: string;
    txId?: string | null;
    debtId?: string | null;
    accountId?: string | null;
  }) =>
    callBackend<void>("vault_link_finance", {
      vaultDocId: params.vaultDocId,
      txId: params.txId ?? null,
      debtId: params.debtId ?? null,
      accountId: params.accountId ?? null,
    }),
  vaultAiClassifyExtract: (vaultDocId: string) =>
    callBackend<VaultDocumentDetail>("vault_ai_classify_extract", { vaultDocId }),
  vaultAiAskDoc: (vaultDocId: string, question: string) =>
    callBackend<VaultAiAnswerResponse>("vault_ai_ask_doc", { vaultDocId, question }),

  syncGetStatus: () => callBackend<SyncStatusSummary>("sync_get_status"),
  syncConfigureE2ee: (params: {
    serverUrl: string;
    accountId: string;
    deviceName: string;
    passphrase: string;
    existingRecoveryHex?: string | null;
  }) =>
    callBackend<SyncSetupResult>("sync_configure_e2ee", {
      serverUrl: params.serverUrl,
      accountId: params.accountId,
      deviceName: params.deviceName,
      passphrase: params.passphrase,
      existingRecoveryHex: params.existingRecoveryHex ?? null,
    }),
  syncQueueSnapshot: () => callBackend<number>("sync_queue_snapshot"),
  syncRunNow: (passphrase: string) => callBackend<SyncRunReport>("sync_run_now", { passphrase }),
  syncListConflicts: () => callBackend<SyncConflictRecord[]>("sync_list_conflicts"),
  syncResolveConflict: (
    conflictId: string,
    decision: "kept_local" | "kept_remote" | "kept_both"
  ) => callBackend<void>("sync_resolve_conflict", { conflictId, decision }),
  syncListDevices: () => callBackend<SyncDeviceItem[]>("sync_list_devices"),
  syncRevokeDevice: (targetDeviceId: string) =>
    callBackend<void>("sync_revoke_device", { targetDeviceId }),
};
