import React, { useCallback, useEffect, useState } from "react";
import {
  AlertTriangle,
  Bot,
  Copy,
  Database,
  ExternalLink,
  FilePlus,
  FileScan,
  FileText,
  Globe,
  Mic,
  Pause,
  Pencil,
  Play,
  Plus,
  RefreshCw,
  RotateCcw,
  Send,
  ShieldCheck,
  Sparkles,
  Square,
  Trash2,
} from "lucide-react";
import {
  isTauriRuntime,
  tauriApi,
  type ChatMessageRecord,
  type ConversationRecord,
  type ExternalKnowledgeImportRecord,
  type ExternalWebResult,
  type FolderRecord,
  type HybridResearchResponse,
  type IndexingStatusSummary,
  type InternetPolicyStatus,
  type KnowledgeSourceItem,
  type NoteRecord,
  type OllamaStatus,
  type RetrievedSourceChunk,
  type TagRecord,
} from "../services/tauri";

interface AskAIProps {
  ollamaStatus: OllamaStatus | null;
  folders: FolderRecord[];
  tags: TagRecord[];
  onRefreshDiagnostics: () => Promise<void>;
  onOpenNoteId: (noteId: string) => void;
  onOpenDocumentId: (docId: string) => void;
  onOpenRecording: (recordingId: string, startMs: number) => void;
  onSaveDraftAsNote: (title: string, content: string) => Promise<NoteRecord>;
}

const SUGGESTED_QUESTIONS = [
  "मेरे Notes में कौन-से विषय बार-बार आए हैं?",
  "Explain this topic from my documents.",
  "मेरे scanned notes का सारांश बनाओ।",
  "मेरी lecture recordings से revision notes बनाओ।",
  "What are the key points from my saved PDFs?",
  "Find related notes about this topic.",
];

function formatMmSs(ms: number | null): string {
  if (ms === null || ms === undefined) return "00:00";
  const secs = Math.max(0, Math.floor(ms / 1000));
  return `${String(Math.floor(secs / 60)).padStart(2, "0")}:${String(secs % 60).padStart(2, "0")}`;
}

export const AskAI: React.FC<AskAIProps> = ({
  ollamaStatus,
  folders,
  tags,
  onRefreshDiagnostics,
  onOpenNoteId,
  onOpenDocumentId,
  onOpenRecording,
  onSaveDraftAsNote,
}) => {
  const [subTab, setSubTab] = useState<"chat" | "tools" | "index">("chat");
  const [conversations, setConversations] = useState<ConversationRecord[]>([]);
  const [activeConvId, setActiveConvId] = useState<string | null>(null);
  const [messages, setMessages] = useState<ChatMessageRecord[]>([]);

  // RAG Controls
  const [question, setQuestion] = useState("");
  const [mode, setMode] = useState<"hybrid" | "semantic" | "keyword">("hybrid");
  const [sourceTypeFilter, setSourceTypeFilter] = useState("");
  const [folderFilter, setFolderFilter] = useState("");
  const [tagFilter, setTagFilter] = useState("");
  const [topK, setTopK] = useState(5);
  const [generating, setGenerating] = useState(false);

  // Knowledge Tools State
  const [sources, setSources] = useState<KnowledgeSourceItem[]>([]);
  const [selectedToolSources, setSelectedToolSources] = useState<string[]>([]);
  const [toolTask, setToolTask] = useState("summarize");
  const [translateTarget, setTranslateTarget] = useState("hi");
  const [toolDraft, setToolDraft] = useState("");
  const [relatedHits, setRelatedHits] = useState<RetrievedSourceChunk[]>([]);
  const [toolBusy, setToolBusy] = useState(false);

  // Index Management State
  const [indexStatus, setIndexStatus] = useState<IndexingStatusSummary | null>(null);
  const [chunkTokens, setChunkTokens] = useState(480);
  const [overlapTokens, setOverlapTokens] = useState(64);
  const [indexingBusy, setIndexingBusy] = useState(false);
  const [confirmRebuild, setConfirmRebuild] = useState(false);

  // Hybrid Knowledge Policy State (Private KB default; internet disabled by default)
  const [internetPolicy, setInternetPolicy] = useState<InternetPolicyStatus | null>(null);
  const [useInternetThisSession, setUseInternetThisSession] = useState(false);
  const [sessionConsentGranted, setSessionConsentGranted] = useState(false);
  const [consentPrompt, setConsentPrompt] = useState<{
    pendingQuestion: string;
    sanitizedQuery: string;
  } | null>(null);
  const [lastHybridResponse, setLastHybridResponse] = useState<HybridResearchResponse | null>(null);
  const [importedExternal, setImportedExternal] = useState<ExternalKnowledgeImportRecord[]>([]);
  const [pendingImportItem, setPendingImportItem] = useState<{
    item: ExternalWebResult;
    queryUsed: string;
  } | null>(null);
  const [confirmDeleteImportId, setConfirmDeleteImportId] = useState<string | null>(null);

  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  const loadChatAndIndexState = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const [convs, idxStat, srcList, policy, extImports] = await Promise.all([
      tauriApi.listConversations(),
      tauriApi.getIndexingStatus(),
      tauriApi.listKnowledgeSources(),
      tauriApi.getInternetPolicy(),
      tauriApi.listImportedExternalKnowledge(),
    ]);
    setConversations(convs);
    setIndexStatus(idxStat);
    setSources(srcList);
    setInternetPolicy(policy);
    setImportedExternal(extImports);
    if (!policy.internet_enabled) {
      setUseInternetThisSession(false);
      setSessionConsentGranted(false);
    }
    if (!activeConvId && convs[0]) {
      setActiveConvId(convs[0].id);
    }
  }, [activeConvId]);

  const loadMessages = useCallback(async (cid: string | null) => {
    if (!cid || !isTauriRuntime()) {
      setMessages([]);
      return;
    }
    const list = await tauriApi.listChatMessages(cid);
    setMessages(list);
  }, []);

  useEffect(() => {
    void loadChatAndIndexState();
  }, [loadChatAndIndexState]);

  useEffect(() => {
    void loadMessages(activeConvId);
  }, [activeConvId, loadMessages]);

  const previewSanitizeQuery = (raw: string): { ok: true; value: string } | { ok: false; error: string } => {
    const single = raw.replace(/[\r\n\t]+/g, " ").replace(/\s+/g, " ").trim();
    if (!single) return { ok: false, error: "Search query cannot be empty." };
    const lower = single.toLowerCase();
    if (lower.includes(":\\") || lower.includes("/users/") || lower.includes("untrusted_source")) {
      return {
        ok: false,
        error: "Query blocked by privacy filter: potential local filesystem path or private document marker.",
      };
    }
    if (single.length > 220) {
      return {
        ok: false,
        error: "External search queries are restricted to 220 characters to prevent private content leakage.",
      };
    }
    return { ok: true, value: single };
  };

  const handleToggleInternetPolicy = async (enabled: boolean) => {
    setBanner(null);
    try {
      const updated = await tauriApi.setInternetPolicy(enabled);
      setInternetPolicy(updated);
      if (!updated.internet_enabled) {
        setUseInternetThisSession(false);
        setSessionConsentGranted(false);
        setConsentPrompt(null);
      }
      setBanner({
        type: updated.internet_enabled ? "warn" : "ok",
        text: updated.internet_enabled
          ? "Optional Internet Research enabled in settings. Per-session consent is still required before every external query."
          : "Internet access disabled. OrbyNotes is running strictly on your Private Knowledge Base.",
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleSubmitQuestion = async (qOverride?: string, consentConfirmed = false) => {
    const qText = (qOverride ?? question).trim();
    if (!qText || generating) return;
    setBanner(null);

    const internetRequested = Boolean(internetPolicy?.internet_enabled && useInternetThisSession);
    if (internetRequested && !sessionConsentGranted && !consentConfirmed) {
      const sanitized = previewSanitizeQuery(qText);
      if (!sanitized.ok) {
        setBanner({ type: "err", text: sanitized.error });
        return;
      }
      setConsentPrompt({ pendingQuestion: qText, sanitizedQuery: sanitized.value });
      return;
    }

    setGenerating(true);
    if (!qOverride) setQuestion("");

    try {
      if (internetRequested) {
        const hybridResp = await tauriApi.runHybridResearch({
          conversationId: activeConvId,
          question: qText,
          useInternet: true,
          sessionConsentGranted: sessionConsentGranted || consentConfirmed,
          mode,
          sourceType: sourceTypeFilter || null,
          folder: folderFilter || null,
          tag: tagFilter || null,
          topK,
        });
        setLastHybridResponse(hybridResp);
        if (hybridResp.warning) {
          setBanner({ type: "warn", text: hybridResp.warning });
        }
        await loadChatAndIndexState();
        if (activeConvId) {
          await loadMessages(activeConvId);
        }
      } else {
        setLastHybridResponse(null);
        const resp = await tauriApi.askKnowledgeBase({
          conversationId: activeConvId,
          question: qText,
          mode,
          sourceType: sourceTypeFilter || null,
          folder: folderFilter || null,
          tag: tagFilter || null,
          topK,
        });
        setActiveConvId(resp.conversation_id);
        if (resp.warning) {
          setBanner({ type: "warn", text: resp.warning });
        }
        await loadChatAndIndexState();
        await loadMessages(resp.conversation_id);
      }
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setGenerating(false);
    }
  };

  const handleRetryLast = async () => {
    const lastUser = [...messages].reverse().find((m) => m.role === "user");
    if (lastUser) {
      await handleSubmitQuestion(lastUser.content);
    }
  };

  const handleOpenCitation = (c: RetrievedSourceChunk) => {
    if (c.source_type === "note") {
      onOpenNoteId(c.source_id);
    } else if (c.source_type === "pdf" || c.source_type === "ocr") {
      onOpenDocumentId(c.source_id);
    } else if (c.source_type === "voice") {
      onOpenRecording(c.source_id, c.start_ms ?? 0);
    }
  };

  const handleRunIndex = async (targetSourceId?: string, retryFailedOnly = false) => {
    setIndexingBusy(true);
    setBanner(null);
    try {
      const rep = await tauriApi.indexKnowledgeBase({
        targetSourceId: targetSourceId ?? null,
        retryFailedOnly,
        chunkSizeTokens: chunkTokens,
        chunkOverlapTokens: overlapTokens,
      });
      await loadChatAndIndexState();
      setBanner({
        type: rep.failed_sources > 0 ? "warn" : "ok",
        text: `Indexed ${rep.processed_sources} source(s), skipped ${rep.skipped_unchanged} unchanged, created ${rep.chunks_created} chunks & ${rep.embeddings_created} embeddings${
          rep.detected_dimensions ? ` (${rep.detected_dimensions} dims)` : ""
        }.${rep.warning ? ` Note: ${rep.warning}` : ""}`,
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setIndexingBusy(false);
    }
  };

  const handleRunKnowledgeTool = async () => {
    if (selectedToolSources.length === 0) {
      setBanner({ type: "warn", text: "Select one or more indexed sources first." });
      return;
    }
    setToolBusy(true);
    setBanner(null);
    setRelatedHits([]);
    setToolDraft("");
    try {
      if (toolTask === "related") {
        const rel = await tauriApi.getRelatedContent(selectedToolSources[0], 6);
        setRelatedHits(rel);
      } else {
        const draft = await tauriApi.runKnowledgeTool({
          task: toolTask,
          sourceIds: selectedToolSources,
          targetLanguage: toolTask === "translate" ? translateTarget : null,
        });
        setToolDraft(draft);
      }
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setToolBusy(false);
    }
  };

  const aiReady = Boolean(
    ollamaStatus?.running && ollamaStatus.llm_available && ollamaStatus.embed_available
  );

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Header & Sub-Navigation */}
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <div className="card-title">
            <Bot size={17} color="#38bdf8" />
            <span>Ask AI — Local RAG Knowledge Assistant (Phase 4)</span>
          </div>
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className={`btn btn-sm ${subTab === "chat" ? "btn-primary" : ""}`}
              onClick={() => setSubTab("chat")}
            >
              <Bot size={13} /> Ask AI Chat
            </button>
            <button
              type="button"
              className={`btn btn-sm ${subTab === "tools" ? "btn-primary" : ""}`}
              onClick={() => setSubTab("tools")}
            >
              <Sparkles size={13} /> Knowledge Tools
            </button>
            <button
              type="button"
              className={`btn btn-sm ${subTab === "index" ? "btn-primary" : ""}`}
              onClick={() => setSubTab("index")}
            >
              <Database size={13} /> Index Management ({indexStatus?.total_chunks ?? 0})
            </button>
            <button type="button" className="btn btn-sm" onClick={() => void onRefreshDiagnostics()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 14, fontSize: 12, color: "#94a3b8", alignItems: "center", justifyContent: "space-between" }}>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 14 }}>
            <span>
              Ollama:{" "}
              <strong style={{ color: aiReady ? "#34d399" : "#fbbf24" }}>
                {aiReady
                  ? `Ready (${ollamaStatus?.llm_model} + ${ollamaStatus?.embed_model})`
                  : ollamaStatus?.running
                  ? "Running (check required models)"
                  : "Offline"}
              </strong>
            </span>
            <span>
              Indexed Chunks: <strong>{indexStatus?.total_chunks ?? 0}</strong> · Embeddings:{" "}
              <strong>{indexStatus?.total_embeddings ?? 0}</strong>
              {indexStatus?.embedding_dimensions ? ` (${indexStatus.embedding_dimensions}d)` : ""}
            </span>
            <span>
              Default Source:{" "}
              <strong style={{ color: "#38bdf8" }}>
                <ShieldCheck size={12} style={{ verticalAlign: "middle", marginRight: 3 }} />
                Private Knowledge Base
              </strong>
            </span>
          </div>

          <div style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center" }}>
            <button
              type="button"
              className={`btn btn-sm ${internetPolicy?.internet_enabled ? "" : "btn-primary"}`}
              onClick={() => void handleToggleInternetPolicy(!internetPolicy?.internet_enabled)}
              title="Internet search is disabled by default for maximum privacy"
            >
              <Globe size={12} />
              Internet Policy: {internetPolicy?.internet_enabled ? "Enabled (Opt-In)" : "Disabled (Default)"}
            </button>
            {internetPolicy?.internet_enabled && (
              <label style={{ display: "flex", alignItems: "center", gap: 5, fontSize: 11.5, color: "#cbd5e1", cursor: "pointer" }}>
                <input
                  type="checkbox"
                  checked={useInternetThisSession}
                  onChange={(e) => {
                    const checked = e.target.checked;
                    setUseInternetThisSession(checked);
                    if (!checked) {
                      setSessionConsentGranted(false);
                      setConsentPrompt(null);
                    }
                  }}
                />
                Include Web Results in Query
              </label>
            )}
            {sessionConsentGranted && (
              <button
                type="button"
                className="btn btn-danger btn-sm"
                onClick={() => {
                  setSessionConsentGranted(false);
                  setUseInternetThisSession(false);
                  setConsentPrompt(null);
                  setBanner({ type: "ok", text: "Session web consent revoked. Returned to offline Private KB mode." });
                }}
              >
                Revoke Web Consent
              </button>
            )}
          </div>
        </div>

        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* TAB 1: ASK AI CHAT */}
      {subTab === "chat" && (
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "240px 1fr",
            gap: 14,
            minHeight: 520,
          }}
        >
          {/* Conversations & Retrieval Filters */}
          <aside className="card" style={{ padding: 10, gap: 10 }}>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              style={{ justifyContent: "center" }}
              onClick={async () => {
                const c = await tauriApi.createConversation();
                setActiveConvId(c.id);
                await loadChatAndIndexState();
              }}
            >
              <Plus size={14} /> New Conversation
            </button>

            <div style={{ display: "flex", flexDirection: "column", gap: 5, maxHeight: 220, overflowY: "auto" }}>
              {conversations.map((c) => (
                <div
                  key={c.id}
                  style={{
                    display: "flex",
                    alignItems: "center",
                    gap: 4,
                    padding: "5px 7px",
                    borderRadius: 7,
                    border:
                      activeConvId === c.id
                        ? "1px solid #38bdf8"
                        : "1px solid rgba(148,163,184,0.16)",
                    background: activeConvId === c.id ? "rgba(56,189,248,0.1)" : "#0b1120",
                  }}
                >
                  <button
                    type="button"
                    style={{
                      flex: 1,
                      background: "transparent",
                      border: "none",
                      color: "#f1f5f9",
                      textAlign: "left",
                      fontSize: 12,
                      cursor: "pointer",
                      overflow: "hidden",
                      textOverflow: "ellipsis",
                      whiteSpace: "nowrap",
                    }}
                    onClick={() => setActiveConvId(c.id)}
                  >
                    {c.title}
                  </button>
                  <button
                    type="button"
                    className="tool-btn"
                    title="Rename conversation"
                    onClick={async () => {
                      const next = window.prompt("Rename conversation:", c.title);
                      if (next && next.trim()) {
                        await tauriApi.renameConversation(c.id, next.trim());
                        await loadChatAndIndexState();
                      }
                    }}
                  >
                    <Pencil size={11} />
                  </button>
                  <button
                    type="button"
                    className="tool-btn"
                    title="Delete conversation"
                    onClick={async () => {
                      if (window.confirm(`Delete conversation "${c.title}"?`)) {
                        await tauriApi.deleteConversation(c.id, true);
                        if (activeConvId === c.id) setActiveConvId(null);
                        await loadChatAndIndexState();
                      }
                    }}
                  >
                    <Trash2 size={11} color="#f87171" />
                  </button>
                </div>
              ))}
            </div>

            <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 10, display: "flex", flexDirection: "column", gap: 6, fontSize: 12 }}>
              <strong>Retrieval Settings</strong>
              <select
                className="input-control"
                value={mode}
                onChange={(e) => setMode(e.target.value as "hybrid" | "semantic" | "keyword")}
                aria-label="Search mode"
              >
                <option value="hybrid">Hybrid (Semantic + FTS5)</option>
                <option value="semantic">Semantic Vector Only</option>
                <option value="keyword">FTS5 Keyword Only</option>
              </select>
              <select
                className="input-control"
                value={sourceTypeFilter}
                onChange={(e) => setSourceTypeFilter(e.target.value)}
                aria-label="Source type filter"
              >
                <option value="">All Sources</option>
                <option value="note">Markdown Notes</option>
                <option value="pdf">PDF Documents</option>
                <option value="ocr">OCR Scans</option>
                <option value="voice">Voice Transcripts</option>
              </select>
              <select
                className="input-control"
                value={folderFilter}
                onChange={(e) => setFolderFilter(e.target.value)}
                aria-label="Folder filter"
              >
                <option value="">All Folders</option>
                {folders.map((f) => (
                  <option key={f.id} value={f.name}>
                    {f.name}
                  </option>
                ))}
              </select>
              <select
                className="input-control"
                value={tagFilter}
                onChange={(e) => setTagFilter(e.target.value)}
                aria-label="Tag filter"
              >
                <option value="">All Tags</option>
                {tags.map((t) => (
                  <option key={t.id} value={t.name}>
                    #{t.name}
                  </option>
                ))}
              </select>
              <label style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
                Top-K Sources
                <select
                  className="input-control"
                  value={topK}
                  onChange={(e) => setTopK(Number(e.target.value))}
                >
                  <option value={3}>3</option>
                  <option value={5}>5</option>
                  <option value={8}>8</option>
                </select>
              </label>
            </div>
          </aside>

          {/* Main Chat Thread & Citations */}
          <section className="card" style={{ gap: 10 }}>
            <div className="card-head">
              <strong style={{ fontSize: 13 }}>Grounded Knowledge Chat</strong>
              {activeConvId && (
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (window.confirm("Clear all messages in this conversation?")) {
                      await tauriApi.clearConversationMessages(activeConvId);
                      setMessages([]);
                    }
                  }}
                >
                  Clear Chat
                </button>
              )}
            </div>

            {messages.length === 0 && (
              <div style={{ display: "flex", flexDirection: "column", gap: 8, padding: "8px 0" }}>
                <div style={{ fontSize: 12, color: "#94a3b8" }}>
                  Suggested questions (click to query your local knowledge base):
                </div>
                <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                  {SUGGESTED_QUESTIONS.map((sq) => (
                    <button
                      key={sq}
                      type="button"
                      className="btn btn-sm"
                      onClick={() => void handleSubmitQuestion(sq)}
                    >
                      {sq}
                    </button>
                  ))}
                </div>
              </div>
            )}

            {/* Explicit Per-Session Consent Dialog */}
            {consentPrompt && (
              <div
                className="banner-notice banner-warn"
                style={{ display: "flex", flexDirection: "column", gap: 8, padding: 12 }}
              >
                <div style={{ fontWeight: 700, fontSize: 12.5, display: "flex", alignItems: "center", gap: 6 }}>
                  <Globe size={14} /> Explicit User Consent Required Before External Search
                </div>
                <div style={{ fontSize: 12, lineHeight: 1.5 }}>
                  OrbyNotes will <strong>NEVER</strong> upload private notes, PDFs, OCR text, or transcripts. Only the
                  sanitized query string below will be sent externally (Wikipedia / DuckDuckGo Instant Answer):
                </div>
                <code
                  style={{
                    background: "rgba(15,23,42,0.8)",
                    padding: "6px 9px",
                    borderRadius: 6,
                    fontSize: 12,
                    color: "#f8fafc",
                    border: "1px solid rgba(148,163,184,0.22)",
                  }}
                >
                  {consentPrompt.sanitizedQuery}
                </code>
                <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                  <button
                    type="button"
                    className="btn btn-primary btn-sm"
                    onClick={() => {
                      const pendingQ = consentPrompt.pendingQuestion;
                      setConsentPrompt(null);
                      setSessionConsentGranted(true);
                      void handleSubmitQuestion(pendingQ, true);
                    }}
                  >
                    Grant Consent for This Session &amp; Search
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => {
                      const pendingQ = consentPrompt.pendingQuestion;
                      setConsentPrompt(null);
                      setUseInternetThisSession(false);
                      setSessionConsentGranted(false);
                      void handleSubmitQuestion(pendingQ, false);
                    }}
                  >
                    Keep Offline (Private KB Only)
                  </button>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setConsentPrompt(null)}
                  >
                    Cancel
                  </button>
                </div>
              </div>
            )}

            {/* Distinct Hybrid Results View (Private vs Unverified External vs Combined) */}
            {lastHybridResponse && (
              <div
                style={{
                  display: "flex",
                  flexDirection: "column",
                  gap: 10,
                  padding: 12,
                  borderRadius: 10,
                  background: "rgba(15,23,42,0.85)",
                  border: "1px solid rgba(56,189,248,0.28)",
                }}
              >
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 12 }}>
                  <strong style={{ color: "#38bdf8" }}>
                    Hybrid Research Breakdown · Outbound Query:{" "}
                    <code>{lastHybridResponse.sanitized_outbound_query}</code>
                  </strong>
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setLastHybridResponse(null)}
                  >
                    Dismiss Panel
                  </button>
                </div>

                {/* 1. Private Knowledge Results */}
                <div style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(52,211,153,0.28)" }}>
                  <div style={{ fontSize: 11.5, fontWeight: 700, color: "#34d399", marginBottom: 4 }}>
                    1. Private Knowledge Results (Default · Offline Local Vault)
                  </div>
                  <div style={{ fontSize: 12.5, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>
                    {lastHybridResponse.private_answer}
                  </div>
                </div>

                {/* 2. External Internet Results */}
                <div style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(251,191,36,0.3)" }}>
                  <div style={{ fontSize: 11.5, fontWeight: 700, color: "#fbbf24", marginBottom: 6 }}>
                    2. External Internet Results (Unverified · Not Added to Private KB Automatically)
                  </div>
                  {lastHybridResponse.external_summary && (
                    <div style={{ fontSize: 12.5, lineHeight: 1.6, whiteSpace: "pre-wrap", marginBottom: 8 }}>
                      {lastHybridResponse.external_summary}
                    </div>
                  )}
                  {lastHybridResponse.external_results.length === 0 ? (
                    <div style={{ fontSize: 12, color: "#94a3b8" }}>No external results returned.</div>
                  ) : (
                    <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                      {lastHybridResponse.external_results.map((ext) => (
                        <div
                          key={`${ext.citation_key}-${ext.url}`}
                          style={{
                            padding: 8,
                            borderRadius: 7,
                            border: "1px solid rgba(148,163,184,0.18)",
                            background: "rgba(2,6,23,0.65)",
                            display: "flex",
                            flexDirection: "column",
                            gap: 4,
                            fontSize: 12,
                          }}
                        >
                          <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                            <span style={{ fontWeight: 600 }}>
                              [{ext.citation_key}] {ext.title}{" "}
                              <span style={{ color: "#fbbf24", fontSize: 11 }}>(Unverified)</span>
                            </span>
                            <button
                              type="button"
                              className="btn btn-sm"
                              onClick={() =>
                                setPendingImportItem({
                                  item: ext,
                                  queryUsed: lastHybridResponse.sanitized_outbound_query,
                                })
                              }
                            >
                              <FilePlus size={12} /> Import as Note
                            </button>
                          </div>
                          <div style={{ fontSize: 11, color: "#94a3b8", display: "flex", flexWrap: "wrap", gap: 10 }}>
                            <span>Publisher: <strong>{ext.publisher_domain}</strong></span>
                            <span>Published: {ext.published_at || "Not provided"}</span>
                            <span>Accessed: {new Date(ext.accessed_at).toLocaleString()}</span>
                            <a
                              href={ext.url}
                              target="_blank"
                              rel="noreferrer"
                              style={{ color: "#38bdf8", display: "inline-flex", alignItems: "center", gap: 3 }}
                            >
                              {ext.url} <ExternalLink size={11} />
                            </a>
                          </div>
                          <div style={{ fontSize: 11.5, color: "#cbd5e1" }}>{ext.snippet}</div>
                        </div>
                      ))}
                    </div>
                  )}

                  {pendingImportItem && (
                    <div className="banner-notice banner-warn" style={{ marginTop: 8, display: "flex", justifyContent: "space-between", alignItems: "center", gap: 8 }}>
                      <span style={{ fontSize: 12 }}>
                        Confirm importing <strong>{pendingImportItem.item.title}</strong> ({pendingImportItem.item.publisher_domain}) as a new provenance-tagged note? Existing notes will NOT be overwritten.
                      </span>
                      <div style={{ display: "flex", gap: 6 }}>
                        <button type="button" className="btn btn-sm" onClick={() => setPendingImportItem(null)}>
                          Cancel
                        </button>
                        <button
                          type="button"
                          className="btn btn-primary btn-sm"
                          onClick={async () => {
                            try {
                              const [note] = await tauriApi.importExternalSourceAsNote(
                                pendingImportItem.item,
                                pendingImportItem.queryUsed,
                                true
                              );
                              setPendingImportItem(null);
                              await loadChatAndIndexState();
                              setBanner({
                                type: "ok",
                                text: `Imported external source as new note "${note.title}" with provenance metadata.`,
                              });
                            } catch (err) {
                              setBanner({
                                type: "err",
                                text: err instanceof Error ? err.message : String(err),
                              });
                            }
                          }}
                        >
                          Confirm Import
                        </button>
                      </div>
                    </div>
                  )}
                </div>

                {/* 3. Combined Results */}
                <div style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(56,189,248,0.28)" }}>
                  <div style={{ fontSize: 11.5, fontWeight: 700, color: "#38bdf8", marginBottom: 4 }}>
                    3. Combined Results (Private Evidence + Unverified External Context)
                  </div>
                  <div style={{ fontSize: 12.5, lineHeight: 1.6, whiteSpace: "pre-wrap" }}>
                    {lastHybridResponse.combined_answer}
                  </div>
                </div>
              </div>
            )}

            <div style={{ flex: 1, overflowY: "auto", display: "flex", flexDirection: "column", gap: 10, maxHeight: 370 }}>
              {messages.map((m) => (
                <div
                  key={m.id}
                  style={{
                    padding: 12,
                    borderRadius: 10,
                    background: m.role === "user" ? "rgba(56,189,248,0.1)" : "#0b1120",
                    border: "1px solid rgba(148,163,184,0.16)",
                  }}
                >
                  <div style={{ display: "flex", justifyContent: "space-between", fontSize: 11, color: "#94a3b8", marginBottom: 4 }}>
                    <strong>{m.role === "user" ? "You" : "OrbyNotes AI"}</strong>
                    {m.role === "assistant" && (
                      <div style={{ display: "flex", gap: 6 }}>
                        <button
                          type="button"
                          className="tool-btn"
                          onClick={() => void navigator.clipboard.writeText(m.content)}
                          title="Copy answer"
                        >
                          <Copy size={12} />
                        </button>
                        <button
                          type="button"
                          className="tool-btn"
                          onClick={() => void handleRetryLast()}
                          title="Retry"
                        >
                          <RotateCcw size={12} />
                        </button>
                      </div>
                    )}
                  </div>
                  <div style={{ fontSize: 13, lineHeight: 1.65, whiteSpace: "pre-wrap" }}>
                    {m.content}
                  </div>

                  {m.citations.length > 0 && (
                    <div style={{ marginTop: 10, paddingTop: 8, borderTop: "1px solid rgba(148,163,184,0.14)", display: "flex", flexDirection: "column", gap: 6 }}>
                      <div style={{ fontSize: 11, fontWeight: 700, color: "#38bdf8" }}>
                        Verified Sources ({m.citations.length})
                      </div>
                      {m.citations.map((cit) => (
                        <button
                          key={`${cit.citation_key}-${cit.chunk_id}`}
                          type="button"
                          className="recent-row"
                          style={{ padding: "7px 10px", flexDirection: "column", alignItems: "flex-start", gap: 3 }}
                          onClick={() => handleOpenCitation(cit)}
                        >
                          <div style={{ width: "100%", display: "flex", justifyContent: "space-between", fontSize: 12 }}>
                            <span style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                              {cit.source_type === "note" ? (
                                <FileText size={13} color="#38bdf8" />
                              ) : cit.source_type === "voice" ? (
                                <Mic size={13} color="#38bdf8" />
                              ) : (
                                <FileScan size={13} color="#38bdf8" />
                              )}
                              [{cit.citation_key}] {cit.title}
                            </span>
                            <span style={{ fontSize: 11, color: "#94a3b8" }}>
                              {cit.page_number ? `Page ${cit.page_number}` : ""}
                              {cit.start_ms !== null
                                ? `${formatMmSs(cit.start_ms)}-${formatMmSs(cit.end_ms)}`
                                : ""}
                              {cit.is_stale && (
                                <span style={{ color: "#fbbf24", marginLeft: 6 }}>
                                  <AlertTriangle size={11} style={{ verticalAlign: "middle" }} /> Stale
                                </span>
                              )}
                            </span>
                          </div>
                          <div style={{ fontSize: 11.5, color: "#94a3b8" }}>{cit.excerpt}</div>
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              ))}
            </div>

            <form
              onSubmit={(e) => {
                e.preventDefault();
                void handleSubmitQuestion();
              }}
              style={{ display: "flex", gap: 8 }}
            >
              <input
                type="text"
                className="input-control"
                style={{ flex: 1, padding: "9px 12px" }}
                value={question}
                onChange={(e) => setQuestion(e.target.value)}
                placeholder="Ask a question in Hindi or English grounded in your notes, PDFs, OCR, and recordings..."
              />
              {generating ? (
                <button
                  type="button"
                  className="btn btn-danger"
                  onClick={() => void tauriApi.cancelRagGeneration()}
                >
                  <Square size={14} /> Stop
                </button>
              ) : (
                <button type="submit" className="btn btn-primary">
                  <Send size={14} /> Ask
                </button>
              )}
            </form>
          </section>
        </div>
      )}

      {/* TAB 2: AI KNOWLEDGE TOOLS */}
      {subTab === "tools" && (
        <div className="card" style={{ gap: 12 }}>
          <div className="card-head">
            <strong style={{ fontSize: 13 }}>AI Knowledge Tools (Outputs Saved Only as Explicit Drafts)</strong>
            <div style={{ display: "flex", gap: 6 }}>
              <select className="input-control" value={toolTask} onChange={(e) => setToolTask(e.target.value)}>
                <option value="summarize">Summarize Source</option>
                <option value="explain">Explain Concepts</option>
                <option value="compare">Compare Selected Sources</option>
                <option value="extract">Extract Key Points, Dates &amp; Actions</option>
                <option value="related">Find Related Content</option>
                <option value="translate">Translate (EN ↔ HI)</option>
              </select>
              {toolTask === "translate" && (
                <select className="input-control" value={translateTarget} onChange={(e) => setTranslateTarget(e.target.value)}>
                  <option value="hi">To Hindi</option>
                  <option value="en">To English</option>
                </select>
              )}
              <button type="button" className="btn btn-primary btn-sm" disabled={toolBusy} onClick={() => void handleRunKnowledgeTool()}>
                <Play size={13} /> {toolBusy ? "Running..." : "Run Tool"}
              </button>
            </div>
          </div>

          <div style={{ maxHeight: 160, overflowY: "auto", display: "grid", gridTemplateColumns: "repeat(auto-fit, minmax(240px, 1fr))", gap: 6 }}>
            {sources.map((s) => (
              <label
                key={s.id}
                style={{
                  display: "flex",
                  alignItems: "center",
                  gap: 7,
                  padding: "6px 9px",
                  borderRadius: 7,
                  border: "1px solid rgba(148,163,184,0.16)",
                  fontSize: 12,
                  cursor: "pointer",
                }}
              >
                <input
                  type="checkbox"
                  checked={selectedToolSources.includes(s.source_id)}
                  onChange={() =>
                    setSelectedToolSources((prev) =>
                      prev.includes(s.source_id)
                        ? prev.filter((x) => x !== s.source_id)
                        : [...prev, s.source_id]
                    )
                  }
                />
                <span style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                  [{s.source_type.toUpperCase()}] {s.title}
                </span>
              </label>
            ))}
          </div>

          {toolDraft && (
            <>
              <textarea
                className="markdown-textarea"
                style={{ minHeight: 220, border: "1px solid rgba(148,163,184,0.18)", borderRadius: 8 }}
                value={toolDraft}
                onChange={(e) => setToolDraft(e.target.value)}
              />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                style={{ alignSelf: "flex-start" }}
                onClick={async () => {
                  const note = await onSaveDraftAsNote(
                    `AI ${toolTask} Draft`,
                    toolDraft
                  );
                  setBanner({ type: "ok", text: `Saved draft as note "${note.title}".` });
                }}
              >
                <FilePlus size={13} /> Save Draft as New Note
              </button>
            </>
          )}

          {relatedHits.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              {relatedHits.map((r) => (
                <button
                  key={r.chunk_id}
                  type="button"
                  className="recent-row"
                  onClick={() => handleOpenCitation(r)}
                >
                  <span>
                    <strong>[{r.source_type.toUpperCase()}]</strong> {r.title}
                  </span>
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>{r.match_mode}</span>
                </button>
              ))}
            </div>
          )}
        </div>
      )}

      {/* TAB 3: KNOWLEDGE INDEX MANAGEMENT */}
      {subTab === "index" && (
        <div className="card" style={{ gap: 14 }}>
          <div className="grid-cards" style={{ marginBottom: 0 }}>
            <div className="card">
              <div className="card-title">Indexed Sources</div>
              <div className="card-body">
                <div>Notes: {indexStatus?.total_indexed_notes ?? 0}</div>
                <div>Documents (PDF/OCR): {indexStatus?.total_indexed_documents ?? 0}</div>
                <div>Recordings: {indexStatus?.total_indexed_recordings ?? 0}</div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Chunks &amp; Vectors</div>
              <div className="card-body">
                <div>Total Chunks: {indexStatus?.total_chunks ?? 0}</div>
                <div>Total Embeddings: {indexStatus?.total_embeddings ?? 0}</div>
                <div>
                  Storage: {Math.round(((indexStatus?.index_storage_bytes ?? 0) / 1024) * 10) / 10} KB
                </div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Job Health</div>
              <div className="card-body">
                <div>Model: {indexStatus?.embedding_model ?? "nomic-embed-text"}</div>
                <div>Failed Jobs: {indexStatus?.failed_jobs ?? 0}</div>
                <div>
                  Last Indexed:{" "}
                  {indexStatus?.last_indexed_at
                    ? new Date(indexStatus.last_indexed_at).toLocaleString()
                    : "Never"}
                </div>
              </div>
            </div>
          </div>

          <div style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center", fontSize: 12 }}>
            <label style={{ display: "flex", alignItems: "center", gap: 5 }}>
              Chunk Tokens
              <input
                type="number"
                className="input-control"
                style={{ width: 75 }}
                min={100}
                max={1200}
                value={chunkTokens}
                onChange={(e) => setChunkTokens(Number(e.target.value))}
              />
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 5 }}>
              Overlap Tokens
              <input
                type="number"
                className="input-control"
                style={{ width: 70 }}
                min={0}
                max={250}
                value={overlapTokens}
                onChange={(e) => setOverlapTokens(Number(e.target.value))}
              />
            </label>

            <button
              type="button"
              className="btn btn-primary btn-sm"
              disabled={indexingBusy}
              onClick={() => void handleRunIndex(undefined, false)}
            >
              <Play size={13} /> {indexingBusy ? "Indexing..." : "Index New / Changed"}
            </button>
            {indexingBusy && (
              <>
                <button type="button" className="btn btn-sm" onClick={() => void tauriApi.pauseIndexing()}>
                  <Pause size={13} /> Pause
                </button>
                <button type="button" className="btn btn-sm" onClick={() => void tauriApi.resumeIndexing()}>
                  Resume
                </button>
                <button type="button" className="btn btn-danger btn-sm" onClick={() => void tauriApi.cancelIndexing()}>
                  Cancel
                </button>
              </>
            )}
            <button
              type="button"
              className="btn btn-sm"
              disabled={indexingBusy}
              onClick={() => void handleRunIndex(undefined, true)}
            >
              Retry Failed
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={async () => {
                const n = await tauriApi.removeDeletedFromIndex();
                await loadChatAndIndexState();
                setBanner({ type: "ok", text: `Removed ${n} deleted source(s) from index.` });
              }}
            >
              Clean Deleted
            </button>
            <button
              type="button"
              className="btn btn-danger btn-sm"
              onClick={() => setConfirmRebuild(true)}
            >
              Rebuild Index
            </button>
          </div>

          {confirmRebuild && (
            <div className="banner-notice banner-warn" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
              <span>Confirm clearing all existing chunks &amp; embeddings and rebuilding? Original files will NOT be deleted.</span>
              <div style={{ display: "flex", gap: 6 }}>
                <button type="button" className="btn btn-sm" onClick={() => setConfirmRebuild(false)}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    await tauriApi.rebuildKnowledgeIndex(true);
                    setConfirmRebuild(false);
                    await handleRunIndex(undefined, false);
                  }}
                >
                  Confirm Rebuild
                </button>
              </div>
            </div>
          )}

          <div style={{ maxHeight: 240, overflowY: "auto", display: "flex", flexDirection: "column", gap: 6 }}>
            {sources.map((s) => (
              <div
                key={s.id}
                style={{
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  padding: "7px 10px",
                  borderRadius: 8,
                  border: "1px solid rgba(148,163,184,0.16)",
                  fontSize: 12,
                }}
              >
                <div>
                  <strong>[{s.source_type.toUpperCase()}]</strong> {s.title} · {s.chunk_count} chunks ·{" "}
                  <span style={{ color: s.indexing_status === "indexed" ? "#34d399" : "#fbbf24" }}>
                    {s.indexing_status}
                  </span>
                </div>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={indexingBusy}
                  onClick={() => void handleRunIndex(s.source_id, false)}
                >
                  Re-index
                </button>
              </div>
            ))}
          </div>

          {/* Hybrid Knowledge Policy & Imported External Knowledge Controls */}
          <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 12, display: "flex", flexDirection: "column", gap: 10 }}>
            <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 8 }}>
              <div style={{ fontSize: 13, fontWeight: 700, display: "flex", alignItems: "center", gap: 6 }}>
                <Globe size={14} color="#38bdf8" />
                External Internet Policy &amp; Imported External Knowledge ({importedExternal.length})
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                {internetPolicy?.internet_enabled ? (
                  <button
                    type="button"
                    className="btn btn-danger btn-sm"
                    onClick={() => void handleToggleInternetPolicy(false)}
                  >
                    Disable Internet Access
                  </button>
                ) : (
                  <button
                    type="button"
                    className="btn btn-sm"
                    onClick={() => void handleToggleInternetPolicy(true)}
                  >
                    Enable Optional Internet Search
                  </button>
                )}
              </div>
            </div>

            {importedExternal.length === 0 ? (
              <div style={{ fontSize: 12, color: "#94a3b8" }}>
                No external web sources have been manually imported. External results never enter the Private Knowledge Base automatically.
              </div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 220, overflowY: "auto" }}>
                {importedExternal.map((imp) => (
                  <div
                    key={imp.id}
                    style={{
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                      gap: 10,
                      padding: "8px 10px",
                      borderRadius: 8,
                      border: "1px solid rgba(148,163,184,0.16)",
                      background: "#0b1120",
                      fontSize: 12,
                    }}
                  >
                    <div style={{ display: "flex", flexDirection: "column", gap: 2, minWidth: 0 }}>
                      <strong style={{ overflow: "hidden", textOverflow: "ellipsis", whiteSpace: "nowrap" }}>
                        {imp.title}
                      </strong>
                      <div style={{ fontSize: 11, color: "#94a3b8" }}>
                        {imp.publisher_domain} · Accessed {new Date(imp.accessed_at).toLocaleString()} · Query:{" "}
                        <code>{imp.query_used}</code>
                      </div>
                      <a
                        href={imp.url}
                        target="_blank"
                        rel="noreferrer"
                        style={{ fontSize: 11, color: "#38bdf8" }}
                      >
                        {imp.url}
                      </a>
                    </div>
                    <div style={{ display: "flex", gap: 6, flexShrink: 0 }}>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => onOpenNoteId(imp.note_id)}
                      >
                        Open Note
                      </button>
                      {confirmDeleteImportId === imp.id ? (
                        <>
                          <button
                            type="button"
                            className="btn btn-sm"
                            onClick={() => setConfirmDeleteImportId(null)}
                          >
                            Cancel
                          </button>
                          <button
                            type="button"
                            className="btn btn-danger btn-sm"
                            onClick={async () => {
                              await tauriApi.deleteImportedExternalKnowledge(imp.id, true);
                              setConfirmDeleteImportId(null);
                              await loadChatAndIndexState();
                              setBanner({
                                type: "ok",
                                text: `Deleted imported external knowledge "${imp.title}".`,
                              });
                            }}
                          >
                            Confirm Delete
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="btn btn-danger btn-sm"
                          onClick={() => setConfirmDeleteImportId(imp.id)}
                        >
                          <Trash2 size={12} /> Delete
                        </button>
                      )}
                    </div>
                  </div>
                ))}
              </div>
            )}
          </div>
        </div>
      )}
    </div>
  );
};
