import React, { useCallback, useEffect, useState } from "react";
import {
  BarChart3,
  Bell,
  CalendarDays,
  Check,
  CheckSquare,
  Clock,
  Flame,
  FolderKanban,
  LayoutDashboard,
  Link2,
  ListChecks,
  Plus,
  RefreshCw,
  Sparkles,
  Target,
  Trash2,
} from "lucide-react";
import { ProductivityPanels } from "../components/ProductivityPanels";
import {
  isTauriRuntime,
  tauriApi,
  type FocusSessionRecord,
  type GoalRecord,
  type NoteRecord,
  type ProductivityDashboardData,
  type ProjectDetail,
  type ProjectRecord,
  type TaskRecord,
} from "../services/tauri";

type ProdTab =
  | "dashboard"
  | "tasks"
  | "projects"
  | "goals"
  | "calendar"
  | "planner"
  | "habits"
  | "reminders"
  | "focus";

interface ProductivityProps {
  notes: NoteRecord[];
  onOpenNoteId: (noteId: string) => void;
}

export const Productivity: React.FC<ProductivityProps> = ({ notes, onOpenNoteId }) => {
  const [tab, setTab] = useState<ProdTab>("dashboard");
  const [uiLang, setUiLang] = useState<"en" | "hi">("en");
  const tzOffsetMins = -new Date().getTimezoneOffset();
  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  const [dashboard, setDashboard] = useState<ProductivityDashboardData | null>(null);
  const [tasks, setTasks] = useState<TaskRecord[]>([]);
  const [projects, setProjects] = useState<ProjectRecord[]>([]);
  const [selectedProj, setSelectedProj] = useState<ProjectDetail | null>(null);
  const [projView, setProjView] = useState<"list" | "kanban" | "timeline" | "milestones">("list");
  const [goals, setGoals] = useState<GoalRecord[]>([]);
  const [openFocus, setOpenFocus] = useState<FocusSessionRecord | null>(null);

  // Task Filters & Creation
  const [taskQ, setTaskQ] = useState("");
  const [taskStatusFilter, setTaskStatusFilter] = useState("");
  const [taskDraftsOnly, setTaskDraftsOnly] = useState(false);
  const [taskViewMode, setTaskViewMode] = useState<"list" | "kanban">("list");
  const [bulkIds, setBulkIds] = useState<string[]>([]);
  const [dragTaskId, setDragTaskId] = useState<string | null>(null);

  const [tTitle, setTTitle] = useState("");
  const [tPrio, setTPrio] = useState("medium");
  const [tEst, setTEst] = useState(30);
  const [tDue, setTDue] = useState("");
  const [tProjId, setTProjId] = useState("");
  const [tGoalId, setTGoalId] = useState("");
  const [tNoteId, setTNoteId] = useState("");
  const [tRecur, setTRecur] = useState("none");

  const [noteExtractId, setNoteExtractId] = useState("");
  const [aiBusy, setAiBusy] = useState(false);
  const [subtaskText, setSubtaskText] = useState<Record<string, string>>({});
  const [depTarget, setDepTarget] = useState<Record<string, string>>({});

  // Project Creation & Milestones
  const [pName, setPName] = useState("");
  const [pObj, setPObj] = useState("");
  const [pPrio, setPPrio] = useState("medium");
  const [pGoalId, setPGoalId] = useState("");
  const [msTitle, setMsTitle] = useState("");
  const [linkNoteId, setLinkNoteId] = useState("");

  // Goal Creation & Milestones
  const [gTitle, setGTitle] = useState("");
  const [gCat, setGCat] = useState("learning");
  const [gHoriz, setGHoriz] = useState("quarterly");
  const [gMetric, setGMetric] = useState("chapters");
  const [gTarget, setGTarget] = useState(100);
  const [gCriteria, setGCriteria] = useState("");
  const [gNoteId, setGNoteId] = useState("");
  const [gmText, setGmText] = useState<Record<string, string>>({});

  const refreshAll = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [dash, tList, pList, gList, openF] = await Promise.all([
        tauriApi.prodGetDashboard(tzOffsetMins),
        tauriApi.prodSearchTasks({
          query: taskQ || null,
          status: taskStatusFilter || null,
          include_drafts: true,
          drafts_only: taskDraftsOnly,
          include_archived: false,
          include_deleted: false,
          limit: 100,
          offset: 0,
        }),
        tauriApi.prodListProjects(),
        tauriApi.prodListGoals(),
        tauriApi.prodGetOpenFocusSession(),
      ]);
      setDashboard(dash);
      setTasks(tList);
      setProjects(pList);
      setGoals(gList);
      setOpenFocus(openF);
      if (selectedProj) {
        const refP = await tauriApi.prodGetProjectDetail(selectedProj.project.id).catch(() => null);
        if (refP) setSelectedProj(refP);
      }
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  }, [tzOffsetMins, taskQ, taskStatusFilter, taskDraftsOnly, selectedProj?.project.id]);

  useEffect(() => {
    void refreshAll();
  }, [refreshAll]);

  const tabLabels: Record<ProdTab, string> = {
    dashboard: uiLang === "hi" ? "उत्पादकता डैशबोर्ड" : "Dashboard",
    tasks: uiLang === "hi" ? "कार्य" : `Tasks (${dashboard?.open_tasks_count ?? 0})`,
    projects: uiLang === "hi" ? "प्रोजेक्ट्स" : "Projects",
    goals: uiLang === "hi" ? "लक्ष्य" : "Goals",
    calendar: uiLang === "hi" ? "कैलेंडर" : "Calendar",
    planner: uiLang === "hi" ? "दैनिक योजना" : "Daily Planner",
    habits: uiLang === "hi" ? "आदतें" : "Habits",
    reminders: uiLang === "hi" ? "रिमाइंडर" : "Reminders",
    focus: uiLang === "hi" ? "फ़ोकस टाइमर" : "Focus Timer",
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Header & Navigation */}
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <div className="card-title">
            <CheckSquare size={17} color="#38bdf8" />
            <span>OrbyNotes — Personal Productivity, Tasks, Goals &amp; Calendar (Phase 7)</span>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
            <select
              className="input-control"
              value={uiLang}
              onChange={(e) => setUiLang(e.target.value as "en" | "hi")}
              aria-label="Productivity UI language"
            >
              <option value="en">UI: English</option>
              <option value="hi">UI: हिन्दी</option>
            </select>
            <button type="button" className="btn btn-sm" onClick={() => void refreshAll()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
          {(
            [
              ["dashboard", tabLabels.dashboard, LayoutDashboard],
              ["tasks", tabLabels.tasks, CheckSquare],
              ["projects", tabLabels.projects, FolderKanban],
              ["goals", tabLabels.goals, Target],
              ["calendar", tabLabels.calendar, CalendarDays],
              ["planner", tabLabels.planner, ListChecks],
              ["habits", tabLabels.habits, Flame],
              ["reminders", tabLabels.reminders, Bell],
              ["focus", tabLabels.focus, Clock],
            ] as const
          ).map(([id, lbl, Icon]) => (
            <button
              key={id}
              type="button"
              className={`btn btn-sm ${tab === id ? "btn-primary" : ""}`}
              onClick={() => setTab(id as ProdTab)}
            >
              <Icon size={13} /> {lbl}
            </button>
          ))}
        </div>

        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* TAB 1: PRODUCTIVITY DASHBOARD */}
      {tab === "dashboard" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards">
            <div className="card">
              <div className="card-title">Tasks Summary</div>
              <div className="card-body">
                <div>Open Tasks: <strong>{dashboard?.open_tasks_count ?? 0}</strong></div>
                <div>Overdue: <strong style={{ color: (dashboard?.overdue_tasks_count ?? 0) > 0 ? "#f87171" : "#cbd5e1" }}>{dashboard?.overdue_tasks_count ?? 0}</strong></div>
                <div>Completed: <strong>{dashboard?.completed_tasks_count ?? 0}</strong> ({dashboard?.task_completion_rate_pct ?? 0}%)</div>
                <div>Draft Tasks (AI): <strong>{dashboard?.draft_tasks_count ?? 0}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title"><BarChart3 size={14} color="#38bdf8" /> Scheduled vs Tracked Time</div>
              <div className="card-body">
                <div>Scheduled Events (7d): <strong>{dashboard?.scheduled_minutes_total ?? 0} min</strong></div>
                <div>Tracked Active Focus: <strong>{dashboard?.tracked_active_minutes_total ?? 0} min</strong></div>
                <div>Estimated Open Task Time: <strong>{dashboard?.estimated_task_minutes_open ?? 0} min</strong></div>
                <div>Logged Task Actuals: <strong>{dashboard?.actual_task_minutes_logged ?? 0} min</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Projects, Goals &amp; Habits</div>
              <div className="card-body">
                <div>Active Projects: <strong>{dashboard?.active_projects.length ?? 0}</strong></div>
                <div>Active Goals: <strong>{dashboard?.goals.length ?? 0}</strong></div>
                <div>Active Habits: <strong>{dashboard?.habits.length ?? 0}</strong></div>
              </div>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Project Progress (Real Task &amp; Milestone Counts)</div>
              {dashboard?.active_projects.map((p) => (
                <div key={p.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(148,163,184,0.14)" }}>
                  <strong>{p.name}</strong> · {p.progress_pct}% ({p.completed_tasks}/{p.total_tasks} tasks, {p.completed_milestones}/{p.total_milestones} milestones)
                </div>
              ))}
            </div>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Recent Audit Activity</div>
              {dashboard?.recent_history.slice(0, 8).map((h) => (
                <div key={h.id} style={{ fontSize: 11.5, padding: 5, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
                  <strong>{h.action_type}</strong> ({h.entity_type}) · {new Date(h.created_at).toLocaleString()}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: TASK MANAGER */}
      {tab === "tasks" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards" style={{ gridTemplateColumns: "1.2fr 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <div className="card-title">Create Task</div>
              <input className="input-control" placeholder="Task title..." value={tTitle} onChange={(e) => setTTitle(e.target.value)} />
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr", gap: 6 }}>
                <select className="input-control" value={tPrio} onChange={(e) => setTPrio(e.target.value)}>
                  <option value="low">Low</option>
                  <option value="medium">Medium</option>
                  <option value="high">High</option>
                  <option value="critical">Critical</option>
                </select>
                <input type="number" className="input-control" min={0} placeholder="Est mins" value={tEst} onChange={(e) => setTEst(Number(e.target.value))} />
                <select className="input-control" value={tRecur} onChange={(e) => setTRecur(e.target.value)}>
                  <option value="none">One-time</option>
                  <option value="daily">Repeats Daily</option>
                  <option value="weekly">Repeats Weekly</option>
                  <option value="monthly">Repeats Monthly</option>
                </select>
              </div>
              <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr 1fr", gap: 6 }}>
                <input type="datetime-local" className="input-control" value={tDue} onChange={(e) => setTDue(e.target.value)} />
                <select className="input-control" value={tProjId} onChange={(e) => setTProjId(e.target.value)}>
                  <option value="">No Project</option>
                  {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
                </select>
                <select className="input-control" value={tGoalId} onChange={(e) => setTGoalId(e.target.value)}>
                  <option value="">No Goal</option>
                  {goals.map((g) => <option key={g.id} value={g.id}>{g.title}</option>)}
                </select>
                <select className="input-control" value={tNoteId} onChange={(e) => setTNoteId(e.target.value)}>
                  <option value="">Link Note...</option>
                  {notes.filter((n) => !n.deleted_at).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                </select>
              </div>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                style={{ alignSelf: "flex-start" }}
                onClick={async () => {
                  if (!tTitle.trim()) return;
                  await tauriApi.prodCreateTask({
                    title: tTitle.trim(),
                    priority: tPrio,
                    status: "next",
                    due_date: tDue ? new Date(tDue).toISOString() : null,
                    estimated_mins: tEst,
                    project_id: tProjId || null,
                    goal_id: tGoalId || null,
                    linked_note_id: tNoteId || null,
                    recurrence_rule: tRecur === "none" ? null : tRecur,
                  });
                  setTTitle("");
                  await refreshAll();
                }}
              >
                <Plus size={12} /> Create Task
              </button>
            </div>

            <div className="card" style={{ gap: 8 }}>
              <div className="card-title"><Sparkles size={14} color="#38bdf8" /> Knowledge-to-Action (AI Draft Tasks)</div>
              <select className="input-control" value={noteExtractId} onChange={(e) => setNoteExtractId(e.target.value)}>
                <option value="">Choose private note to extract action items...</option>
                {notes.filter((n) => !n.deleted_at).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
              </select>
              <button
                type="button"
                className="btn btn-sm"
                disabled={aiBusy || !noteExtractId}
                onClick={async () => {
                  setAiBusy(true);
                  try {
                    const drafts = await tauriApi.prodAiExtractNoteTasks(noteExtractId, tProjId || null, tGoalId || null);
                    setTaskDraftsOnly(true);
                    await refreshAll();
                    setBanner({ type: "ok", text: `Extracted ${drafts.length} draft task(s). Approve before adding to your active schedule.` });
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  } finally {
                    setAiBusy(false);
                  }
                }}
              >
                <Sparkles size={12} /> {aiBusy ? "Extracting..." : "Extract Draft Action Items"}
              </button>
            </div>
          </div>

          <div className="card" style={{ gap: 10 }}>
            <div style={{ display: "flex", gap: 8, flexWrap: "wrap", alignItems: "center" }}>
              <input className="input-control" style={{ flex: 1 }} placeholder="Search tasks (FTS5)..." value={taskQ} onChange={(e) => setTaskQ(e.target.value)} />
              <select className="input-control" value={taskStatusFilter} onChange={(e) => setTaskStatusFilter(e.target.value)}>
                <option value="">All Statuses</option>
                <option value="inbox">Inbox</option>
                <option value="next">Next</option>
                <option value="in_progress">In Progress</option>
                <option value="waiting">Waiting</option>
                <option value="completed">Completed</option>
              </select>
              <label style={{ fontSize: 12 }}>
                <input type="checkbox" checked={taskDraftsOnly} onChange={(e) => setTaskDraftsOnly(e.target.checked)} /> AI Drafts
              </label>
              <button type="button" className="btn btn-sm" onClick={() => setTaskViewMode((m) => m === "list" ? "kanban" : "list")}>
                {taskViewMode === "list" ? "Kanban View" : "List View"}
              </button>
              {bulkIds.length > 0 && (
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    try {
                      await tauriApi.prodBulkUpdateTaskStatus(bulkIds, "in_progress");
                      setBulkIds([]);
                      await refreshAll();
                    } catch (err) {
                      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                    }
                  }}
                >
                  Move {bulkIds.length} → In Progress
                </button>
              )}
            </div>

            {taskViewMode === "kanban" ? (
              <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 8 }}>
                {(["inbox", "next", "in_progress", "completed"] as const).map((col) => (
                  <div
                    key={col}
                    onDragOver={(e) => e.preventDefault()}
                    onDrop={async () => {
                      if (!dragTaskId) return;
                      try {
                        await tauriApi.prodSetTaskStatus(dragTaskId, col);
                        setDragTaskId(null);
                        await refreshAll();
                      } catch (err) {
                        setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                      }
                    }}
                    style={{ padding: 8, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(148,163,184,0.18)", minHeight: 220, display: "flex", flexDirection: "column", gap: 6 }}
                  >
                    <strong style={{ fontSize: 12, textTransform: "uppercase", color: "#38bdf8" }}>{col.replace("_", " ")}</strong>
                    {tasks.filter((t) => t.status === col && !t.is_draft).map((t) => (
                      <div
                        key={t.id}
                        draggable
                        onDragStart={() => setDragTaskId(t.id)}
                        style={{ padding: 8, borderRadius: 6, background: "#111827", border: "1px solid rgba(148,163,184,0.2)", fontSize: 12, cursor: "grab" }}
                      >
                        <strong>{t.title}</strong>
                        <div style={{ fontSize: 11, color: "#94a3b8" }}>{t.priority} · {t.estimated_mins}m</div>
                      </div>
                    ))}
                  </div>
                ))}
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                {tasks.map((t) => (
                  <div key={t.id} style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: t.is_overdue ? "1px solid rgba(248,113,113,0.45)" : "1px solid rgba(148,163,184,0.16)", fontSize: 12, display: "flex", flexDirection: "column", gap: 6 }}>
                    <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                      <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                        <input
                          type="checkbox"
                          checked={bulkIds.includes(t.id)}
                          onChange={() => setBulkIds((prev) => prev.includes(t.id) ? prev.filter((x) => x !== t.id) : [...prev, t.id])}
                        />
                        <strong>
                          {t.is_draft && <span style={{ color: "#fbbf24", marginRight: 6 }}>[AI DRAFT]</span>}
                          {t.title}
                        </strong>
                        <span style={{ color: "#94a3b8", fontSize: 11 }}>
                          [{t.priority}] {t.estimated_mins}m est / {t.actual_mins}m logged
                          {t.due_date ? ` · Due ${new Date(t.due_date).toLocaleDateString()}` : ""}
                          {t.is_overdue ? " · OVERDUE" : ""}
                        </span>
                      </div>
                      <div style={{ display: "flex", gap: 6 }}>
                        {t.is_draft && (
                          <button type="button" className="btn btn-primary btn-sm" onClick={async () => { await tauriApi.prodApproveDraftTask(t.id); await refreshAll(); }}>
                            <Check size={12} /> Approve
                          </button>
                        )}
                        <select
                          className="input-control"
                          style={{ fontSize: 11 }}
                          value={t.status}
                          onChange={async (e) => {
                            try {
                              await tauriApi.prodSetTaskStatus(t.id, e.target.value);
                              await refreshAll();
                            } catch (err) {
                              setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                            }
                          }}
                        >
                          <option value="inbox">Inbox</option>
                          <option value="next">Next</option>
                          <option value="in_progress">In Progress</option>
                          <option value="waiting">Waiting</option>
                          <option value="completed">Completed</option>
                          <option value="cancelled">Cancelled</option>
                        </select>
                        {t.linked_note_id && (
                          <button type="button" className="btn btn-sm" onClick={() => onOpenNoteId(t.linked_note_id!)}>Note</button>
                        )}
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          onClick={async () => {
                            if (window.confirm(`Delete task "${t.title}"?`)) {
                              await tauriApi.prodDeleteTask(t.id, false, true);
                              await refreshAll();
                            }
                          }}
                        >
                          <Trash2 size={12} />
                        </button>
                      </div>
                    </div>

                    {/* Subtasks & Dependency row */}
                    <div style={{ display: "flex", flexWrap: "wrap", gap: 8, paddingLeft: 24, alignItems: "center" }}>
                      {t.subtasks.map((st) => (
                        <label key={st.id} style={{ fontSize: 11.5, display: "flex", gap: 4, alignItems: "center" }}>
                          <input type="checkbox" checked={st.is_completed} onChange={async () => { await tauriApi.prodToggleSubtask(st.id); await refreshAll(); }} />
                          <span style={{ textDecoration: st.is_completed ? "line-through" : "none" }}>{st.title}</span>
                        </label>
                      ))}
                      <input
                        className="input-control"
                        style={{ fontSize: 11, padding: "2px 6px", width: 130 }}
                        placeholder="+ Subtask..."
                        value={subtaskText[t.id] ?? ""}
                        onChange={(e) => setSubtaskText((prev) => ({ ...prev, [t.id]: e.target.value }))}
                        onKeyDown={async (e) => {
                          if (e.key === "Enter" && (subtaskText[t.id] ?? "").trim()) {
                            await tauriApi.prodAddSubtask(t.id, subtaskText[t.id].trim());
                            setSubtaskText((prev) => ({ ...prev, [t.id]: "" }));
                            await refreshAll();
                          }
                        }}
                      />
                      <select
                        className="input-control"
                        style={{ fontSize: 11, padding: "2px 6px" }}
                        value={depTarget[t.id] ?? ""}
                        onChange={async (e) => {
                          if (!e.target.value) return;
                          await tauriApi.prodAddTaskDependency(t.id, e.target.value);
                          setDepTarget((prev) => ({ ...prev, [t.id]: "" }));
                          await refreshAll();
                        }}
                      >
                        <option value="">Blocked by ({t.dependency_ids.length})...</option>
                        {tasks.filter((o) => o.id !== t.id).map((o) => <option key={o.id} value={o.id}>{o.title}</option>)}
                      </select>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 3: PROJECT MANAGER */}
      {tab === "projects" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 8 }}>
            <div className="card-title"><FolderKanban size={15} color="#38bdf8" /> Project Manager</div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 120px 160px auto", gap: 6 }}>
              <input className="input-control" placeholder="Project name..." value={pName} onChange={(e) => setPName(e.target.value)} />
              <input className="input-control" placeholder="Objective..." value={pObj} onChange={(e) => setPObj(e.target.value)} />
              <select className="input-control" value={pPrio} onChange={(e) => setPPrio(e.target.value)}>
                <option value="low">Low</option>
                <option value="medium">Medium</option>
                <option value="high">High</option>
                <option value="critical">Critical</option>
              </select>
              <select className="input-control" value={pGoalId} onChange={(e) => setPGoalId(e.target.value)}>
                <option value="">Link Goal...</option>
                {goals.map((g) => <option key={g.id} value={g.id}>{g.title}</option>)}
              </select>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  if (!pName.trim()) return;
                  const det = await tauriApi.prodCreateProject({
                    name: pName.trim(),
                    description: "",
                    objective: pObj.trim(),
                    priority: pPrio,
                    linkedGoalId: pGoalId || null,
                  });
                  setPName("");
                  setPObj("");
                  setSelectedProj(det);
                  await refreshAll();
                }}
              >
                Create Project
              </button>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "320px 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Projects ({projects.length})</div>
              {projects.map((p) => (
                <button
                  key={p.id}
                  type="button"
                  className="recent-row"
                  onClick={async () => {
                    const det = await tauriApi.prodGetProjectDetail(p.id);
                    setSelectedProj(det);
                  }}
                >
                  <span><strong>{p.name}</strong></span>
                  <span style={{ fontSize: 11, color: "#38bdf8" }}>{p.progress_pct}%</span>
                </button>
              ))}
            </div>

            {selectedProj && (
              <div className="card" style={{ gap: 10 }}>
                <div className="card-head">
                  <div>
                    <strong>{selectedProj.project.name}</strong> ({selectedProj.project.progress_pct}% real progress)
                    <div style={{ fontSize: 11.5, color: "#94a3b8" }}>{selectedProj.project.objective}</div>
                  </div>
                  <div style={{ display: "flex", gap: 4 }}>
                    {(["list", "kanban", "timeline", "milestones"] as const).map((v) => (
                      <button key={v} type="button" className={`btn btn-sm ${projView === v ? "btn-primary" : ""}`} onClick={() => setProjView(v)}>
                        {v}
                      </button>
                    ))}
                  </div>
                </div>

                {projView === "milestones" ? (
                  <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                    <div style={{ display: "flex", gap: 6 }}>
                      <input className="input-control" style={{ flex: 1 }} placeholder="Milestone title..." value={msTitle} onChange={(e) => setMsTitle(e.target.value)} />
                      <button type="button" className="btn btn-primary btn-sm" onClick={async () => { if (!msTitle.trim()) return; const d = await tauriApi.prodAddProjectMilestone(selectedProj.project.id, msTitle.trim()); setMsTitle(""); setSelectedProj(d); await refreshAll(); }}>Add</button>
                    </div>
                    {selectedProj.milestones.map((m) => (
                      <label key={m.id} style={{ fontSize: 12, display: "flex", gap: 6, alignItems: "center" }}>
                        <input type="checkbox" checked={m.is_completed} onChange={async () => { const d = await tauriApi.prodToggleProjectMilestone(m.id); setSelectedProj(d); await refreshAll(); }} />
                        <span>{m.title}</span>
                      </label>
                    ))}
                  </div>
                ) : (
                  <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                    <strong style={{ fontSize: 12 }}>Tasks ({selectedProj.tasks.length})</strong>
                    {selectedProj.tasks.map((t) => (
                      <div key={t.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(148,163,184,0.16)" }}>
                        [{t.status}] <strong>{t.title}</strong> {t.due_date ? `· Due ${new Date(t.due_date).toLocaleDateString()}` : ""}
                      </div>
                    ))}
                  </div>
                )}

                <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", gap: 6, alignItems: "center", flexWrap: "wrap" }}>
                  <select className="input-control" value={linkNoteId} onChange={(e) => setLinkNoteId(e.target.value)}>
                    <option value="">Link note to project...</option>
                    {notes.map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                  </select>
                  <button type="button" className="btn btn-sm" onClick={async () => { if (!linkNoteId) return; const d = await tauriApi.prodLinkProjectEntity(selectedProj.project.id, "note", linkNoteId); setSelectedProj(d); }}>
                    <Link2 size={12} /> Link Note
                  </button>
                  {selectedProj.links.map((lk) => (
                    <button key={lk.id} type="button" className="tag-chip" onClick={() => lk.entity_type === "note" && onOpenNoteId(lk.entity_id)}>
                      {lk.entity_type}: {lk.title}
                    </button>
                  ))}
                </div>
              </div>
            )}
          </div>
        </div>
      )}

      {/* TAB 4: GOAL MANAGER */}
      {tab === "goals" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 8 }}>
            <div className="card-title"><Target size={15} color="#38bdf8" /> Goal Management (Requires Explicit Completion Confirmation)</div>
            <div style={{ display: "grid", gridTemplateColumns: "1fr 120px 120px 120px 80px auto", gap: 6 }}>
              <input className="input-control" placeholder="Goal title..." value={gTitle} onChange={(e) => setGTitle(e.target.value)} />
              <select className="input-control" value={gCat} onChange={(e) => setGCat(e.target.value)}>
                <option value="personal">Personal</option>
                <option value="professional">Professional</option>
                <option value="learning">Learning</option>
                <option value="financial">Financial</option>
                <option value="health">Health</option>
                <option value="custom">Custom</option>
              </select>
              <select className="input-control" value={gHoriz} onChange={(e) => setGHoriz(e.target.value)}>
                <option value="long_term">Long-Term</option>
                <option value="quarterly">Quarterly</option>
                <option value="monthly">Monthly</option>
                <option value="weekly">Weekly</option>
                <option value="daily">Daily</option>
              </select>
              <input className="input-control" placeholder="Metric unit" value={gMetric} onChange={(e) => setGMetric(e.target.value)} />
              <input type="number" className="input-control" min={1} value={gTarget} onChange={(e) => setGTarget(Number(e.target.value))} />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  if (!gTitle.trim()) return;
                  await tauriApi.prodCreateGoal({
                    title: gTitle.trim(),
                    description: "",
                    category: gCat,
                    horizon: gHoriz,
                    targetMetric: gMetric,
                    targetValue: gTarget,
                    successCriteria: gCriteria,
                    linkedNoteId: gNoteId || null,
                  });
                  setGTitle("");
                  setGCriteria("");
                  await refreshAll();
                }}
              >
                Create Goal
              </button>
            </div>
            <div style={{ display: "flex", gap: 6 }}>
              <input className="input-control" style={{ flex: 1 }} placeholder="Measurable success criteria..." value={gCriteria} onChange={(e) => setGCriteria(e.target.value)} />
              <select className="input-control" value={gNoteId} onChange={(e) => setGNoteId(e.target.value)}>
                <option value="">Optional linked note...</option>
                {notes.map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
              </select>
            </div>
          </div>

          <div className="grid-cards">
            {goals.map((g) => (
              <div key={g.id} className="card" style={{ gap: 8 }}>
                <div className="card-head">
                  <strong>{g.title}</strong>
                  <span style={{ fontSize: 11, color: g.confirmed_complete ? "#34d399" : "#38bdf8" }}>{g.status.toUpperCase()} ({g.progress_pct}%)</span>
                </div>
                <div style={{ fontSize: 11.5, color: "#94a3b8" }}>{g.category} · {g.horizon} · Target: {g.current_value}/{g.target_value} {g.target_metric}</div>
                {g.success_criteria && <div style={{ fontSize: 12 }}>Criteria: {g.success_criteria}</div>}
                {g.milestones.map((m) => (
                  <label key={m.id} style={{ fontSize: 11.5, display: "flex", gap: 5 }}>
                    <input type="checkbox" checked={m.is_completed} onChange={async () => { await tauriApi.prodToggleGoalMilestone(m.id); await refreshAll(); }} />
                    <span>{m.title}</span>
                  </label>
                ))}
                <div style={{ display: "flex", gap: 6 }}>
                  <input className="input-control" style={{ flex: 1, fontSize: 11 }} placeholder="Add milestone..." value={gmText[g.id] ?? ""} onChange={(e) => setGmText((prev) => ({ ...prev, [g.id]: e.target.value }))} />
                  <button type="button" className="btn btn-sm" onClick={async () => { if (!(gmText[g.id] ?? "").trim()) return; await tauriApi.prodAddGoalMilestone(g.id, gmText[g.id].trim()); setGmText((prev) => ({ ...prev, [g.id]: "" })); await refreshAll(); }}>Add</button>
                </div>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={aiBusy}
                    onClick={async () => {
                      setAiBusy(true);
                      try {
                        const drafts = await tauriApi.prodAiBreakGoalIntoTasks(g.id);
                        await refreshAll();
                        setBanner({ type: "ok", text: `Created ${drafts.length} draft task(s) from goal "${g.title}".` });
                      } catch (err) {
                        setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                      } finally {
                        setAiBusy(false);
                      }
                    }}
                  >
                    <Sparkles size={12} /> Break into Tasks
                  </button>
                  {!g.confirmed_complete && (
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={async () => {
                        if (window.confirm(`Confirm marking goal "${g.title}" completed?`)) {
                          await tauriApi.prodConfirmGoalCompletion(g.id, true);
                          await refreshAll();
                        }
                      }}
                    >
                      Confirm Completed
                    </button>
                  )}
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={async () => {
                      if (window.confirm(`Delete goal "${g.title}"?`)) {
                        await tauriApi.prodDeleteGoal(g.id, true);
                        await refreshAll();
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
      )}

      {/* TABS 5-9: CALENDAR, DAILY PLANNER, HABITS, REMINDERS, FOCUS */}
      {(tab === "calendar" || tab === "planner" || tab === "habits" || tab === "reminders" || tab === "focus") && (
        <ProductivityPanels
          activeSubTab={tab}
          tzOffsetMins={tzOffsetMins}
          tasks={tasks}
          projects={projects}
          goals={goals}
          openFocus={openFocus}
          onRefreshAll={refreshAll}
          setBanner={setBanner}
        />
      )}
    </div>
  );
};
