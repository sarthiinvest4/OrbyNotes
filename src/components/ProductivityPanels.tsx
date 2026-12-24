import React, { useEffect, useState } from "react";
import {
  AlertTriangle,
  Bell,
  CalendarDays,
  Check,
  Clock,
  Flame,
  ListChecks,
  Pause,
  Play,
  Plus,
  Sparkles,
  Square,
  Trash2,
} from "lucide-react";
import {
  tauriApi,
  type CalendarEventRecord,
  type DailyAiPlanSuggestion,
  type DailyPlannerView,
  type FocusSessionRecord,
  type GoalRecord,
  type HabitRecord,
  type ProjectRecord,
  type ReminderRecord,
  type TaskRecord,
} from "../services/tauri";

interface ProductivityPanelsProps {
  activeSubTab: "calendar" | "planner" | "habits" | "reminders" | "focus";
  tzOffsetMins: number;
  tasks: TaskRecord[];
  projects: ProjectRecord[];
  goals: GoalRecord[];
  openFocus: FocusSessionRecord | null;
  onRefreshAll: () => Promise<void>;
  setBanner: (b: { type: "ok" | "err" | "warn"; text: string } | null) => void;
}

export const ProductivityPanels: React.FC<ProductivityPanelsProps> = ({
  activeSubTab,
  tzOffsetMins,
  tasks,
  projects,
  goals,
  openFocus,
  onRefreshAll,
  setBanner,
}) => {
  // ---- CALENDAR ----
  const [calView, setCalView] = useState<"daily" | "weekly" | "monthly" | "agenda">("weekly");
  const [calItems, setCalItems] = useState<CalendarEventRecord[]>([]);
  const [evTitle, setEvTitle] = useState("");
  const [evStartLocal, setEvStartLocal] = useState(() => new Date(Date.now() + 3600000).toISOString().slice(0, 16));
  const [evEndLocal, setEvEndLocal] = useState(() => new Date(Date.now() + 7200000).toISOString().slice(0, 16));
  const [evType, setEvType] = useState("event");
  const [evRecur, setEvRecur] = useState("none");
  const [evAllDay, setEvAllDay] = useState(false);

  // ---- DAILY PLANNER ----
  const [planner, setPlanner] = useState<DailyPlannerView | null>(null);
  const [planPrioritiesText, setPlanPrioritiesText] = useState("");
  const [eodReview, setEodReview] = useState("");
  const [aiPlanDraft, setAiPlanDraft] = useState<DailyAiPlanSuggestion | null>(null);
  const [aiBusy, setAiBusy] = useState(false);

  // ---- HABITS ----
  const [habits, setHabits] = useState<HabitRecord[]>([]);
  const [habTitle, setHabTitle] = useState("");
  const [habKind, setHabKind] = useState("positive");
  const [habFreq, setHabFreq] = useState("daily");
  const [habTarget, setHabTarget] = useState(7);

  // ---- REMINDERS ----
  const [reminders, setReminders] = useState<ReminderRecord[]>([]);
  const [remTitle, setRemTitle] = useState("");
  const [remType, setRemType] = useState("custom");
  const [remAt, setRemAt] = useState(() => new Date(Date.now() + 1800000).toISOString().slice(0, 16));

  // ---- FOCUS TIMER ----
  const [focusTitle, setFocusTitle] = useState("");
  const [focusTaskId, setFocusTaskId] = useState("");
  const [focusProjId, setFocusProjId] = useState("");
  const [focusGoalId, setFocusGoalId] = useState("");
  const [focusNotes, setFocusNotes] = useState("");
  const [focusHistory, setFocusHistory] = useState<FocusSessionRecord[]>([]);

  const loadSubTab = async () => {
    try {
      const now = new Date();
      const daysSpan = calView === "daily" ? 1 : calView === "weekly" ? 7 : 30;
      const startIso = new Date(now.getFullYear(), now.getMonth(), now.getDate()).toISOString();
      const endIso = new Date(now.getTime() + daysSpan * 86400000).toISOString();

      const [cItems, dp, hb, rm, fsList] = await Promise.all([
        tauriApi.prodListCalendarItems(startIso, endIso),
        tauriApi.prodGetDailyPlanner(tzOffsetMins),
        tauriApi.prodListHabits(tzOffsetMins),
        tauriApi.prodListReminders(),
        tauriApi.prodListFocusSessions(20),
      ]);
      setCalItems(cItems);
      setPlanner(dp);
      setPlanPrioritiesText(dp.plan.priorities.join("\n"));
      setEodReview(dp.plan.eod_review);
      setHabits(hb);
      setReminders(rm);
      setFocusHistory(fsList);
    } catch {
      // Initial non-tauri state
    }
  };

  useEffect(() => {
    void loadSubTab();
  }, [activeSubTab, calView]);

  // ==================== CALENDAR VIEW ====================
  if (activeSubTab === "calendar") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><CalendarDays size={15} color="#38bdf8" /> Local Calendar &amp; Conflict Detection</span>
            <div style={{ display: "flex", gap: 6 }}>
              {(["daily", "weekly", "monthly", "agenda"] as const).map((v) => (
                <button key={v} type="button" className={`btn btn-sm ${calView === v ? "btn-primary" : ""}`} onClick={() => setCalView(v)}>
                  {v.toUpperCase()}
                </button>
              ))}
            </div>
          </div>

          <div style={{ display: "grid", gridTemplateColumns: "1fr 140px 180px 180px 120px auto", gap: 6 }}>
            <input className="input-control" placeholder="Event / time block title..." value={evTitle} onChange={(e) => setEvTitle(e.target.value)} />
            <select className="input-control" value={evType} onChange={(e) => setEvType(e.target.value)}>
              <option value="event">Event</option>
              <option value="time_block">Time Block</option>
              <option value="milestone">Milestone</option>
              <option value="study">Study Session</option>
            </select>
            <input type="datetime-local" className="input-control" value={evStartLocal} onChange={(e) => setEvStartLocal(e.target.value)} />
            <input type="datetime-local" className="input-control" value={evEndLocal} onChange={(e) => setEvEndLocal(e.target.value)} />
            <select className="input-control" value={evRecur} onChange={(e) => setEvRecur(e.target.value)}>
              <option value="none">No Repeat</option>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
              <option value="monthly">Monthly</option>
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!evTitle.trim()) return;
                try {
                  await tauriApi.prodCreateCalendarEvent({
                    title: evTitle.trim(),
                    description: "",
                    eventType: evType,
                    startAt: new Date(evStartLocal).toISOString(),
                    endAt: new Date(evEndLocal).toISOString(),
                    isAllDay: evAllDay,
                    recurrenceRule: evRecur === "none" ? null : evRecur,
                    tzOffsetMins,
                  });
                  setEvTitle("");
                  await loadSubTab();
                  await onRefreshAll();
                } catch (err) {
                  setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                }
              }}
            >
              <Plus size={12} /> Add Event
            </button>
          </div>
          <label style={{ fontSize: 12 }}>
            <input type="checkbox" checked={evAllDay} onChange={(e) => setEvAllDay(e.target.checked)} /> All-day event
          </label>
        </div>

        <div className="card" style={{ gap: 8 }}>
          <div className="card-title">Scheduled Items ({calItems.length})</div>
          {calItems.length === 0 ? (
            <div style={{ fontSize: 12, color: "#94a3b8" }}>No events or deadlines in this {calView} range.</div>
          ) : (
            calItems.map((item) => (
              <div
                key={`${item.id}-${item.start_at}`}
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  padding: 8,
                  borderRadius: 8,
                  border: item.has_conflict
                    ? "1px solid rgba(248,113,113,0.55)"
                    : item.item_kind === "task_due"
                    ? "1px solid rgba(251,191,36,0.35)"
                    : "1px solid rgba(148,163,184,0.16)",
                  background: "#0b1120",
                  fontSize: 12,
                }}
              >
                <div>
                  <span style={{ color: item.item_kind === "task_due" ? "#fbbf24" : "#38bdf8", fontWeight: 700, marginRight: 6 }}>
                    [{item.item_kind === "task_due" ? "TASK DUE" : item.event_type.toUpperCase()}]
                  </span>
                  <strong>{item.title}</strong>
                  {item.has_conflict && (
                    <span style={{ color: "#f87171", marginLeft: 8 }}>
                      <AlertTriangle size={12} style={{ verticalAlign: "middle" }} /> Time Conflict
                    </span>
                  )}
                  <div style={{ fontSize: 11, color: "#94a3b8" }}>
                    {new Date(item.start_at).toLocaleString()} → {new Date(item.end_at).toLocaleTimeString()}
                    {item.recurrence_rule ? ` · Repeats ${item.recurrence_rule}` : ""}
                  </div>
                </div>
                {item.item_kind === "event" && (
                  <div style={{ display: "flex", gap: 6 }}>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={async () => {
                        const s = new Date(Date.parse(item.start_at) + 86400000).toISOString();
                        const e = new Date(Date.parse(item.end_at) + 86400000).toISOString();
                        if (window.confirm(`Reschedule "${item.title}" +1 day?`)) {
                          await tauriApi.prodRescheduleCalendarEvent(item.id, s, e);
                          await loadSubTab();
                        }
                      }}
                    >
                      +1 Day
                    </button>
                    <button
                      type="button"
                      className="btn btn-danger btn-sm"
                      onClick={async () => {
                        if (window.confirm(`Delete event "${item.title}"?`)) {
                          await tauriApi.prodDeleteCalendarEvent(item.id, true);
                          await loadSubTab();
                        }
                      }}
                    >
                      <Trash2 size={12} />
                    </button>
                  </div>
                )}
              </div>
            ))
          )}
        </div>
      </div>
    );
  }

  // ==================== DAILY PLANNER ====================
  if (activeSubTab === "planner") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><ListChecks size={15} color="#38bdf8" /> Daily Planner — {planner?.plan_date ?? ""}</span>
            <div style={{ display: "flex", gap: 6 }}>
              <button
                type="button"
                className="btn btn-sm"
                disabled={aiBusy}
                onClick={async () => {
                  setAiBusy(true);
                  try {
                    const sug = await tauriApi.prodAiSuggestDailyPlan(tzOffsetMins);
                    setAiPlanDraft(sug);
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  } finally {
                    setAiBusy(false);
                  }
                }}
              >
                <Sparkles size={12} /> {aiBusy ? "Thinking..." : "AI Suggest Daily Plan"}
              </button>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  if (!planner) return;
                  const prios = planPrioritiesText.split("\n").map((s) => s.trim()).filter(Boolean);
                  await tauriApi.prodSaveDailyPlan({
                    planDate: planner.plan_date,
                    priorities: prios,
                    timeBlocksJson: planner.plan.time_blocks_json,
                    eodReview,
                    isApproved: true,
                  });
                  setBanner({ type: "ok", text: "Saved approved daily plan." });
                }}
              >
                Save Daily Plan
              </button>
            </div>
          </div>

          {aiPlanDraft && (
            <div className="banner-notice banner-warn" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <strong>AI Daily Plan Suggestion (Requires Explicit Approval — Not Auto-Applied)</strong>
              <div style={{ fontSize: 12, whiteSpace: "pre-wrap" }}>{aiPlanDraft.summary_markdown}</div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    setPlanPrioritiesText(aiPlanDraft.suggested_priorities.join("\n"));
                    if (planner) {
                      await tauriApi.prodSaveDailyPlan({
                        planDate: planner.plan_date,
                        priorities: aiPlanDraft.suggested_priorities,
                        timeBlocksJson: planner.plan.time_blocks_json,
                        eodReview,
                        isApproved: true,
                      });
                    }
                    setAiPlanDraft(null);
                    setBanner({ type: "ok", text: "Approved AI priorities into today's plan." });
                  }}
                >
                  Approve &amp; Apply
                </button>
                <button type="button" className="btn btn-sm" onClick={() => setAiPlanDraft(null)}>Dismiss</button>
              </div>
            </div>
          )}

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <strong style={{ fontSize: 12 }}>Today's Priorities (one per line)</strong>
              <textarea className="input-control" style={{ minHeight: 90 }} value={planPrioritiesText} onChange={(e) => setPlanPrioritiesText(e.target.value)} />
            </div>
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <strong style={{ fontSize: 12 }}>End-of-Day Review &amp; Reflections</strong>
              <textarea className="input-control" style={{ minHeight: 90 }} value={eodReview} onChange={(e) => setEodReview(e.target.value)} />
            </div>
          </div>
        </div>

        <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
          <div className="card" style={{ gap: 6 }}>
            <div className="card-title">Today's Tasks ({planner?.today_tasks.length ?? 0}) · Study Cards Due: {planner?.study_revisions_due ?? 0}</div>
            {planner?.today_tasks.map((t) => (
              <div key={t.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(148,163,184,0.16)" }}>
                <strong>[{t.priority}]</strong> {t.title} ({t.estimated_mins}m est)
              </div>
            ))}
          </div>
          <div className="card" style={{ gap: 6 }}>
            <div className="card-head">
              <span className="card-title">Overdue Tasks ({planner?.overdue_tasks.length ?? 0})</span>
              {(planner?.overdue_tasks.length ?? 0) > 0 && (
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const ids = (planner?.overdue_tasks ?? []).map((t) => t.id);
                    if (window.confirm(`Carry forward ${ids.length} overdue task(s) to tomorrow?`)) {
                      await tauriApi.prodCarryForwardTasks(ids, new Date(Date.now() + 86400000).toISOString(), true);
                      await loadSubTab();
                      await onRefreshAll();
                    }
                  }}
                >
                  Carry Forward All
                </button>
              )}
            </div>
            {planner?.overdue_tasks.map((t) => (
              <div key={t.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(248,113,113,0.35)" }}>
                <strong>{t.title}</strong> · Due {t.due_date ? new Date(t.due_date).toLocaleDateString() : ""}
              </div>
            ))}
          </div>
        </div>
      </div>
    );
  }

  // ==================== HABIT TRACKER ====================
  if (activeSubTab === "habits") {
    const todayLocal = new Date(Date.now() + tzOffsetMins * 60000).toISOString().slice(0, 10);
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><Flame size={15} color="#38bdf8" /> Habit Tracker (Supportive &amp; Non-Manipulative)</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 140px 120px 90px auto", gap: 8 }}>
            <input className="input-control" placeholder="Habit name..." value={habTitle} onChange={(e) => setHabTitle(e.target.value)} />
            <select className="input-control" value={habKind} onChange={(e) => setHabKind(e.target.value)}>
              <option value="positive">Positive Build</option>
              <option value="reduction">Reduction Goal</option>
            </select>
            <select className="input-control" value={habFreq} onChange={(e) => setHabFreq(e.target.value)}>
              <option value="daily">Daily</option>
              <option value="weekly">Weekly</option>
              <option value="custom">Custom</option>
            </select>
            <input type="number" className="input-control" min={1} max={21} value={habTarget} onChange={(e) => setHabTarget(Number(e.target.value))} />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!habTitle.trim()) return;
                await tauriApi.prodCreateHabit({
                  title: habTitle.trim(),
                  description: "",
                  habitKind: habKind,
                  frequency: habFreq,
                  targetPerWeek: habTarget,
                });
                setHabTitle("");
                await loadSubTab();
                await onRefreshAll();
              }}
            >
              Add Habit
            </button>
          </div>
        </div>

        <div className="grid-cards">
          {habits.map((h) => {
            const doneToday = h.recent_dates.includes(todayLocal);
            return (
              <div key={h.id} className="card" style={{ gap: 8 }}>
                <div className="card-head">
                  <strong>{h.title}</strong>
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>{h.habit_kind} · {h.status}</span>
                </div>
                <div style={{ fontSize: 12, color: "#cbd5e1" }}>
                  Streak: <strong>{h.current_streak}d</strong> · Last 7d: <strong>{h.logs_last_7_days}/{h.target_per_week}</strong> · 30d Consistency: <strong>{h.completion_rate_30d_pct}%</strong>
                </div>
                {/* 14-day mini heatmap */}
                <div style={{ display: "flex", gap: 3 }}>
                  {Array.from({ length: 14 }).map((_, i) => {
                    const d = new Date(Date.now() + tzOffsetMins * 60000 - (13 - i) * 86400000).toISOString().slice(0, 10);
                    const hit = h.recent_dates.includes(d);
                    return (
                      <div
                        key={d}
                        title={d}
                        style={{
                          width: 12,
                          height: 12,
                          borderRadius: 3,
                          background: hit ? "#34d399" : "rgba(148,163,184,0.18)",
                        }}
                      />
                    );
                  })}
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <button
                    type="button"
                    className={`btn btn-sm ${doneToday ? "" : "btn-primary"}`}
                    onClick={async () => {
                      await tauriApi.prodLogHabit(h.id, todayLocal, 1, "");
                      await loadSubTab();
                    }}
                  >
                    <Check size={12} /> {doneToday ? "Logged Today (+1)" : "Complete Today"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={async () => {
                      await tauriApi.prodSetHabitStatus(h.id, h.status === "paused" ? "active" : "paused");
                      await loadSubTab();
                    }}
                  >
                    {h.status === "paused" ? "Resume" : "Pause"}
                  </button>
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={async () => {
                      if (window.confirm(`Delete habit "${h.title}"?`)) {
                        await tauriApi.prodDeleteHabit(h.id, true);
                        await loadSubTab();
                      }
                    }}
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              </div>
            );
          })}
        </div>
      </div>
    );
  }

  // ==================== REMINDER CENTER ====================
  if (activeSubTab === "reminders") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-title"><Bell size={15} color="#38bdf8" /> Local Reminder Center (Offline &amp; Dedup-Safe)</div>
          <div style={{ display: "grid", gridTemplateColumns: "1fr 140px 200px auto", gap: 8 }}>
            <input className="input-control" placeholder="Reminder text..." value={remTitle} onChange={(e) => setRemTitle(e.target.value)} />
            <select className="input-control" value={remType} onChange={(e) => setRemType(e.target.value)}>
              <option value="custom">Custom</option>
              <option value="task">Task</option>
              <option value="event">Event</option>
              <option value="goal">Goal</option>
              <option value="habit">Habit</option>
              <option value="study">Study</option>
            </select>
            <input type="datetime-local" className="input-control" value={remAt} onChange={(e) => setRemAt(e.target.value)} />
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!remTitle.trim()) return;
                try {
                  await tauriApi.prodCreateReminder({
                    targetType: remType,
                    title: remTitle.trim(),
                    remindAt: new Date(remAt).toISOString(),
                    tzOffsetMins,
                  });
                  setRemTitle("");
                  await loadSubTab();
                } catch (err) {
                  setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                }
              }}
            >
              Schedule
            </button>
          </div>
        </div>

        <div className="card" style={{ gap: 6 }}>
          <div className="card-title">Scheduled Reminders ({reminders.length})</div>
          {reminders.map((r) => (
            <div key={r.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 8, borderRadius: 7, border: "1px solid rgba(148,163,184,0.16)", fontSize: 12 }}>
              <div>
                <strong>[{r.target_type}]</strong> {r.title} ·{" "}
                <span style={{ color: "#94a3b8" }}>{new Date(r.snoozed_until ?? r.remind_at).toLocaleString()} ({r.status})</span>
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.prodSnoozeReminder(r.id, 15); await loadSubTab(); }}>Snooze 15m</button>
                <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.prodDismissReminder(r.id); await loadSubTab(); }}>Dismiss</button>
                <button
                  type="button"
                  className="btn btn-danger btn-sm"
                  onClick={async () => {
                    if (window.confirm(`Delete reminder "${r.title}"?`)) {
                      await tauriApi.prodDeleteReminder(r.id, true);
                      await loadSubTab();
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

  // ==================== FOCUS TIMER & HISTORY ====================
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="card" style={{ gap: 10 }}>
        <div className="card-title"><Clock size={15} color="#38bdf8" /> Focus Session Timer (Logs Tracked Time onto Tasks)</div>
        {!openFocus ? (
          <div style={{ display: "grid", gridTemplateColumns: "1fr 160px 160px 160px auto", gap: 8 }}>
            <input className="input-control" placeholder="Focus session label..." value={focusTitle} onChange={(e) => setFocusTitle(e.target.value)} />
            <select className="input-control" value={focusTaskId} onChange={(e) => setFocusTaskId(e.target.value)}>
              <option value="">Link Task...</option>
              {tasks.filter((t) => t.status !== "completed").map((t) => <option key={t.id} value={t.id}>{t.title}</option>)}
            </select>
            <select className="input-control" value={focusProjId} onChange={(e) => setFocusProjId(e.target.value)}>
              <option value="">Link Project...</option>
              {projects.map((p) => <option key={p.id} value={p.id}>{p.name}</option>)}
            </select>
            <select className="input-control" value={focusGoalId} onChange={(e) => setFocusGoalId(e.target.value)}>
              <option value="">Link Goal...</option>
              {goals.map((g) => <option key={g.id} value={g.id}>{g.title}</option>)}
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                await tauriApi.prodStartFocusSession({
                  title: focusTitle || "Deep Focus",
                  taskId: focusTaskId || null,
                  projectId: focusProjId || null,
                  goalId: focusGoalId || null,
                });
                setFocusTitle("");
                await onRefreshAll();
                await loadSubTab();
              }}
            >
              <Play size={12} /> Start Focus
            </button>
          </div>
        ) : (
          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            <div style={{ fontSize: 13 }}>Active Focus: <strong>{openFocus.title}</strong> ({openFocus.status.toUpperCase()})</div>
            <input className="input-control" placeholder="Session summary notes..." value={focusNotes} onChange={(e) => setFocusNotes(e.target.value)} />
            <div style={{ display: "flex", gap: 8 }}>
              {openFocus.status === "active" ? (
                <button type="button" className="btn btn-sm" onClick={async () => { await tauriApi.prodPauseFocusSession(openFocus.id); await onRefreshAll(); }}>
                  <Pause size={12} /> Pause
                </button>
              ) : (
                <button type="button" className="btn btn-primary btn-sm" onClick={async () => { await tauriApi.prodResumeFocusSession(openFocus.id); await onRefreshAll(); }}>
                  <Play size={12} /> Resume
                </button>
              )}
              <button type="button" className="btn btn-primary btn-sm" onClick={async () => { await tauriApi.prodFinishFocusSession(openFocus.id, focusNotes); setFocusNotes(""); await onRefreshAll(); await loadSubTab(); }}>
                <Square size={12} /> Finish &amp; Log Time
              </button>
            </div>
          </div>
        )}
      </div>

      <div className="card" style={{ gap: 6 }}>
        <div className="card-title">Completed Focus History ({focusHistory.length})</div>
        {focusHistory.map((fs) => (
          <div key={fs.id} style={{ display: "flex", justifyContent: "space-between", fontSize: 12, padding: 7, border: "1px solid rgba(148,163,184,0.16)", borderRadius: 6 }}>
            <span><strong>{fs.title}</strong> [{fs.status}] · Active: <strong>{Math.round((fs.active_seconds / 60) * 10) / 10} min</strong></span>
            <span style={{ color: "#94a3b8", fontSize: 11 }}>{new Date(fs.started_at).toLocaleString()}</span>
          </div>
        ))}
      </div>
    </div>
  );
};
