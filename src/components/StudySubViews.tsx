import React, { useEffect, useState } from "react";
import {
  BarChart3,
  BookOpen,
  CheckCircle2,
  FilePlus,
  FolderTree,
  HelpCircle,
  Link2,
  Play,
  Plus,
  RotateCcw,
  Sparkles,
  Trash2,
} from "lucide-react";
import {
  tauriApi,
  type FlashcardRecord,
  type NoteRecord,
  type QuizAnswerRecord,
  type QuizAttemptRecord,
  type QuizDetail,
  type QuizRecord,
  type RevisionMaterialRecord,
  type StudyAnalyticsData,
  type StudySourceInput,
  type SubjectRecord,
  type SyllabusLinkRecord,
  type SyllabusNodeRecord,
} from "../services/tauri";

interface StudySubViewsProps {
  activeSubTab: "quiz" | "revision" | "syllabus" | "analytics";
  tzOffsetMins: number;
  uiLang: "en" | "hi";
  notes: NoteRecord[];
  subjects: SubjectRecord[];
  syllabusNodes: SyllabusNodeRecord[];
  cards: FlashcardRecord[];
  availableSources: Array<{ source_type: string; source_id: string; label: string }>;
  onOpenNoteId: (noteId: string) => void;
  onSaveDraftAsNote: (title: string, content: string) => Promise<NoteRecord>;
  onRefreshAll: () => Promise<void>;
  setBanner: (b: { type: "ok" | "err" | "warn"; text: string } | null) => void;
}

export const StudySubViews: React.FC<StudySubViewsProps> = ({
  activeSubTab,
  tzOffsetMins,
  uiLang,
  notes,
  subjects,
  syllabusNodes,
  cards,
  availableSources,
  onOpenNoteId,
  onSaveDraftAsNote,
  onRefreshAll,
  setBanner,
}) => {
  // ---- QUIZ STATE ----
  const [quizzes, setQuizzes] = useState<QuizRecord[]>([]);
  const [attempts, setAttempts] = useState<QuizAttemptRecord[]>([]);
  const [selectedSourceKeys, setSelectedSourceKeys] = useState<string[]>([]);
  const [quizTitle, setQuizTitle] = useState("");
  const [quizSubjectId, setQuizSubjectId] = useState("");
  const [quizNodeId, setQuizNodeId] = useState("");
  const [quizDifficulty, setQuizDifficulty] = useState("medium");
  const [quizLang, setQuizLang] = useState("en");
  const [quizCount, setQuizCount] = useState(5);
  const [quizMode, setQuizMode] = useState<"immediate" | "end_of_quiz">("end_of_quiz");
  const [quizTimerMins, setQuizTimerMins] = useState(0);
  const [quizTypes, setQuizTypes] = useState<string[]>(["mcq", "true_false", "short_answer"]);
  const [quizBusy, setQuizBusy] = useState(false);

  const [activeQuiz, setActiveQuiz] = useState<QuizDetail | null>(null);
  const [activeAttempt, setActiveAttempt] = useState<QuizAttemptRecord | null>(null);
  const [answersMap, setAnswersMap] = useState<Record<string, QuizAnswerRecord>>({});
  const [draftAnswers, setDraftAnswers] = useState<Record<string, string>>({});
  const [remainingSec, setRemainingSec] = useState<number | null>(null);
  const [attemptStartedMs, setAttemptStartedMs] = useState<number>(0);

  // ---- REVISION MATERIALS STATE ----
  const [revMaterials, setRevMaterials] = useState<RevisionMaterialRecord[]>([]);
  const [revType, setRevType] = useState("quick_revision");
  const [revTitle, setRevTitle] = useState("");
  const [revLang, setRevLang] = useState("en");
  const [revSubjectId, setRevSubjectId] = useState("");
  const [revNodeId, setRevNodeId] = useState("");
  const [revBusy, setRevBusy] = useState(false);
  const [editingRev, setEditingRev] = useState<RevisionMaterialRecord | null>(null);

  // ---- SYLLABUS STATE ----
  const [selectedSubjId, setSelectedSubjId] = useState("");
  const [newSubjName, setNewSubjName] = useState("");
  const [newNodeTitle, setNewNodeTitle] = useState("");
  const [newNodeLevel, setNewNodeLevel] = useState("topic");
  const [newNodeParentId, setNewNodeParentId] = useState("");
  const [selectedNodeId, setSelectedNodeId] = useState("");
  const [nodeLinks, setNodeLinks] = useState<SyllabusLinkRecord[]>([]);
  const [linkType, setLinkType] = useState<"note" | "flashcard" | "quiz" | "revision_material">("note");
  const [linkTargetId, setLinkTargetId] = useState("");
  const [syllabusImportJson, setSyllabusImportJson] = useState("");

  // ---- ANALYTICS STATE ----
  const [analytics, setAnalytics] = useState<StudyAnalyticsData | null>(null);

  const loadSubTabData = async () => {
    try {
      const [qz, att, revs, an] = await Promise.all([
        tauriApi.studyListQuizzes(),
        tauriApi.studyListQuizAttempts(),
        tauriApi.studyListRevisionMaterials(),
        tauriApi.studyGetAnalytics(tzOffsetMins),
      ]);
      setQuizzes(qz);
      setAttempts(att);
      setRevMaterials(revs);
      setAnalytics(an);
    } catch {
      // Initial empty/browser state
    }
  };

  useEffect(() => {
    void loadSubTabData();
  }, [activeSubTab]);

  useEffect(() => {
    if (selectedNodeId) {
      void tauriApi.studyListSyllabusLinks(selectedNodeId).then(setNodeLinks).catch(() => {});
    } else {
      setNodeLinks([]);
    }
  }, [selectedNodeId]);

  useEffect(() => {
    if (!activeAttempt || activeAttempt.status !== "in_progress" || remainingSec === null) return;
    if (remainingSec <= 0) return;
    const t = window.setInterval(() => {
      setRemainingSec((prev) => (prev !== null && prev > 0 ? prev - 1 : 0));
    }, 1000);
    return () => window.clearInterval(t);
  }, [activeAttempt, remainingSec]);

  const parsedSelectedSources = (): StudySourceInput[] =>
    selectedSourceKeys.map((k) => {
      const idx = k.indexOf("::");
      return { source_type: k.slice(0, idx), source_id: k.slice(idx + 2) };
    });

  const handleGenerateQuiz = async () => {
    const srcs = parsedSelectedSources();
    if (srcs.length === 0) {
      setBanner({ type: "warn", text: "Select at least one note, PDF/OCR document, or voice recording first." });
      return;
    }
    setQuizBusy(true);
    setBanner(null);
    try {
      const detail = await tauriApi.studyAiGenerateQuiz({
        title: quizTitle || `Quiz (${quizDifficulty})`,
        sources: srcs,
        subjectId: quizSubjectId || null,
        syllabusNodeId: quizNodeId || null,
        questionTypes: quizTypes,
        difficulty: quizDifficulty,
        language: quizLang,
        count: quizCount,
        randomizeOrder: true,
        randomizeOptions: true,
        timerSeconds: quizTimerMins > 0 ? quizTimerMins * 60 : null,
        mode: quizMode,
      });
      await loadSubTabData();
      await onRefreshAll();
      setActiveQuiz(detail);
      const att = await tauriApi.studyStartQuizAttempt(detail.quiz.id);
      setActiveAttempt(att);
      setAnswersMap({});
      setDraftAnswers({});
      setAttemptStartedMs(Date.now());
      setRemainingSec(detail.quiz.timer_seconds);
      setBanner({ type: "ok", text: `Generated ${detail.questions.length} source-verified questions.` });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setQuizBusy(false);
    }
  };

  const handleBeginQuiz = async (quizId: string) => {
    const detail = await tauriApi.studyGetQuizDetail(quizId);
    const att = await tauriApi.studyStartQuizAttempt(quizId);
    setActiveQuiz(detail);
    setActiveAttempt(att);
    setAnswersMap({});
    setDraftAnswers({});
    setAttemptStartedMs(Date.now());
    setRemainingSec(detail.quiz.timer_seconds);
  };

  const handleSubmitSingleAnswer = async (questionId: string, val: string, overrideCorrect?: boolean) => {
    if (!activeAttempt) return;
    const saved = await tauriApi.studySubmitQuizAnswer(activeAttempt.id, questionId, val, overrideCorrect ?? null);
    setAnswersMap((prev) => ({ ...prev, [questionId]: saved }));
  };

  const handleFinishAttempt = async () => {
    if (!activeAttempt || !activeQuiz) return;
    for (const q of activeQuiz.questions) {
      const val = draftAnswers[q.id];
      if (val && val.trim() && !answersMap[q.id]) {
        const saved = await tauriApi.studySubmitQuizAnswer(activeAttempt.id, q.id, val, null);
        setAnswersMap((prev) => ({ ...prev, [q.id]: saved }));
      }
    }
    const elapsed = Math.max(1, Math.round((Date.now() - attemptStartedMs) / 1000));
    const finished = await tauriApi.studyCompleteQuizAttempt(activeAttempt.id, elapsed);
    setActiveAttempt(finished);
    const ansList = await tauriApi.studyListAttemptAnswers(finished.id);
    const map: Record<string, QuizAnswerRecord> = {};
    ansList.forEach((a) => (map[a.question_id] = a));
    setAnswersMap(map);
    await loadSubTabData();
    await onRefreshAll();
  };

  // ==================== QUIZ TAB ====================
  if (activeSubTab === "quiz") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        {!activeQuiz ? (
          <>
            <div className="card" style={{ gap: 10 }}>
              <div className="card-head">
                <span className="card-title">
                  <HelpCircle size={15} color="#38bdf8" />{" "}
                  {uiLang === "hi" ? "AI क्विज़ जेनरेटर (प्राइवेट स्रोत)" : "AI Quiz Generator (Private Knowledge Base Only)"}
                </span>
              </div>

              <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: 8 }}>
                <input className="input-control" placeholder="Quiz title..." value={quizTitle} onChange={(e) => setQuizTitle(e.target.value)} />
                <select className="input-control" value={quizSubjectId} onChange={(e) => setQuizSubjectId(e.target.value)}>
                  <option value="">Any Subject</option>
                  {subjects.map((s) => (
                    <option key={s.id} value={s.id}>{s.name}</option>
                  ))}
                </select>
                <select className="input-control" value={quizNodeId} onChange={(e) => setQuizNodeId(e.target.value)}>
                  <option value="">Any Topic</option>
                  {syllabusNodes.filter((n) => !quizSubjectId || n.subject_id === quizSubjectId).map((n) => (
                    <option key={n.id} value={n.id}>{n.title}</option>
                  ))}
                </select>
                <select className="input-control" value={quizDifficulty} onChange={(e) => setQuizDifficulty(e.target.value)}>
                  <option value="easy">Difficulty: Easy</option>
                  <option value="medium">Difficulty: Medium</option>
                  <option value="hard">Difficulty: Hard</option>
                </select>
                <select className="input-control" value={quizLang} onChange={(e) => setQuizLang(e.target.value)}>
                  <option value="en">English</option>
                  <option value="hi">Hindi</option>
                  <option value="mixed">Mixed (EN + HI)</option>
                </select>
                <select className="input-control" value={quizMode} onChange={(e) => setQuizMode(e.target.value as "immediate" | "end_of_quiz")}>
                  <option value="end_of_quiz">End-of-Quiz Grading</option>
                  <option value="immediate">Immediate Feedback</option>
                </select>
                <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}>
                  Qs:
                  <input type="number" className="input-control" style={{ width: 62 }} min={1} max={10} value={quizCount} onChange={(e) => setQuizCount(Number(e.target.value))} />
                </label>
                <label style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12 }}>
                  Timer(m):
                  <input type="number" className="input-control" style={{ width: 62 }} min={0} max={90} value={quizTimerMins} onChange={(e) => setQuizTimerMins(Number(e.target.value))} />
                </label>
              </div>

              <div style={{ display: "flex", flexWrap: "wrap", gap: 10, fontSize: 12 }}>
                {(["mcq", "true_false", "short_answer", "fill_blank", "conceptual"] as const).map((qt) => (
                  <label key={qt} style={{ display: "flex", alignItems: "center", gap: 4, cursor: "pointer" }}>
                    <input
                      type="checkbox"
                      checked={quizTypes.includes(qt)}
                      onChange={() =>
                        setQuizTypes((prev) =>
                          prev.includes(qt) ? prev.filter((x) => x !== qt) : [...prev, qt]
                        )
                      }
                    />
                    {qt.replace("_", " ").toUpperCase()}
                  </label>
                ))}
              </div>

              <div style={{ fontSize: 12, color: "#94a3b8" }}>Select private sources to ground quiz questions:</div>
              <div style={{ maxHeight: 130, overflowY: "auto", display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))", gap: 6 }}>
                {availableSources.map((src) => {
                  const key = `${src.source_type}::${src.source_id}`;
                  return (
                    <label key={key} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, padding: "5px 8px", border: "1px solid rgba(148,163,184,0.16)", borderRadius: 6 }}>
                      <input
                        type="checkbox"
                        checked={selectedSourceKeys.includes(key)}
                        onChange={() =>
                          setSelectedSourceKeys((prev) =>
                            prev.includes(key) ? prev.filter((x) => x !== key) : [...prev, key]
                          )
                        }
                      />
                      <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{src.label}</span>
                    </label>
                  );
                })}
              </div>

              <button type="button" className="btn btn-primary btn-sm" style={{ alignSelf: "flex-start" }} disabled={quizBusy} onClick={() => void handleGenerateQuiz()}>
                <Sparkles size={13} /> {quizBusy ? "Generating via Local Ollama..." : "Generate Source-Verified Quiz"}
              </button>
            </div>

            <div className="grid-cards" style={{ gridTemplateColumns: "repeat(auto-fit, minmax(300px, 1fr))" }}>
              <div className="card" style={{ gap: 8 }}>
                <div className="card-title">Saved Quizzes ({quizzes.length})</div>
                {quizzes.map((q) => (
                  <div key={q.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", fontSize: 12 }}>
                    <div>
                      <strong>{q.title}</strong>
                      <div style={{ fontSize: 11, color: "#94a3b8" }}>{q.question_count} Qs · {q.difficulty} · {q.mode}</div>
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleBeginQuiz(q.id)}>
                        <Play size={12} /> Start
                      </button>
                      <button
                        type="button"
                        className="btn btn-danger btn-sm"
                        onClick={async () => {
                          if (window.confirm(`Delete quiz "${q.title}"?`)) {
                            await tauriApi.studyDeleteQuiz(q.id, true);
                            await loadSubTabData();
                          }
                        }}
                      >
                        <Trash2 size={12} />
                      </button>
                    </div>
                  </div>
                ))}
              </div>

              <div className="card" style={{ gap: 8 }}>
                <div className="card-title">Quiz History &amp; Retakes ({attempts.length})</div>
                {attempts.map((a) => (
                  <div key={a.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", fontSize: 12 }}>
                    <div>
                      <strong>{a.quiz_title}</strong>
                      <div style={{ fontSize: 11, color: "#94a3b8" }}>
                        Score: <strong>{a.score}%</strong> ({a.correct_count}/{a.total_questions}) · {a.duration_seconds}s
                      </div>
                    </div>
                    {a.incorrect_count > 0 && (
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={async () => {
                          const retake = await tauriApi.studyCreateRetakeIncorrectQuiz(a.id);
                          await handleBeginQuiz(retake.quiz.id);
                        }}
                      >
                        <RotateCcw size={12} /> Retake Wrong ({a.incorrect_count})
                      </button>
                    )}
                  </div>
                ))}
              </div>
            </div>
          </>
        ) : (
          <div className="card" style={{ gap: 12 }}>
            <div className="card-head">
              <div>
                <strong>{activeQuiz.quiz.title}</strong> ({activeQuiz.quiz.difficulty.toUpperCase()})
                {remainingSec !== null && (
                  <span style={{ marginLeft: 12, color: remainingSec < 30 ? "#f87171" : "#38bdf8", fontSize: 12 }}>
                    Time Left: {Math.floor(remainingSec / 60)}:{String(remainingSec % 60).padStart(2, "0")}
                  </span>
                )}
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {activeAttempt?.status === "in_progress" && (
                  <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleFinishAttempt()}>
                    <CheckCircle2 size={13} /> Finish &amp; Score
                  </button>
                )}
                <button type="button" className="btn btn-sm" onClick={() => { setActiveQuiz(null); setActiveAttempt(null); }}>
                  Back to Quiz Center
                </button>
              </div>
            </div>

            {activeAttempt?.status === "completed" && (
              <div className="banner-notice banner-ok">
                Completed Score: <strong>{activeAttempt.score}%</strong> ({activeAttempt.correct_count} correct, {activeAttempt.incorrect_count} incorrect in {activeAttempt.duration_seconds}s).
              </div>
            )}

            <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
              {activeQuiz.questions.map((q, idx) => {
                const ans = answersMap[q.id];
                const showReveal = Boolean(activeAttempt?.status === "completed" || (activeQuiz.quiz.mode === "immediate" && ans));
                return (
                  <div key={q.id} style={{ padding: 12, borderRadius: 10, background: "#0b1120", border: "1px solid rgba(148,163,184,0.18)", display: "flex", flexDirection: "column", gap: 8 }}>
                    <div style={{ display: "flex", justifyContent: "space-between", fontSize: 12 }}>
                      <strong>Q{idx + 1}. [{q.question_type.toUpperCase()}] {q.question_text}</strong>
                      <span style={{ color: "#38bdf8", fontSize: 11 }}>Source: {q.source_title}{q.page_number ? ` (p.${q.page_number})` : ""}</span>
                    </div>

                    {q.options.length > 0 ? (
                      <div style={{ display: "flex", flexDirection: "column", gap: 5 }}>
                        {q.options.map((opt) => (
                          <label key={opt} style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12.5, cursor: "pointer" }}>
                            <input
                              type="radio"
                              name={`q-${q.id}`}
                              disabled={activeAttempt?.status === "completed"}
                              checked={(draftAnswers[q.id] ?? ans?.user_answer ?? "") === opt}
                              onChange={() => {
                                setDraftAnswers((prev) => ({ ...prev, [q.id]: opt }));
                                if (activeQuiz.quiz.mode === "immediate") {
                                  void handleSubmitSingleAnswer(q.id, opt);
                                }
                              }}
                            />
                            <span>{opt}</span>
                          </label>
                        ))}
                      </div>
                    ) : (
                      <div style={{ display: "flex", gap: 8 }}>
                        <input
                          className="input-control"
                          style={{ flex: 1 }}
                          disabled={activeAttempt?.status === "completed"}
                          placeholder="Type your answer..."
                          value={draftAnswers[q.id] ?? ans?.user_answer ?? ""}
                          onChange={(e) => setDraftAnswers((prev) => ({ ...prev, [q.id]: e.target.value }))}
                        />
                        {activeQuiz.quiz.mode === "immediate" && activeAttempt?.status === "in_progress" && (
                          <button type="button" className="btn btn-sm" onClick={() => void handleSubmitSingleAnswer(q.id, draftAnswers[q.id] ?? "")}>
                            Check
                          </button>
                        )}
                      </div>
                    )}

                    {showReveal && (
                      <div style={{ padding: 8, borderRadius: 6, background: ans?.is_correct ? "rgba(16,185,129,0.12)" : "rgba(239,68,68,0.12)", fontSize: 12 }}>
                        <div>
                          <strong>{ans?.is_correct ? "Correct" : "Incorrect"}</strong> · Expected Answer: <strong>{q.correct_answer}</strong>
                        </div>
                        <div style={{ color: "#cbd5e1", marginTop: 4 }}>{q.explanation}</div>
                        <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 4 }}>Ref Excerpt: {q.source_excerpt}</div>
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </div>
        )}
      </div>
    );
  }

  // ==================== REVISION MATERIALS TAB ====================
  if (activeSubTab === "revision") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><BookOpen size={15} color="#38bdf8" /> AI Revision Notes &amp; Study Material (Editable Drafts)</span>
          </div>
          <div style={{ display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(170px, 1fr))", gap: 8 }}>
            <select className="input-control" value={revType} onChange={(e) => setRevType(e.target.value)}>
              <option value="quick_revision">Quick Revision Notes</option>
              <option value="chapter_summary">Chapter Summary</option>
              <option value="definitions">Important Definitions</option>
              <option value="key_facts">Key Facts &amp; Dates</option>
              <option value="formula_sheet">Formula Sheet</option>
              <option value="concept_explanation">Concept Explanations</option>
              <option value="qa_set">Question-Answer Set</option>
              <option value="checklist">Revision Checklist</option>
            </select>
            <input className="input-control" placeholder="Material title..." value={revTitle} onChange={(e) => setRevTitle(e.target.value)} />
            <select className="input-control" value={revLang} onChange={(e) => setRevLang(e.target.value)}>
              <option value="en">Output: English</option>
              <option value="hi">Output: Hindi</option>
              <option value="mixed">Output: Hinglish / Mixed</option>
            </select>
            <select className="input-control" value={revSubjectId} onChange={(e) => setRevSubjectId(e.target.value)}>
              <option value="">Any Subject</option>
              {subjects.map((s) => <option key={s.id} value={s.id}>{s.name}</option>)}
            </select>
            <select className="input-control" value={revNodeId} onChange={(e) => setRevNodeId(e.target.value)}>
              <option value="">Any Topic</option>
              {syllabusNodes.filter((n) => !revSubjectId || n.subject_id === revSubjectId).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
            </select>
          </div>

          <div style={{ maxHeight: 120, overflowY: "auto", display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(220px, 1fr))", gap: 6 }}>
            {availableSources.map((src) => {
              const key = `${src.source_type}::${src.source_id}`;
              return (
                <label key={key} style={{ display: "flex", alignItems: "center", gap: 6, fontSize: 12, padding: "5px 8px", border: "1px solid rgba(148,163,184,0.16)", borderRadius: 6 }}>
                  <input
                    type="checkbox"
                    checked={selectedSourceKeys.includes(key)}
                    onChange={() =>
                      setSelectedSourceKeys((prev) => prev.includes(key) ? prev.filter((x) => x !== key) : [...prev, key])
                    }
                  />
                  <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>{src.label}</span>
                </label>
              );
            })}
          </div>

          <button
            type="button"
            className="btn btn-primary btn-sm"
            style={{ alignSelf: "flex-start" }}
            disabled={revBusy}
            onClick={async () => {
              const srcs = parsedSelectedSources();
              if (srcs.length === 0) {
                setBanner({ type: "warn", text: "Select at least one private source first." });
                return;
              }
              setRevBusy(true);
              try {
                const mat = await tauriApi.studyAiGenerateRevisionMaterial({
                  materialType: revType,
                  title: revTitle,
                  sources: srcs,
                  subjectId: revSubjectId || null,
                  syllabusNodeId: revNodeId || null,
                  language: revLang,
                });
                setEditingRev(mat);
                await loadSubTabData();
                setBanner({ type: "ok", text: "Generated revision draft with source citations. Edit and confirm to save." });
              } catch (err) {
                setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
              } finally {
                setRevBusy(false);
              }
            }}
          >
            <Sparkles size={13} /> {revBusy ? "Generating..." : "Generate Revision Material Draft"}
          </button>
        </div>

        {editingRev && (
          <div className="card" style={{ gap: 10 }}>
            <div className="card-head">
              <input className="input-control" style={{ flex: 1, marginRight: 8 }} value={editingRev.title} onChange={(e) => setEditingRev({ ...editingRev, title: e.target.value })} />
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const up = await tauriApi.studyUpdateRevisionMaterial({
                      id: editingRev.id,
                      title: editingRev.title,
                      content: editingRev.content,
                      isDraft: false,
                    });
                    setEditingRev(up);
                    await loadSubTabData();
                    setBanner({ type: "ok", text: "Draft approved & saved cleanly." });
                  }}
                >
                  Approve Draft
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    const note = await onSaveDraftAsNote(editingRev.title, editingRev.content);
                    const up = await tauriApi.studyUpdateRevisionMaterial({
                      id: editingRev.id,
                      title: editingRev.title,
                      content: editingRev.content,
                      isDraft: false,
                      savedNoteId: note.id,
                    });
                    setEditingRev(up);
                    await loadSubTabData();
                    setBanner({ type: "ok", text: `Saved as Markdown note "${note.title}".` });
                  }}
                >
                  <FilePlus size={13} /> Save as Note
                </button>
              </div>
            </div>
            <textarea
              className="markdown-textarea"
              style={{ minHeight: 240, border: "1px solid rgba(148,163,184,0.2)", borderRadius: 8 }}
              value={editingRev.content}
              onChange={(e) => setEditingRev({ ...editingRev, content: e.target.value })}
            />
          </div>
        )}

        <div className="card" style={{ gap: 8 }}>
          <div className="card-title">Saved Revision Materials ({revMaterials.length})</div>
          {revMaterials.map((m) => (
            <div key={m.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 8, border: "1px solid rgba(148,163,184,0.16)", fontSize: 12 }}>
              <div>
                <strong>[{m.material_type}]</strong> {m.title}{" "}
                <span style={{ color: m.is_draft ? "#fbbf24" : "#34d399" }}>
                  ({m.is_draft ? "Draft" : "Approved"})
                </span>
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button type="button" className="btn btn-sm" onClick={() => setEditingRev(m)}>Edit</button>
                {m.saved_note_id && (
                  <button type="button" className="btn btn-sm" onClick={() => onOpenNoteId(m.saved_note_id!)}>Open Note</button>
                )}
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={async () => {
                    if (window.confirm(`Delete revision material "${m.title}"?`)) {
                      await tauriApi.studyDeleteRevisionMaterial(m.id, true);
                      if (editingRev?.id === m.id) setEditingRev(null);
                      await loadSubTabData();
                    }
                  }}
                >
                  <Trash2 size={12} />
                </button>
              </div>
            </div>
          ))}
        </div>
      </div>
    );
  }

  // ==================== SYLLABUS MANAGER TAB ====================
  if (activeSubTab === "syllabus") {
    const activeSubj = selectedSubjId || subjects[0]?.id || "";
    const filteredNodes = syllabusNodes.filter((n) => !activeSubj || n.subject_id === activeSubj);
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><FolderTree size={15} color="#38bdf8" /> Editable Syllabus &amp; Exam Hierarchy (Exam → Subject → Chapter → Topic → Subtopic)</span>
            <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
              {(["UPSC", "NEET", "JEE", "General", "Custom"] as const).map((tpl) => (
                <button
                  key={tpl}
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    await tauriApi.studySeedSyllabusTemplate(tpl);
                    await onRefreshAll();
                    setBanner({ type: "ok", text: `Added editable ${tpl} starter template.` });
                  }}
                >
                  + {tpl} Template
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input className="input-control" placeholder="New subject name..." value={newSubjName} onChange={(e) => setNewSubjName(e.target.value)} />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!newSubjName.trim()) return;
                const s = await tauriApi.studyCreateSubject("Custom", newSubjName.trim(), "Custom editable subject");
                setNewSubjName("");
                setSelectedSubjId(s.id);
                await onRefreshAll();
              }}
            >
              <Plus size={12} /> Add Subject
            </button>
            <select className="input-control" value={activeSubj} onChange={(e) => setSelectedSubjId(e.target.value)}>
              <option value="">All Subjects</option>
              {subjects.map((s) => <option key={s.id} value={s.id}>[{s.exam_template}] {s.name}</option>)}
            </select>
            {activeSubj && (
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={async () => {
                  if (window.confirm("Delete selected subject and its syllabus nodes? Linked notes will NOT be deleted.")) {
                    await tauriApi.studyDeleteSubject(activeSubj, true);
                    setSelectedSubjId("");
                    await onRefreshAll();
                  }
                }}
              >
                Delete Subject
              </button>
            )}
          </div>

          {activeSubj && (
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
              <select className="input-control" value={newNodeParentId} onChange={(e) => setNewNodeParentId(e.target.value)}>
                <option value="">Root Level</option>
                {filteredNodes.map((n) => <option key={n.id} value={n.id}>Parent: [{n.level_type}] {n.title}</option>)}
              </select>
              <select className="input-control" value={newNodeLevel} onChange={(e) => setNewNodeLevel(e.target.value)}>
                <option value="exam">Exam</option>
                <option value="subject">Subject</option>
                <option value="chapter">Chapter</option>
                <option value="topic">Topic</option>
                <option value="subtopic">Subtopic</option>
              </select>
              <input className="input-control" style={{ flex: 1 }} placeholder="Chapter / Topic / Subtopic title..." value={newNodeTitle} onChange={(e) => setNewNodeTitle(e.target.value)} />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  if (!newNodeTitle.trim()) return;
                  await tauriApi.studyCreateSyllabusNode(activeSubj, newNodeParentId || null, newNodeLevel, newNodeTitle.trim());
                  setNewNodeTitle("");
                  await onRefreshAll();
                }}
              >
                Add Node
              </button>
            </div>
          )}
        </div>

        <div className="grid-cards" style={{ gridTemplateColumns: "1.3fr 1fr" }}>
          <div className="card" style={{ gap: 6, maxHeight: 360, overflowY: "auto" }}>
            <div className="card-title">Syllabus Nodes ({filteredNodes.length})</div>
            {filteredNodes.map((n) => (
              <div
                key={n.id}
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  padding: "6px 10px",
                  borderRadius: 7,
                  border: selectedNodeId === n.id ? "1px solid #38bdf8" : "1px solid rgba(148,163,184,0.16)",
                  background: selectedNodeId === n.id ? "rgba(56,189,248,0.08)" : "#0b1120",
                  fontSize: 12,
                }}
              >
                <button type="button" style={{ background: "transparent", border: "none", color: "#f1f5f9", textAlign: "left", cursor: "pointer", flex: 1 }} onClick={() => setSelectedNodeId(n.id)}>
                  <strong>[{n.level_type}]</strong> {n.title}{" "}
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>({n.linked_notes_count} notes · {n.linked_cards_count} cards)</span>
                </button>
                <div style={{ display: "flex", gap: 4 }}>
                  <select
                    className="input-control"
                    style={{ fontSize: 11, padding: "2px 4px" }}
                    value={n.status}
                    onChange={async (e) => {
                      await tauriApi.studyUpdateSyllabusNode(n.id, null, e.target.value, null);
                      await onRefreshAll();
                    }}
                  >
                    <option value="not_started">Not Started</option>
                    <option value="in_progress">In Progress</option>
                    <option value="revision">Revision</option>
                    <option value="completed">Completed</option>
                  </select>
                  <button
                    type="button"
                    className="tool-btn"
                    onClick={async () => {
                      if (window.confirm(`Delete node "${n.title}"?`)) {
                        await tauriApi.studyDeleteSyllabusNode(n.id, true);
                        await onRefreshAll();
                      }
                    }}
                  >
                    <Trash2 size={12} color="#f87171" />
                  </button>
                </div>
              </div>
            ))}
          </div>

          <div className="card" style={{ gap: 10 }}>
            <div className="card-title"><Link2 size={14} color="#38bdf8" /> Link Knowledge to Topic</div>
            {selectedNodeId ? (
              <>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <select className="input-control" value={linkType} onChange={(e) => { setLinkType(e.target.value as any); setLinkTargetId(""); }}>
                    <option value="note">Markdown Note</option>
                    <option value="flashcard">Flashcard</option>
                    <option value="quiz">Quiz</option>
                    <option value="revision_material">Revision Material</option>
                  </select>
                  <select className="input-control" style={{ flex: 1 }} value={linkTargetId} onChange={(e) => setLinkTargetId(e.target.value)}>
                    <option value="">Choose item...</option>
                    {linkType === "note" && notes.map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                    {linkType === "flashcard" && cards.map((c) => <option key={c.id} value={c.id}>{c.front.slice(0, 60)}</option>)}
                    {linkType === "quiz" && quizzes.map((q) => <option key={q.id} value={q.id}>{q.title}</option>)}
                    {linkType === "revision_material" && revMaterials.map((r) => <option key={r.id} value={r.id}>{r.title}</option>)}
                  </select>
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={async () => {
                      if (!linkTargetId) return;
                      await tauriApi.studyLinkEntity(selectedNodeId, linkType, linkTargetId);
                      const links = await tauriApi.studyListSyllabusLinks(selectedNodeId);
                      setNodeLinks(links);
                      await onRefreshAll();
                    }}
                  >
                    Link
                  </button>
                </div>
                <div style={{ display: "flex", flexDirection: "column", gap: 4 }}>
                  {nodeLinks.map((lk) => (
                    <div key={lk.id} style={{ fontSize: 12, padding: "5px 8px", borderRadius: 6, border: "1px solid rgba(148,163,184,0.16)" }}>
                      <strong>[{lk.entity_type}]</strong> {lk.entity_title}
                    </div>
                  ))}
                </div>
              </>
            ) : (
              <div style={{ fontSize: 12, color: "#94a3b8" }}>Select a syllabus node on the left to link notes, flashcards, quizzes, or revision drafts.</div>
            )}

            <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 6 }}>
              <strong style={{ fontSize: 12 }}>Import Custom Syllabus JSON</strong>
              <textarea
                className="input-control"
                style={{ minHeight: 60, fontSize: 11 }}
                placeholder='{"subject_name":"Law","chapters":[{"title":"Constitution","topics":["Art 14","Art 21"]}]}'
                value={syllabusImportJson}
                onChange={(e) => setSyllabusImportJson(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-sm"
                style={{ alignSelf: "flex-start" }}
                onClick={async () => {
                  try {
                    await tauriApi.studyImportSyllabusJson(syllabusImportJson);
                    setSyllabusImportJson("");
                    await onRefreshAll();
                    setBanner({ type: "ok", text: "Imported custom syllabus structure." });
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                Import Syllabus JSON
              </button>
            </div>
          </div>
        </div>
      </div>
    );
  }

  // ==================== PROGRESS ANALYTICS TAB ====================
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="banner-notice banner-warn" style={{ fontSize: 12 }}>
        <BarChart3 size={14} style={{ verticalAlign: "middle", marginRight: 6 }} />
        {analytics?.disclaimer ?? "Quiz accuracy and FSRS retention estimates are calculated separately from actual stored review/quiz data."}
      </div>

      <div className="grid-cards">
        <div className="card">
          <div className="card-title">Study Time</div>
          <div className="card-body">
            <div>Today: <strong>{analytics?.daily_study_minutes ?? 0} min</strong></div>
            <div>This Week: <strong>{analytics?.weekly_study_minutes ?? 0} min</strong></div>
          </div>
        </div>
        <div className="card">
          <div className="card-title">Review Completion</div>
          <div className="card-body">
            <div>Completed / Due: <strong>{analytics?.completed_today_count ?? 0} / {(analytics?.due_now_count ?? 0) + (analytics?.completed_today_count ?? 0)}</strong></div>
            <div>Completion Rate: <strong>{analytics?.review_completion_rate_pct !== null && analytics?.review_completion_rate_pct !== undefined ? `${analytics.review_completion_rate_pct}%` : "N/A"}</strong></div>
          </div>
        </div>
        <div className="card">
          <div className="card-title">Quiz Accuracy vs Retention</div>
          <div className="card-body">
            <div>Quiz Accuracy: <strong>{analytics?.overall_quiz_accuracy_pct !== null && analytics?.overall_quiz_accuracy_pct !== undefined ? `${analytics.overall_quiz_accuracy_pct}%` : "No quizzes yet"}</strong></div>
            <div>Est. FSRS Retention: <strong>{analytics?.estimated_retention_pct !== null && analytics?.estimated_retention_pct !== undefined ? `${analytics.estimated_retention_pct}%` : "No reviews yet"}</strong></div>
          </div>
        </div>
      </div>

      <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
        <div className="card" style={{ gap: 6 }}>
          <div className="card-title">Weak Topics (&lt;65% Quiz Accuracy or Repeated Lapses)</div>
          {(analytics?.weak_topics.length ?? 0) === 0 ? (
            <div style={{ fontSize: 12, color: "#94a3b8" }}>No weak topics flagged yet based on recorded reviews/quizzes.</div>
          ) : (
            analytics?.weak_topics.map((w) => (
              <div key={w.label} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(251,191,36,0.3)" }}>
                <strong>{w.label}</strong> · Quiz Accuracy: {w.quiz_accuracy_pct ?? "N/A"}% · Card Lapses: {w.lapses_count}
              </div>
            ))
          )}
        </div>
        <div className="card" style={{ gap: 6 }}>
          <div className="card-title">Repeatedly Incorrect Questions</div>
          {(analytics?.repeatedly_incorrect.length ?? 0) === 0 ? (
            <div style={{ fontSize: 12, color: "#94a3b8" }}>No repeatedly missed quiz questions recorded.</div>
          ) : (
            analytics?.repeatedly_incorrect.map((rq) => (
              <div key={rq.question_id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(239,68,68,0.28)" }}>
                <strong>Missed {rq.wrong_count}x:</strong> {rq.question_text} <span style={{ color: "#94a3b8" }}>({rq.source_title})</span>
              </div>
            ))
          )}
        </div>
      </div>
    </div>
  );
};
