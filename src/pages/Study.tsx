import React, { useCallback, useEffect, useState } from "react";
import {
  Archive,
  BarChart3,
  BookOpen,
  Check,
  Clock,
  Download,
  Eye,
  FolderTree,
  HelpCircle,
  Layers,
  LayoutDashboard,
  Pause,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Sparkles,
  Square,
  Trash2,
  Upload,
} from "lucide-react";
import { StudySubViews } from "../components/StudySubViews";
import {
  isTauriRuntime,
  tauriApi,
  type DocumentRecord,
  type FlashcardRecord,
  type FolderRecord,
  type NoteRecord,
  type OllamaStatus,
  type RecordingRecord,
  type StudyDashboardData,
  type StudySessionRecord,
  type SubjectRecord,
  type SyllabusNodeRecord,
} from "../services/tauri";

type StudyTab =
  | "dashboard"
  | "library"
  | "review"
  | "quiz"
  | "revision"
  | "syllabus"
  | "sessions"
  | "analytics";

interface StudyProps {
  notes: NoteRecord[];
  folders: FolderRecord[];
  ollamaStatus: OllamaStatus | null;
  onOpenNoteId: (noteId: string) => void;
  onSaveDraftAsNote: (title: string, content: string) => Promise<NoteRecord>;
}

function formatDuration(secs: number): string {
  const m = Math.floor(secs / 60);
  const s = secs % 60;
  return `${String(Math.floor(m / 60)).padStart(2, "0")}:${String(m % 60).padStart(2, "0")}:${String(s).padStart(2, "0")}`;
}

export const Study: React.FC<StudyProps> = ({
  notes,
  folders,
  ollamaStatus,
  onOpenNoteId,
  onSaveDraftAsNote,
}) => {
  const [tab, setTab] = useState<StudyTab>("dashboard");
  const [uiLang, setUiLang] = useState<"en" | "hi">("en");
  const tzOffsetMins = -new Date().getTimezoneOffset();

  // Core data
  const [dashboard, setDashboard] = useState<StudyDashboardData | null>(null);
  const [subjects, setSubjects] = useState<SubjectRecord[]>([]);
  const [syllabusNodes, setSyllabusNodes] = useState<SyllabusNodeRecord[]>([]);
  const [cards, setCards] = useState<FlashcardRecord[]>([]);
  const [dueQueue, setDueQueue] = useState<FlashcardRecord[]>([]);
  const [openSession, setOpenSession] = useState<StudySessionRecord | null>(null);
  const [sessionHistory, setSessionHistory] = useState<StudySessionRecord[]>([]);
  const [docsList, setDocsList] = useState<DocumentRecord[]>([]);
  const [recsList, setRecsList] = useState<RecordingRecord[]>([]);

  // Library Filters & Manual Create / AI Generate
  const [searchQ, setSearchQ] = useState("");
  const [filterSubj, setFilterSubj] = useState("");
  const [filterFolder, setFilterFolder] = useState("");
  const [filterState, setFilterState] = useState("");
  const [showDraftsOnly, setShowDraftsOnly] = useState(false);
  const [showArchived, setShowArchived] = useState(false);
  const [showDeleted, setShowDeleted] = useState(false);

  const [newFront, setNewFront] = useState("");
  const [newBack, setNewBack] = useState("");
  const [newExpl, setNewExpl] = useState("");
  const [newCardLang, setNewCardLang] = useState("en");
  const [newTags, setNewTags] = useState("");
  const [newSubjId, setNewSubjId] = useState("");
  const [newNodeId, setNewNodeId] = useState("");
  const [newFolderId, setNewFolderId] = useState("");
  const [editingCard, setEditingCard] = useState<FlashcardRecord | null>(null);

  // AI Card Generator
  const [aiSources, setAiSources] = useState<string[]>([]);
  const [aiCount, setAiCount] = useState(5);
  const [aiLang, setAiLang] = useState("en");
  const [aiBusy, setAiBusy] = useState(false);
  const [exportBox, setExportBox] = useState<string>("");

  // Review state
  const [includeNewInReview, setIncludeNewInReview] = useState(true);
  const [showAnswer, setShowAnswer] = useState(false);

  // Study Session Timer state
  const [sessGoal, setSessGoal] = useState("");
  const [sessSubj, setSessSubj] = useState("");
  const [sessNode, setSessNode] = useState("");
  const [sessNotes, setSessNotes] = useState("");
  const [displayActiveSecs, setDisplayActiveSecs] = useState(0);

  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  const refreshStudyData = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [dash, subjs, nodes, cardList, due, openS, histS, docs, recs] = await Promise.all([
        tauriApi.studyGetDashboard(tzOffsetMins),
        tauriApi.studyListSubjects(),
        tauriApi.studyListSyllabusNodes(),
        tauriApi.studySearchFlashcards({
          query: searchQ || null,
          subject_id: filterSubj || null,
          folder_id: filterFolder || null,
          state: filterState || null,
          include_drafts: true,
          drafts_only: showDraftsOnly,
          include_archived: showArchived,
          include_deleted: showDeleted,
          limit: 80,
          offset: 0,
        }),
        tauriApi.studyGetDueFlashcards({
          tzOffsetMins,
          subjectId: filterSubj || null,
          includeNew: includeNewInReview,
          limit: 50,
        }),
        tauriApi.studyGetOpenSession(),
        tauriApi.studyListSessions(20),
        tauriApi.listDocuments().catch(() => []),
        tauriApi.listRecordings().catch(() => []),
      ]);
      setDashboard(dash);
      setSubjects(subjs);
      setSyllabusNodes(nodes);
      setCards(cardList);
      setDueQueue(due);
      setOpenSession(openS);
      if (openS) setSessNotes(openS.notes);
      setSessionHistory(histS);
      setDocsList(docs);
      setRecsList(recs);
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  }, [tzOffsetMins, searchQ, filterSubj, filterFolder, filterState, showDraftsOnly, showArchived, showDeleted, includeNewInReview]);

  useEffect(() => {
    void refreshStudyData();
  }, [refreshStudyData]);

  // Live active session ticker (never advances when paused)
  useEffect(() => {
    if (!openSession) {
      setDisplayActiveSecs(0);
      return;
    }
    const computeSecs = () => {
      if (openSession.status === "active" && openSession.last_resumed_at) {
        const extra = Math.max(0, Math.floor((Date.now() - Date.parse(openSession.last_resumed_at)) / 1000));
        return openSession.active_seconds + extra;
      }
      return openSession.active_seconds;
    };
    setDisplayActiveSecs(computeSecs());
    if (openSession.status !== "active") return;
    const t = window.setInterval(() => setDisplayActiveSecs(computeSecs()), 1000);
    return () => window.clearInterval(t);
  }, [openSession]);

  const currentReviewCard = dueQueue[0] ?? null;

  const handleRateCard = useCallback(
    async (rating: "again" | "hard" | "good" | "easy") => {
      if (!currentReviewCard) return;
      try {
        await tauriApi.studyReviewFlashcard(
          currentReviewCard.id,
          rating,
          openSession?.id ?? null,
          tzOffsetMins
        );
        setShowAnswer(false);
        await refreshStudyData();
      } catch (err) {
        setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
      }
    },
    [currentReviewCard, openSession?.id, tzOffsetMins, refreshStudyData]
  );

  // Keyboard shortcuts during Review
  useEffect(() => {
    if (tab !== "review" || !currentReviewCard) return;
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.tagName === "SELECT")) {
        return;
      }
      if (e.code === "Space" || e.key === "Enter") {
        e.preventDefault();
        setShowAnswer(true);
      } else if (showAnswer) {
        if (e.key === "1") void handleRateCard("again");
        else if (e.key === "2") void handleRateCard("hard");
        else if (e.key === "3") void handleRateCard("good");
        else if (e.key === "4") void handleRateCard("easy");
      }
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [tab, currentReviewCard, showAnswer, handleRateCard]);

  const availableSources = [
    ...notes.filter((n) => !n.deleted_at).map((n) => ({ source_type: "note", source_id: n.id, label: `[NOTE] ${n.title}` })),
    ...docsList.map((d) => ({ source_type: "ocr", source_id: d.id, label: `[DOC] ${d.title}` })),
    ...recsList.map((r) => ({ source_type: "voice", source_id: r.id, label: `[VOICE] ${r.title}` })),
  ];

  const labels = {
    dashboard: uiLang === "hi" ? "डैशबोर्ड" : "Study Dashboard",
    library: uiLang === "hi" ? "फ़्लैशकार्ड लाइब्रेरी" : "Flashcards",
    review: uiLang === "hi" ? "रिवीज़न" : "Review",
    quiz: uiLang === "hi" ? "क्विज़ केंद्र" : "Quiz Center",
    revision: uiLang === "hi" ? "नोट्स और सारांश" : "Revision Material",
    syllabus: uiLang === "hi" ? "सिलेबस" : "Syllabus",
    sessions: uiLang === "hi" ? "अध्ययन सत्र" : "Sessions",
    analytics: uiLang === "hi" ? "प्रगति" : "Analytics",
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Top Navigation & Language Switch */}
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <div className="card-title">
            <Layers size={17} color="#38bdf8" />
            <span>OrbyNotes — Smart Study, Flashcards &amp; FSRS Engine (Phase 5)</span>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
            <select
              className="input-control"
              value={uiLang}
              onChange={(e) => setUiLang(e.target.value as "en" | "hi")}
              aria-label="Study UI language"
            >
              <option value="en">UI: English</option>
              <option value="hi">UI: हिन्दी</option>
            </select>
            <button type="button" className="btn btn-sm" onClick={() => void refreshStudyData()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
          {(
            [
              ["dashboard", labels.dashboard, LayoutDashboard],
              ["library", labels.library, Layers],
              ["review", `${labels.review} (${(dashboard?.due_today_count ?? 0) + (dashboard?.new_cards_count ?? 0)})`, Play],
              ["quiz", labels.quiz, HelpCircle],
              ["revision", labels.revision, BookOpen],
              ["syllabus", labels.syllabus, FolderTree],
              ["sessions", labels.sessions, Clock],
              ["analytics", labels.analytics, BarChart3],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              type="button"
              className={`btn btn-sm ${tab === id ? "btn-primary" : ""}`}
              onClick={() => setTab(id as StudyTab)}
            >
              <Icon size={13} /> {label}
            </button>
          ))}
        </div>

        {openSession && (
          <div className="banner-notice banner-ok" style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
            <span style={{ fontSize: 12 }}>
              <Clock size={13} style={{ verticalAlign: "middle", marginRight: 5 }} />
              Session ({openSession.status.toUpperCase()}): <strong>{formatDuration(displayActiveSecs)}</strong> · Reviews:{" "}
              <strong>{openSession.completed_reviews}</strong>
              {openSession.goal_text ? ` · Goal: ${openSession.goal_text}` : ""}
            </span>
            <div style={{ display: "flex", gap: 6 }}>
              {openSession.status === "active" ? (
                <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.studyPauseSession(openSession.id); await refreshStudyData(); }}>
                  <Pause size={12} /> Pause
                </button>
              ) : (
                <button type="button" className="btn btn-primary btn-sm" onClick={async () => { await tauriApi.studyResumeSession(openSession.id); await refreshStudyData(); }}>
                  <Play size={12} /> Resume
                </button>
              )}
              <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.studyFinishSession(openSession.id, sessNotes); await refreshStudyData(); }}>
                <Square size={12} /> Finish
              </button>
            </div>
          </div>
        )}

        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* TAB 1: STUDY DASHBOARD */}
      {tab === "dashboard" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards">
            <div className="card">
              <div className="card-title">{uiLang === "hi" ? "आज के देय कार्ड" : "Today's Due & New"}</div>
              <div className="card-body">
                <div>Due Today: <strong>{dashboard?.due_today_count ?? 0}</strong></div>
                <div>Overdue: <strong style={{ color: (dashboard?.overdue_count ?? 0) > 0 ? "#fbbf24" : "#cbd5e1" }}>{dashboard?.overdue_count ?? 0}</strong></div>
                <div>New Available: <strong>{dashboard?.new_cards_count ?? 0}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">{uiLang === "hi" ? "आज की गतिविधि" : "Today's Activity"}</div>
              <div className="card-body">
                <div>Completed Reviews: <strong>{dashboard?.completed_reviews_today ?? 0}</strong></div>
                <div>Active Study Time: <strong>{Math.round(((dashboard?.study_seconds_today ?? 0) / 60) * 10) / 10} min</strong></div>
                <div>Local Date: <strong>{dashboard?.local_date ?? "-"}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Deck &amp; FSRS Retention</div>
              <div className="card-body">
                <div>Active Cards: <strong>{dashboard?.total_active_cards ?? 0}</strong></div>
                <div>Draft Cards: <strong>{dashboard?.draft_cards_count ?? 0}</strong></div>
                <div>
                  Est. FSRS Retention:{" "}
                  <strong>
                    {dashboard?.estimated_retention_pct !== null && dashboard?.estimated_retention_pct !== undefined
                      ? `${dashboard.estimated_retention_pct}%`
                      : "No reviews yet"}
                  </strong>
                </div>
              </div>
            </div>
          </div>

          <div style={{ display: "flex", gap: 10, flexWrap: "wrap" }}>
            <button type="button" className="btn btn-primary" onClick={() => setTab("review")}>
              <Play size={14} /> {uiLang === "hi" ? "आज का रिवीज़न शुरू करें" : "Start Today's Revision"}
            </button>
            <button type="button" className="btn" onClick={() => setTab("library")}>
              <Plus size={14} /> Create / Generate Flashcards
            </button>
            <button type="button" className="btn" onClick={() => setTab("quiz")}>
              <HelpCircle size={14} /> Practice AI Quiz
            </button>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Weekly Study &amp; Review Activity</div>
              {dashboard?.weekly_activity.map((d) => (
                <div key={d.date} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: "4px 6px", borderBottom: "1px solid rgba(148,163,184,0.1)" }}>
                  <span>{d.date}</span>
                  <span><strong>{d.reviews_count}</strong> reviews · <strong>{d.study_minutes}</strong> min</span>
                </div>
              ))}
            </div>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Upcoming 7-Day Review Workload</div>
              {dashboard?.upcoming_workload.map((u) => (
                <div key={u.date} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: "4px 6px", borderBottom: "1px solid rgba(148,163,184,0.1)" }}>
                  <span>{u.date}</span>
                  <span><strong>{u.due_count}</strong> due</span>
                </div>
              ))}
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Subject-wise Progress</div>
              {(dashboard?.subject_progress.length ?? 0) === 0 ? (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>Create a subject or seed a UPSC/NEET/JEE template in Syllabus.</div>
              ) : (
                dashboard?.subject_progress.map((sp) => (
                  <div key={sp.subject_id} style={{ fontSize: 12, padding: 6, border: "1px solid rgba(148,163,184,0.14)", borderRadius: 6 }}>
                    <strong>{sp.subject_name}</strong> · Cards: {sp.total_cards} ({sp.mastered_cards} mastered, {sp.due_cards} due)
                  </div>
                ))
              )}
            </div>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Topic-wise Progress</div>
              {(dashboard?.topic_progress.length ?? 0) === 0 ? (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>No syllabus topics yet.</div>
              ) : (
                dashboard?.topic_progress.map((tp) => (
                  <div key={tp.syllabus_node_id} style={{ fontSize: 12, padding: 6, border: "1px solid rgba(148,163,184,0.14)", borderRadius: 6 }}>
                    <strong>{tp.title}</strong> [{tp.status}] · {tp.total_cards} cards ({tp.due_cards} due)
                  </div>
                ))
              )}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: FLASHCARD LIBRARY */}
      {tab === "library" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          {/* Create Manual Card + Local AI Generator */}
          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <div className="card-title">{editingCard ? "Edit Flashcard" : "Create Manual Flashcard"}</div>
              <input className="input-control" placeholder="Front (Question / Concept / Markdown / Math)..." value={newFront} onChange={(e) => setNewFront(e.target.value)} />
              <textarea className="input-control" style={{ minHeight: 68 }} placeholder="Back (Answer)..." value={newBack} onChange={(e) => setNewBack(e.target.value)} />
              <input className="input-control" placeholder="Explanation (optional)..." value={newExpl} onChange={(e) => setNewExpl(e.target.value)} />
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr 1fr", gap: 6 }}>
                <select className="input-control" value={newSubjId} onChange={(e) => setNewSubjId(e.target.value)}>
                  <option value="">No Subject</option>
                  {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                </select>
                <select className="input-control" value={newNodeId} onChange={(e) => setNewNodeId(e.target.value)}>
                  <option value="">No Topic</option>
                  {syllabusNodes.filter((n) => !newSubjId || n.subject_id === newSubjId).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                </select>
                <select className="input-control" value={newFolderId} onChange={(e) => setNewFolderId(e.target.value)}>
                  <option value="">No Folder</option>
                  {folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
                </select>
                <select className="input-control" value={newCardLang} onChange={(e) => setNewCardLang(e.target.value)}>
                  <option value="en">English</option>
                  <option value="hi">Hindi</option>
                  <option value="mixed">Mixed</option>
                </select>
              </div>
              <input className="input-control" placeholder="Tags CSV (e.g. polity,upsc,art32)" value={newTags} onChange={(e) => setNewTags(e.target.value)} />
              <div style={{ display: "flex", gap: 8 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    try {
                      if (editingCard) {
                        await tauriApi.studyUpdateFlashcard({
                          cardId: editingCard.id,
                          front: newFront,
                          back: newBack,
                          explanation: newExpl,
                          tagsCsv: newTags,
                          subjectId: newSubjId || null,
                          syllabusNodeId: newNodeId || null,
                          language: newCardLang,
                        });
                        setEditingCard(null);
                      } else {
                        await tauriApi.studyCreateFlashcard({
                          subject_id: newSubjId || null,
                          syllabus_node_id: newNodeId || null,
                          folder_id: newFolderId || null,
                          front: newFront,
                          back: newBack,
                          explanation: newExpl,
                          language: newCardLang,
                          tags_csv: newTags,
                          source_type: "manual",
                          is_draft: false,
                        });
                      }
                      setNewFront("");
                      setNewBack("");
                      setNewExpl("");
                      setNewTags("");
                      await refreshStudyData();
                      setBanner({ type: "ok", text: "Flashcard saved locally." });
                    } catch (err) {
                      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                    }
                  }}
                >
                  <Plus size={12} /> {editingCard ? "Update Card" : "Save Flashcard"}
                </button>
                {editingCard && (
                  <button type="button" className="btn btn-sm" onClick={() => { setEditingCard(null); setNewFront(""); setNewBack(""); setNewExpl(""); setNewTags(""); }}>
                    Cancel Edit
                  </button>
                )}
              </div>
            </div>

            <div className="card" style={{ gap: 8 }}>
              <div className="card-title"><Sparkles size={14} color="#38bdf8" /> Generate Draft Cards via Local AI ({ollamaStatus?.llm_model ?? "llama3.2:3b"})</div>
              <div style={{ maxHeight: 120, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
                {availableSources.map((src) => {
                  const key = `${src.source_type}::${src.source_id}`;
                  return (
                    <label key={key} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}>
                      <input
                        type="checkbox"
                        checked={aiSources.includes(key)}
                        onChange={() => setAiSources((prev) => prev.includes(key) ? prev.filter((x) => x !== key) : [...prev, key])}
                      />
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{src.label}</span>
                    </label>
                  );
                })}
              </div>
              <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                <select className="input-control" value={aiLang} onChange={(e) => setAiLang(e.target.value)}>
                  <option value="en">English</option>
                  <option value="hi">Hindi</option>
                  <option value="mixed">Mixed (EN + HI)</option>
                </select>
                <label style={{ display: "flex", alignItems: "center", gap: 4, fontSize: 12 }}>
                  Batch:
                  <input type="number" className="input-control" style={{ width: 58 }} min={1} max={10} value={aiCount} onChange={(e) => setAiCount(Number(e.target.value))} />
                </label>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={aiBusy}
                  onClick={async () => {
                    const parsed = aiSources.map((k) => {
                      const idx = k.indexOf("::");
                      return { source_type: k.slice(0, idx), source_id: k.slice(idx + 2) };
                    });
                    if (parsed.length === 0) {
                      setBanner({ type: "warn", text: "Select at least one note, PDF/OCR doc, or recording." });
                      return;
                    }
                    setAiBusy(true);
                    try {
                      const rep = await tauriApi.studyAiGenerateFlashcards({
                        sources: parsed,
                        subjectId: newSubjId || null,
                        syllabusNodeId: newNodeId || null,
                        language: aiLang,
                        count: aiCount,
                      });
                      setShowDraftsOnly(true);
                      await refreshStudyData();
                      setBanner({ type: "ok", text: `Generated ${rep.created.length} draft card(s) (${rep.skipped_duplicates} duplicates skipped). Review & approve before study.` });
                    } catch (err) {
                      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                    } finally {
                      setAiBusy(false);
                    }
                  }}
                >
                  <Sparkles size={12} /> {aiBusy ? "Generating..." : "Generate Draft Cards"}
                </button>
              </div>
              <div style={{ borderTop: "1px solid rgba(148,163,184,0.14)", paddingTop: 6, display: "flex", gap: 6, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const json = await tauriApi.studyExportFlashcardsJson(filterSubj || null);
                    setExportBox(json);
                  }}
                >
                  <Download size={12} /> Export JSON
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (!exportBox.trim()) return;
                    const rep = await tauriApi.studyImportFlashcardsJson(exportBox, filterSubj || null);
                    setExportBox("");
                    await refreshStudyData();
                    setBanner({ type: "ok", text: `Imported ${rep.created.length} card(s), skipped ${rep.skipped_duplicates} duplicate(s).` });
                  }}
                >
                  <Upload size={12} /> Import JSON
                </button>
              </div>
              {exportBox !== "" && (
                <textarea className="input-control" style={{ minHeight: 70, fontSize: 11 }} value={exportBox} onChange={(e) => setExportBox(e.target.value)} placeholder="Paste orbynotes-flashcards-v1 JSON..." />
              )}
            </div>
          </div>

          {/* Search, Filters & Card List */}
          <div className="card" style={{ gap: 10 }}>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
              <input className="input-control" style={{ flex: 1, minWidth: 180 }} placeholder="Search flashcards (FTS5)..." value={searchQ} onChange={(e) => setSearchQ(e.target.value)} />
              <select className="input-control" value={filterSubj} onChange={(e) => setFilterSubj(e.target.value)}>
                <option value="">All Subjects</option>
                {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
              </select>
              <select className="input-control" value={filterFolder} onChange={(e) => setFilterFolder(e.target.value)}>
                <option value="">All Folders</option>
                {folders.map((f) => <option key={f.id} value={f.id}>{f.name}</option>)}
              </select>
              <select className="input-control" value={filterState} onChange={(e) => setFilterState(e.target.value)}>
                <option value="">All States</option>
                <option value="new">New</option>
                <option value="learning">Learning</option>
                <option value="review">Review</option>
                <option value="suspended">Suspended</option>
              </select>
              <label style={{ fontSize: 12 }}><input type="checkbox" checked={showDraftsOnly} onChange={(e) => setShowDraftsOnly(e.target.checked)} /> Drafts Only</label>
              <label style={{ fontSize: 12 }}><input type="checkbox" checked={showArchived} onChange={(e) => setShowArchived(e.target.checked)} /> Archived</label>
              <label style={{ fontSize: 12 }}><input type="checkbox" checked={showDeleted} onChange={(e) => setShowDeleted(e.target.checked)} /> Trash</label>
            </div>

            {cards.length === 0 ? (
              <div style={{ fontSize: 12, color: "#94a3b8" }}>No flashcards match your current filters.</div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 360, overflowY: "auto" }}>
                {cards.map((c) => (
                  <div key={c.id} style={{ padding: 10, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", background: "#0b1120", display: "flex", justifyContent: "space-between", gap: 10, fontSize: 12 }}>
                    <div style={{ minWidth: 0, flex: 1 }}>
                      <div style={{ fontWeight: 600 }}>
                        {c.is_draft && <span style={{ color: "#fbbf24", marginRight: 6 }}>[DRAFT]</span>}
                        {c.front}
                      </div>
                      <div style={{ color: "#cbd5e1", marginTop: 2 }}>{c.back}</div>
                      <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 3 }}>
                        State: <strong>{c.state}</strong> · Reps: {c.reps} · S: {c.stability.toFixed(1)}d · D: {c.difficulty.toFixed(1)} · Due:{" "}
                        {new Date(c.due_at).toLocaleDateString()}
                        {c.tags_csv ? ` · Tags: ${c.tags_csv}` : ""}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: 4, flexWrap: "wrap", alignItems: "flex-start" }}>
                      {c.is_draft && (
                        <button
                          type="button"
                          className="btn btn-primary btn-sm"
                          onClick={async () => {
                            await tauriApi.studyApproveDraftFlashcards([c.id]);
                            await refreshStudyData();
                          }}
                        >
                          <Check size={12} /> Approve
                        </button>
                      )}
                      {!c.deleted_at ? (
                        <>
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => {
                              setEditingCard(c);
                              setNewFront(c.front);
                              setNewBack(c.back);
                              setNewExpl(c.explanation);
                              setNewTags(c.tags_csv);
                              setNewSubjId(c.subject_id ?? "");
                              setNewNodeId(c.syllabus_node_id ?? "");
                              setNewCardLang(c.language);
                            }}
                          >
                            <Pencil size={12} />
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm"
                            title="Reset review history"
                            onClick={async () => {
                              if (window.confirm("Reset all FSRS review history for this card?")) {
                                await tauriApi.studyResetFlashcardHistory(c.id, true);
                                await refreshStudyData();
                              }
                            }}
                          >
                            <RotateCcw size={12} />
                          </button>
                          <button
                            type="button"
                            className="btn btn-sm"
                            title={c.is_archived ? "Unarchive" : "Archive"}
                            onClick={async () => {
                              await tauriApi.studySetFlashcardArchived(c.id, !c.is_archived);
                              await refreshStudyData();
                            }}
                          >
                            <Archive size={12} />
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            onClick={async () => {
                              await tauriApi.studyDeleteFlashcard(c.id, false, true);
                              await refreshStudyData();
                            }}
                          >
                            <Trash2 size={12} />
                          </button>
                        </>
                      ) : (
                        <>
                          <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.studyRestoreFlashcard(c.id); await refreshStudyData(); }}>
                            Restore
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            onClick={async () => {
                              if (window.confirm("Permanently delete this flashcard?")) {
                                await tauriApi.studyDeleteFlashcard(c.id, true, true);
                                await refreshStudyData();
                              }
                            }}
                          >
                            Delete Forever
                          </button>
                        </>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 3: FLASHCARD REVIEW SCREEN */}
      {tab === "review" && (
        <div className="card" style={{ gap: 14, maxWidth: 780, margin: "0 auto", width: "100%" }}>
          <div className="card-head">
            <span>
              <strong>FSRS Review Queue:</strong> {dueQueue.length} remaining
            </span>
            <label style={{ fontSize: 12 }}>
              <input type="checkbox" checked={includeNewInReview} onChange={(e) => setIncludeNewInReview(e.target.checked)} /> Include New Cards
            </label>
          </div>

          {!currentReviewCard ? (
            <div style={{ padding: 28, textAlign: "center", color: "#94a3b8", fontSize: 13 }}>
              All due cards reviewed for now! Create new cards or switch to Quiz Center.
            </div>
          ) : (
            <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
              <div style={{ fontSize: 11, color: "#94a3b8" }}>
                State: <strong>{currentReviewCard.state.toUpperCase()}</strong> · Reps: {currentReviewCard.reps} · Lapses: {currentReviewCard.lapses} · Stability: {currentReviewCard.stability.toFixed(1)}d
                {currentReviewCard.source_type ? ` · Source: ${currentReviewCard.source_type}` : ""}
              </div>

              <div style={{ padding: 20, borderRadius: 10, background: "#0b1120", border: "1px solid rgba(56,189,248,0.28)", fontSize: 16, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>
                {currentReviewCard.front}
              </div>

              {!showAnswer ? (
                <button type="button" className="btn btn-primary" style={{ alignSelf: "center" }} onClick={() => setShowAnswer(true)}>
                  <Eye size={14} /> Show Answer (Space)
                </button>
              ) : (
                <>
                  <div style={{ padding: 18, borderRadius: 10, background: "rgba(15,23,42,0.85)", border: "1px solid rgba(148,163,184,0.22)", fontSize: 14, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>
                    <strong>{currentReviewCard.back}</strong>
                    {currentReviewCard.explanation && (
                      <div style={{ marginTop: 10, fontSize: 12.5, color: "#cbd5e1" }}>{currentReviewCard.explanation}</div>
                    )}
                    {currentReviewCard.source_excerpt && (
                      <div style={{ marginTop: 8, fontSize: 11, color: "#94a3b8" }}>Source Excerpt: {currentReviewCard.source_excerpt}</div>
                    )}
                  </div>

                  <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 8 }}>
                    <button type="button" className="btn btn-danger" onClick={() => void handleRateCard("again")}>
                      [1] Again
                    </button>
                    <button type="button" className="btn" onClick={() => void handleRateCard("hard")}>
                      [2] Hard
                    </button>
                    <button type="button" className="btn btn-primary" onClick={() => void handleRateCard("good")}>
                      [3] Good
                    </button>
                    <button type="button" className="btn" onClick={() => void handleRateCard("easy")}>
                      [4] Easy
                    </button>
                  </div>
                </>
              )}
            </div>
          )}
        </div>
      )}

      {/* TAB 7: STUDY SESSIONS */}
      {tab === "sessions" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 10 }}>
            <div className="card-title"><Clock size={15} color="#38bdf8" /> Study Session Tracker (Paused Time Never Counted)</div>
            {!openSession ? (
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <select className="input-control" value={sessSubj} onChange={(e) => setSessSubj(e.target.value)}>
                  <option value="">Any Subject</option>
                  {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
                </select>
                <select className="input-control" value={sessNode} onChange={(e) => setSessNode(e.target.value)}>
                  <option value="">Any Topic</option>
                  {syllabusNodes.filter((n) => !sessSubj || n.subject_id === sessSubj).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                </select>
                <input className="input-control" style={{ flex: 1 }} placeholder="Session goal (e.g. Finish Polity Ch 3 cards)..." value={sessGoal} onChange={(e) => setSessGoal(e.target.value)} />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    await tauriApi.studyStartSession(sessSubj || null, sessNode || null, sessGoal);
                    setSessGoal("");
                    await refreshStudyData();
                  }}
                >
                  <Play size={13} /> Start Session
                </button>
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                <textarea className="input-control" style={{ minHeight: 80 }} placeholder="Session notes..." value={sessNotes} onChange={(e) => setSessNotes(e.target.value)} />
                <div style={{ display: "flex", gap: 8 }}>
                  <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.studyUpdateSessionNotes(openSession.id, sessNotes); setBanner({ type: "ok", text: "Session notes saved." }); }}>
                    Save Notes
                  </button>
                </div>
              </div>
            )}
          </div>

          <div className="card" style={{ gap: 6 }}>
            <div className="card-title">Past Study Sessions ({sessionHistory.length})</div>
            {sessionHistory.map((s) => (
              <div key={s.id} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 8, border: "1px solid rgba(148,163,184,0.16)", borderRadius: 7 }}>
                <div>
                  <strong>{s.goal_text || "Study Session"}</strong> [{s.status}] · Active: <strong>{formatDuration(s.active_seconds)}</strong> · Reviews: {s.completed_reviews}
                  {s.notes ? <div style={{ color: "#94a3b8", fontSize: 11 }}>{s.notes}</div> : null}
                </div>
                <span style={{ color: "#94a3b8", fontSize: 11 }}>{new Date(s.started_at).toLocaleString()}</span>
              </div>
            ))}
          </div>
        </div>
      )}

      {/* TABS 4, 5, 6, 8 */}
      {(tab === "quiz" || tab === "revision" || tab === "syllabus" || tab === "analytics") && (
        <StudySubViews
          activeSubTab={tab}
          tzOffsetMins={tzOffsetMins}
          uiLang={uiLang}
          notes={notes}
          subjects={subjects}
          syllabusNodes={syllabusNodes}
          cards={cards}
          availableSources={availableSources}
          onOpenNoteId={onOpenNoteId}
          onSaveDraftAsNote={onSaveDraftAsNote}
          onRefreshAll={refreshStudyData}
          setBanner={setBanner}
        />
      )}
    </div>
  );
};
