import React, { useEffect, useState } from "react";
import {
  Bot,
  CalendarClock,
  CheckSquare,
  Cpu,
  Database,
  FileText,
  Landmark,
  Layers,
  Mic,
  Network,
  Plus,
  ScanText,
  SlidersHorizontal,
  WifiOff,
} from "lucide-react";
import { StatusCard } from "../components/StatusCard";
import type {
  FinanceDashboardData,
  KnowledgeExplorerSnapshot,
  NoteRecord,
  OcrStatus,
  OllamaStatus,
  ProductivityDashboardData,
  StudyDashboardData,
  SystemStatus,
  VaultExpiryRecord,
  WhisperStatus,
} from "../services/tauri";
import { isTauriRuntime, tauriApi } from "../services/tauri";
import type { NavSection } from "../components/Sidebar";
import { OrbyLogo } from "../ui/OrbyLogo";
import { DashboardCard, MetricCard, ProgressIndicator } from "../ui/DesignSystem";

interface HomeProps {
  systemStatus: SystemStatus | null;
  ollamaStatus: OllamaStatus | null;
  whisperStatus: WhisperStatus | null;
  ocrStatus: OcrStatus | null;
  notes: NoteRecord[];
  runtimeError: string | null;
  onCreateNote: () => void;
  onOpenNote: (note: NoteRecord) => void;
  onNavigate?: (section: NavSection) => void;
}

export const Home: React.FC<HomeProps> = ({
  systemStatus,
  ollamaStatus,
  whisperStatus,
  ocrStatus,
  notes,
  runtimeError,
  onCreateNote,
  onOpenNote,
  onNavigate,
}) => {
  const [testPrompt, setTestPrompt] = useState("Reply with one sentence: What is OrbyNotes?");
  const [testReply, setTestReply] = useState<string | null>(null);
  const [embedSummary, setEmbedSummary] = useState<string | null>(null);
  const [aiError, setAiError] = useState<string | null>(null);
  const [runningAi, setRunningAi] = useState(false);

  const [prodDash, setProdDash] = useState<ProductivityDashboardData | null>(null);
  const [studyDash, setStudyDash] = useState<StudyDashboardData | null>(null);
  const [finDash, setFinDash] = useState<FinanceDashboardData | null>(null);
  const [pkmSnap, setPkmSnap] = useState<KnowledgeExplorerSnapshot | null>(null);
  const [expiries, setExpiries] = useState<VaultExpiryRecord[]>([]);
  const [showWidgetConfig, setShowWidgetConfig] = useState(false);
  const [visibleWidgets, setVisibleWidgets] = useState({
    overviewMetrics: true,
    focusAndCalendar: true,
    studyAndFinance: true,
    diagnostics: true,
    recentNotes: true,
  });

  useEffect(() => {
    if (!isTauriRuntime()) return;
    const d = new Date();
    const tzOffsetMins = -d.getTimezoneOffset();
    const monthKey = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, "0")}`;
    Promise.all([
      tauriApi.prodGetDashboard(tzOffsetMins).then(setProdDash).catch(() => {}),
      tauriApi.studyGetDashboard(tzOffsetMins).then(setStudyDash).catch(() => {}),
      tauriApi.finGetDashboard(monthKey).then(setFinDash).catch(() => {}),
      tauriApi.kgExploreKnowledge(null, 15).then(setPkmSnap).catch(() => {}),
      tauriApi.vaultListExpiries().then(setExpiries).catch(() => {}),
    ]);
  }, []);

  const handleTestOllama = async () => {
    setRunningAi(true);
    setAiError(null);
    setTestReply(null);
    setEmbedSummary(null);
    try {
      const chatRes = await tauriApi.ollamaChat(testPrompt);
      setTestReply(`[${chatRes.model}] ${chatRes.response}`);
      const embRes = await tauriApi.ollamaEmbed("OrbyNotes offline local-first knowledge base");
      setEmbedSummary(
        `[${embRes.model}] ${embRes.dimensions} dimensions (sample: ${embRes.sample
          .slice(0, 3)
          .map((n) => n.toFixed(4))
          .join(", ")}...)`
      );
    } catch (err) {
      setAiError(err instanceof Error ? err.message : String(err));
    } finally {
      setRunningAi(false);
    }
  };

  const localAiReady = Boolean(
    ollamaStatus?.running && ollamaStatus.llm_available && ollamaStatus.embed_available
  );

  const dueSoonCount = expiries.filter((e) => e.renewal_status === "active" && e.days_remaining <= 30).length;
  const studyMinutesToday = studyDash ? Math.floor(studyDash.study_seconds_today / 60) : 0;

  return (
    <div className="content-scroll">
      {runtimeError && (
        <div className="banner-notice banner-warn" style={{ marginBottom: 16 }}>
          {runtimeError}
        </div>
      )}

      {/* Official Brand & Welcome Banner */}
      <section className="hero-banner">
        <div style={{ display: "flex", gap: 14, alignItems: "center", flexWrap: "wrap" }}>
          <OrbyLogo size={48} />
          <div>
            <h1>Welcome to OrbyNotes</h1>
            <p>
              <strong>Capture • Organize • Learn • Achieve</strong> — Your offline-first personal
              knowledge, study, productivity, finance &amp; encrypted digital vault workspace.
            </p>
          </div>
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center", flexWrap: "wrap" }}>
          <button
            type="button"
            className="btn"
            onClick={() => setShowWidgetConfig((v) => !v)}
            title="Customize dashboard widgets"
          >
            <SlidersHorizontal size={14} /> Customize Widgets
          </button>
          <button type="button" className="btn btn-primary" onClick={onCreateNote}>
            <Plus size={16} />
            Create New Note
          </button>
        </div>
      </section>

      {showWidgetConfig && (
        <div className="status-card" style={{ marginBottom: 16, flexDirection: "row", flexWrap: "wrap", gap: 14 }}>
          {Object.entries(visibleWidgets).map(([key, val]) => (
            <label key={key} style={{ display: "inline-flex", alignItems: "center", gap: 6, fontSize: 12.5 }}>
              <input
                type="checkbox"
                checked={val}
                onChange={(e) =>
                  setVisibleWidgets((prev) => ({ ...prev, [key]: e.target.checked }))
                }
              />
              <span>{key}</span>
            </label>
          ))}
        </div>
      )}

      {/* Quick Live Metrics (Strictly from SQLite; never mocked) */}
      {visibleWidgets.overviewMetrics && (
        <div className="grid-cards">
          <MetricCard
            label="Notes Stored"
            value={systemStatus?.note_count ?? notes.length}
            hint="Indexed locally with SQLite FTS5"
            tone="info"
            icon={<FileText size={15} />}
          />
          <MetricCard
            label="Study Cards Due"
            value={studyDash ? studyDash.due_today_count : "—"}
            hint={studyDash ? `${studyDash.new_cards_count} new • ${studyDash.completed_reviews_today} done today` : "Desktop SQLite ready"}
            tone="ok"
            icon={<Layers size={15} />}
          />
          <MetricCard
            label="Open Tasks & Focus"
            value={prodDash ? prodDash.open_tasks_count : "—"}
            hint={prodDash ? `${prodDash.overdue_tasks_count} overdue • ${prodDash.upcoming_events.length} events` : "Desktop SQLite ready"}
            tone={prodDash && prodDash.overdue_tasks_count > 0 ? "warn" : "info"}
            icon={<CheckSquare size={15} />}
          />
          <MetricCard
            label="Vault Expiries <=30d"
            value={isTauriRuntime() ? dueSoonCount : "—"}
            hint={`${expiries.length} total lifecycle schedules`}
            tone={dueSoonCount > 0 ? "warn" : "ok"}
            icon={<CalendarClock size={15} />}
          />
        </div>
      )}

      {/* Today's Focus + Calendar + Knowledge Preview */}
      {visibleWidgets.focusAndCalendar && (
        <div className="grid-cards">
          <DashboardCard
            title="Today's Focus & Active Projects"
            actions={onNavigate && <button type="button" className="btn btn-sm" onClick={() => onNavigate("productivity")}>Open</button>}
          >
            {prodDash && prodDash.active_projects.length > 0 ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {prodDash.active_projects.slice(0, 4).map((p) => (
                  <div key={p.id} className="ds-list-row" style={{ display: "flex", justifyContent: "space-between", fontSize: 12.5 }}>
                    <span>{p.name}</span>
                    <span className="ds-caption">{p.progress_pct}%</span>
                  </div>
                ))}
              </div>
            ) : (
              <div className="ds-secondary">
                {prodDash
                  ? `${prodDash.open_tasks_count} open tasks • ${prodDash.goals.length} active goals`
                  : "Manage tasks, milestones, goals & habit streaks offline."}
              </div>
            )}
          </DashboardCard>

          <DashboardCard
            title="Today's Calendar & Events"
            actions={onNavigate && <button type="button" className="btn btn-sm" onClick={() => onNavigate("productivity")}>Calendar</button>}
          >
            {prodDash && prodDash.upcoming_events.length > 0 ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {prodDash.upcoming_events.slice(0, 4).map((ev) => (
                  <div key={ev.id} className="ds-list-row" style={{ fontSize: 12.5 }}>
                    <strong>{ev.title}</strong>
                    <div className="ds-caption">{ev.start_at}</div>
                  </div>
                ))}
              </div>
            ) : (
              <div className="ds-secondary">No upcoming calendar events scheduled.</div>
            )}
          </DashboardCard>

          <DashboardCard
            title="Knowledge Graph Preview"
            actions={onNavigate && <button type="button" className="btn btn-sm" onClick={() => onNavigate("knowledge")}>Explore</button>}
          >
            <div style={{ display: "flex", alignItems: "center", gap: 8, marginBottom: 6 }}>
              <Network size={16} />
              <span className="ds-secondary">
                {pkmSnap
                  ? `${pkmSnap.matched_concepts.length} concepts • ${pkmSnap.isolated_notes.length} isolated notes`
                  : "Local knowledge entities, concepts & research sources"}
              </span>
            </div>
            {pkmSnap && pkmSnap.matched_concepts.slice(0, 3).map((c) => (
              <span key={c.id} className="tag-chip" style={{ marginRight: 6 }}>
                {c.name}
              </span>
            ))}
          </DashboardCard>
        </div>
      )}

      {/* Study Progress & Finance Overview */}
      {visibleWidgets.studyAndFinance && (
        <div className="grid-cards">
          <DashboardCard
            title="Study Progress & Spaced Repetition"
            actions={onNavigate && <button type="button" className="btn btn-sm" onClick={() => onNavigate("flashcards")}>Revise</button>}
          >
            {studyDash ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
                <ProgressIndicator
                  value={studyDash.completed_reviews_today}
                  max={Math.max(1, studyDash.completed_reviews_today + studyDash.due_today_count)}
                  label={`Today's Revision: ${studyDash.completed_reviews_today} completed / ${studyDash.due_today_count} due`}
                />
                <div className="ds-caption">
                  Study minutes today: {studyMinutesToday}m • Overdue: {studyDash.overdue_count}
                </div>
              </div>
            ) : (
              <div className="ds-secondary">Launch Tauri desktop session to view live FSRS card metrics.</div>
            )}
          </DashboardCard>

          <DashboardCard
            title="Finance Overview (Current Month)"
            actions={onNavigate && <button type="button" className="btn btn-sm" onClick={() => onNavigate("finance")}>Finance</button>}
          >
            {finDash ? (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                <div style={{ display: "flex", alignItems: "center", gap: 8 }}>
                  <Landmark size={15} />
                  <span className="ds-secondary">
                    Income: <strong>{finDash.currency} {(finDash.total_income_minor / 100).toFixed(2)}</strong> •
                    Expenses: <strong>{finDash.currency} {(finDash.total_expenses_minor / 100).toFixed(2)}</strong>
                  </span>
                </div>
                <div className="ds-caption">
                  Net Worth: {finDash.currency} {(finDash.net_worth_minor / 100).toFixed(2)} • Accounts: {finDash.accounts.length}
                </div>
              </div>
            ) : (
              <div className="ds-secondary">Offline multi-account & budget ledger ready in Personal Finance.</div>
            )}
          </DashboardCard>
        </div>
      )}

      {/* Local Infrastructure Diagnostics */}
      {visibleWidgets.diagnostics && (
        <div className="grid-cards">
          <StatusCard
            title="Offline & SQLite Status"
            icon={<Database size={16} />}
            statusLabel={systemStatus?.sqlite_operational ? "Operational" : "Unavailable"}
            tone={systemStatus?.sqlite_operational ? "ok" : "err"}
          >
            {systemStatus ? (
              <>
                <div>
                  <WifiOff size={12} style={{ verticalAlign: "middle", marginRight: 5 }} />
                  Offline Mode: <strong>{systemStatus.offline_mode ? "Enabled" : "Disabled"}</strong>
                </div>
                <div>Notes stored: {systemStatus.note_count}</div>
                {systemStatus.sqlite_error && (
                  <div style={{ color: "var(--err)", marginTop: 4 }}>{systemStatus.sqlite_error}</div>
                )}
              </>
            ) : (
              <div>Waiting for Rust backend SQLite verification.</div>
            )}
          </StatusCard>

          <StatusCard
            title="Local AI Status"
            icon={<Cpu size={16} />}
            statusLabel={localAiReady ? "Ready" : ollamaStatus?.running ? "Models Missing" : "Offline"}
            tone={localAiReady ? "ok" : "warn"}
          >
            <div>
              LLM ({ollamaStatus?.llm_model ?? "llama3.2:3b"}):{" "}
              <strong>{ollamaStatus?.llm_available ? "Available" : "Missing"}</strong>
            </div>
            <div>
              Embeddings ({ollamaStatus?.embed_model ?? "nomic-embed-text"}):{" "}
              <strong>{ollamaStatus?.embed_available ? "Available" : "Missing"}</strong>
            </div>
          </StatusCard>

          <StatusCard
            title="Ollama Status"
            icon={<Bot size={16} />}
            statusLabel={ollamaStatus?.running ? "Connected" : "Not Running"}
            tone={ollamaStatus?.running ? (localAiReady ? "ok" : "warn") : "err"}
            footer={
              <button
                type="button"
                className="btn"
                onClick={handleTestOllama}
                disabled={runningAi || !ollamaStatus?.running}
                style={{ width: "100%" }}
              >
                {runningAi ? "Testing Ollama..." : "Test Chat & Embedding"}
              </button>
            }
          >
            <div>Endpoint: {ollamaStatus?.endpoint ?? "http://127.0.0.1:11434"}</div>
            {ollamaStatus?.error && (
              <div style={{ color: "var(--warn)", marginTop: 4 }}>{ollamaStatus.error}</div>
            )}
          </StatusCard>

          <StatusCard
            title="Whisper STT & Tesseract OCR"
            icon={<Mic size={16} />}
            statusLabel={whisperStatus?.available || ocrStatus?.available ? "Configured" : "Optional Setup"}
            tone={whisperStatus?.available && ocrStatus?.available ? "ok" : "warn"}
          >
            <div>
              <Mic size={12} style={{ verticalAlign: "middle", marginRight: 4 }} />
              Whisper: {whisperStatus?.available ? "Ready (en + hi)" : "Not detected"}
            </div>
            <div>
              <ScanText size={12} style={{ verticalAlign: "middle", marginRight: 4 }} />
              Tesseract: {ocrStatus?.available ? "Ready (eng + hin)" : "Not detected"}
            </div>
          </StatusCard>
        </div>
      )}

      {(testReply || embedSummary || aiError) && (
        <section className="card" style={{ marginBottom: 24 }}>
          <div className="card-head">
            <div className="card-title">Ollama Verification Output</div>
          </div>
          {aiError && <div className="banner-notice banner-err">{aiError}</div>}
          {testReply && <div className="banner-notice banner-ok">{testReply}</div>}
          {embedSummary && <div className="banner-notice banner-ok">{embedSummary}</div>}
          <div style={{ display: "flex", gap: 8 }}>
            <input
              type="text"
              className="input-control"
              style={{ flex: 1 }}
              value={testPrompt}
              onChange={(e) => setTestPrompt(e.target.value)}
              aria-label="Ollama test prompt"
            />
          </div>
        </section>
      )}

      {visibleWidgets.recentNotes && (
        <section>
          <h2 style={{ fontSize: 15, fontWeight: 600, margin: "0 0 12px" }}>Recent Notes</h2>
          {notes.length === 0 ? (
            <div className="card">
              <div className="card-body">
                No notes loaded yet. Click <strong>Create New Note</strong> to create your first
                local Markdown note.
              </div>
            </div>
          ) : (
            <div className="recent-list">
              {notes.slice(0, 6).map((n) => (
                <button
                  key={n.id}
                  type="button"
                  className="recent-row"
                  onClick={() => onOpenNote(n)}
                >
                  <span style={{ display: "flex", alignItems: "center", gap: 10 }}>
                    <FileText size={15} color="var(--accent)" />
                    <span style={{ fontWeight: 600, fontSize: 13 }}>{n.title}</span>
                  </span>
                  <span className="ds-caption">{n.file_path}</span>
                </button>
              ))}
            </div>
          )}
        </section>
      )}
    </div>
  );
};
