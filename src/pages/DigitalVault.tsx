import React, { useCallback, useEffect, useState } from "react";
import { open } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  Bot,
  CalendarClock,
  CheckCircle2,
  Eye,
  EyeOff,
  FileCheck2,
  FileDiff,
  FilePlus2,
  FolderPlus,
  Landmark,
  Search,
  ShieldCheck,
  Sparkles,
  Trash2,
} from "lucide-react";
import {
  isTauriRuntime,
  tauriApi,
  type FinanceAccountRecord,
  type FinanceTransactionRecord,
  type VaultAiAnswerResponse,
  type VaultBackupManifest,
  type VaultDocumentDetail,
  type VaultDocumentRecord,
  type VaultExpiryRecord,
  type VaultFolderRecord,
  type VaultReminderRecord,
  type VaultVersionDiff,
} from "../services/tauri";

const VAULT_CATEGORIES = [
  "Identity Documents",
  "Educational Certificates",
  "Employment Documents",
  "Financial Documents",
  "Bank Statements",
  "Tax Documents",
  "Insurance Documents",
  "Medical Documents",
  "Property Documents",
  "Vehicle Documents",
  "Bills and Receipts",
  "Warranty Documents",
  "Legal Documents",
  "Travel Documents",
  "Custom Categories",
  "Uncategorized",
];

type TabId = "library" | "expiries" | "versions" | "ai";

export const DigitalVault: React.FC = () => {
  const [lang, setLang] = useState<"en" | "hi">("en");
  const [tab, setTab] = useState<TabId>("library");
  const [folders, setFolders] = useState<VaultFolderRecord[]>([]);
  const [docs, setDocs] = useState<VaultDocumentRecord[]>([]);
  const [selectedDocId, setSelectedDocId] = useState<string | null>(null);
  const [detail, setDetail] = useState<VaultDocumentDetail | null>(null);
  const [revealSensitive, setRevealSensitive] = useState(false);

  const [searchQuery, setSearchQuery] = useState("");
  const [categoryFilter, setCategoryFilter] = useState("");
  const [folderFilter, setFolderFilter] = useState("");
  const [expiringOnly, setExpiringOnly] = useState(false);

  const [expiries, setExpiries] = useState<VaultExpiryRecord[]>([]);
  const [reminders, setReminders] = useState<VaultReminderRecord[]>([]);
  const [integrity, setIntegrity] = useState<VaultBackupManifest | null>(null);

  const [newFolderName, setNewFolderName] = useState("");
  const [importTitle, setImportTitle] = useState("");
  const [importCategory, setImportCategory] = useState("Uncategorized");
  const [manualPath, setManualPath] = useState("");
  const [allowDuplicate, setAllowDuplicate] = useState(false);

  // Expiry form
  const [lifecycleType, setLifecycleType] = useState("renewal");
  const [expiryDate, setExpiryDate] = useState("2027-03-31");
  const [expiryNotes, setExpiryNotes] = useState("");

  // Version attach & diff
  const [versionNotes, setVersionNotes] = useState("");
  const [verA, setVerA] = useState(1);
  const [verB, setVerB] = useState(2);
  const [diffResult, setDiffResult] = useState<VaultVersionDiff | null>(null);

  // Field edits
  const [fieldEdits, setFieldEdits] = useState<Record<string, string>>({});
  const [plainTextEdit, setPlainTextEdit] = useState("");

  // Links (Finance & Productivity)
  const [finTxId, setFinTxId] = useState("");
  const [finAccId, setFinAccId] = useState("");
  const [finTxs, setFinTxs] = useState<FinanceTransactionRecord[]>([]);
  const [finAccounts, setFinAccounts] = useState<FinanceAccountRecord[]>([]);

  // AI Assistant
  const [aiQuestion, setAiQuestion] = useState("");
  const [aiResponse, setAiResponse] = useState<VaultAiAnswerResponse | null>(null);

  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const loadLibrary = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [fl, dl, ex, rm] = await Promise.all([
        tauriApi.vaultListFolders(),
        tauriApi.vaultSearchDocs({
          query: searchQuery.trim() || null,
          category: categoryFilter || null,
          folder_id: folderFilter || null,
          mime_ext: null,
          expiring_only: expiringOnly,
          include_archived: false,
          limit: 120,
          offset: 0,
        }),
        tauriApi.vaultListExpiries(),
        tauriApi.vaultListReminders(),
      ]);
      setFolders(fl);
      setDocs(dl);
      setExpiries(ex);
      setReminders(rm);
      const [txList, accList] = await Promise.all([
        tauriApi.finSearchTransactions({ limit: 30 }).catch(() => []),
        tauriApi.finListAccounts(false).catch(() => []),
      ]);
      setFinTxs(txList);
      setFinAccounts(accList);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, [searchQuery, categoryFilter, folderFilter, expiringOnly]);

  const loadDetail = useCallback(
    async (docId: string, reveal = revealSensitive) => {
      if (!isTauriRuntime()) return;
      try {
        const d = await tauriApi.vaultGetDetail(docId, reveal);
        setDetail(d);
        setPlainTextEdit(d.plain_text_preview);
        const edits: Record<string, string> = {};
        d.extracted_fields.forEach((f) => {
          edits[f.id] = f.display_value;
        });
        setFieldEdits(edits);
        if (d.versions.length >= 2) {
          setVerA(d.versions[0].version_num);
          setVerB(d.versions[d.versions.length - 1].version_num);
        }
      } catch (e) {
        setError(e instanceof Error ? e.message : String(e));
      }
    },
    [revealSensitive]
  );

  useEffect(() => {
    void loadLibrary();
  }, [loadLibrary]);

  useEffect(() => {
    if (selectedDocId) {
      void loadDetail(selectedDocId, revealSensitive);
    }
  }, [selectedDocId, revealSensitive, loadDetail]);

  const handleBrowseAndImport = async () => {
    setError(null);
    setNotice(null);
    try {
      let path = manualPath.trim();
      if (!path) {
        const picked = await open({
          multiple: false,
          filters: [
            {
              name: "Vault Documents",
              extensions: ["pdf", "jpg", "jpeg", "png", "webp", "tif", "tiff", "docx", "xlsx", "txt", "md"],
            },
          ],
        });
        if (!picked || typeof picked !== "string") return;
        path = picked;
      }
      setBusy(true);
      const imported = await tauriApi.vaultImportFile({
        sourcePath: path,
        title: importTitle.trim() || null,
        folderId: folderFilter || null,
        category: importCategory || null,
        allowDuplicate,
      });
      setManualPath("");
      setImportTitle("");
      setSelectedDocId(imported.document.id);
      setDetail(imported);
      setNotice(`Imported "${imported.document.title}" (SHA-256 verified)`);
      await loadLibrary();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleCreateFolder = async () => {
    if (!newFolderName.trim()) return;
    setError(null);
    try {
      await tauriApi.vaultCreateFolder(newFolderName.trim(), null);
      setNewFolderName("");
      await loadLibrary();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleApproveCategory = async (category: string) => {
    if (!detail) return;
    setError(null);
    try {
      const updated = await tauriApi.vaultUpdateDoc({
        vaultDocId: detail.document.id,
        category,
      });
      setDetail(updated);
      setNotice(`Approved category "${category}"`);
      await loadLibrary();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleSaveTextAndFavorite = async (toggleFav?: boolean) => {
    if (!detail) return;
    setError(null);
    try {
      const updated = await tauriApi.vaultUpdateDoc({
        vaultDocId: detail.document.id,
        isFavorite: toggleFav !== undefined ? toggleFav : undefined,
        plainTextOverride: plainTextEdit,
      });
      setDetail(updated);
      setNotice("Saved vault document metadata & searchable text");
      await loadLibrary();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleAiClassifyExtract = async () => {
    if (!detail) return;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const res = await tauriApi.vaultAiClassifyExtract(detail.document.id);
      setDetail(res);
      setNotice(
        lang === "hi"
          ? "AI सुझाव तैयार हैं। सहेजने से पहले स्वीकृत करें।"
          : "AI suggestions generated as drafts. Review & approve before committing."
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const handleReviewField = async (fieldId: string, decision: "approved" | "rejected") => {
    if (!detail) return;
    setError(null);
    try {
      await tauriApi.vaultReviewField(
        fieldId,
        decision === "approved" ? fieldEdits[fieldId] ?? null : null,
        decision
      );
      await loadDetail(detail.document.id, revealSensitive);
      setNotice(`Field marked as ${decision}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleAddExpiry = async () => {
    if (!detail) return;
    setError(null);
    try {
      await tauriApi.vaultAddExpiry({
        vaultDocId: detail.document.id,
        lifecycleType,
        expiryDate,
        notes: expiryNotes,
        intervalsDays: [90, 30, 7, 1],
      });
      setExpiryNotes("");
      await loadLibrary();
      await loadDetail(detail.document.id, revealSensitive);
      setNotice("Added expiry schedule with 90/30/7/1-day offline reminders");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleMarkRenewed = async (expiryId: string) => {
    if (!window.confirm("Confirm marking this expiry/renewal record as RENEWED?")) return;
    try {
      await tauriApi.vaultMarkRenewed(expiryId, true);
      await loadLibrary();
      if (detail) await loadDetail(detail.document.id, revealSensitive);
      setNotice("Marked as renewed");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleCreateRenewalTask = async (exp: VaultExpiryRecord) => {
    if (
      !window.confirm(
        `Create renewal task for "${exp.doc_title}" due on ${exp.expiry_date} in Productivity?`
      )
    ) {
      return;
    }
    try {
      await tauriApi.prodCreateTask({
        title: `Renew: ${exp.doc_title}`,
        description: `Vault lifecycle (${exp.lifecycle_type}) expires ${exp.expiry_date}. ${exp.notes}`,
        priority: exp.days_remaining <= 15 ? "high" : "medium",
        due_date: exp.expiry_date,
        tags_csv: "vault,renewal",
      });
      setNotice(`Created Productivity renewal task for ${exp.doc_title}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleAttachVersion = async () => {
    if (!detail) return;
    try {
      const picked = await open({ multiple: false });
      if (!picked || typeof picked !== "string") return;
      const updated = await tauriApi.vaultAttachVersion(
        detail.document.id,
        picked,
        versionNotes || "Uploaded replacement document version"
      );
      setVersionNotes("");
      setDetail(updated);
      await loadLibrary();
      setNotice(`Attached v${updated.document.active_version_num}`);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleCompareVersions = async () => {
    if (!detail) return;
    setError(null);
    try {
      const diff = await tauriApi.vaultCompareVersions(detail.document.id, verA, verB);
      setDiffResult(diff);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleVerifyIntegrity = async () => {
    setError(null);
    try {
      const rep = await tauriApi.vaultVerifyIntegrity();
      setIntegrity(rep);
      setNotice(
        `Verified ${rep.verified_hashes}/${rep.document_count} vault files cleanly (${(
          rep.total_bytes / 1024
        ).toFixed(1)} KB)`
      );
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleDeleteDoc = async () => {
    if (!detail) return;
    if (
      !window.confirm(
        `Move "${detail.document.title}" to Vault Trash? Existing files on disk are preserved until purged.`
      )
    ) {
      return;
    }
    try {
      await tauriApi.vaultDeleteDoc(detail.document.id, true);
      setSelectedDocId(null);
      setDetail(null);
      await loadLibrary();
      setNotice("Document removed from active vault index");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleLinkFinance = async () => {
    if (!detail) return;
    if (!finTxId && !finAccId) {
      setError("Select a Finance transaction or account to link.");
      return;
    }
    try {
      await tauriApi.vaultLinkFinance({
        vaultDocId: detail.document.id,
        txId: finTxId || null,
        accountId: finAccId || null,
      });
      setNotice("Linked document reference to Finance module");
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleAskAi = async () => {
    if (!detail || !aiQuestion.trim()) return;
    setBusy(true);
    setError(null);
    try {
      const ans = await tauriApi.vaultAiAskDoc(detail.document.id, aiQuestion.trim());
      setAiResponse(ans);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const dueSoonCount = expiries.filter((e) => e.renewal_status === "active" && e.days_remaining <= 30).length;

  return (
    <div style={{ padding: 20, height: "100%", overflowY: "auto", display: "flex", flexDirection: "column", gap: 14 }}>
      <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", flexWrap: "wrap", gap: 10 }}>
        <div>
          <h2 style={{ margin: 0, display: "flex", alignItems: "center", gap: 8 }}>
            <ShieldCheck size={20} color="#38bdf8" />
            {lang === "hi" ? "पर्सनल डिजिटल वॉल्ट (ऑफलाइन)" : "Personal Digital Vault & Document Intelligence"}
          </h2>
          <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 2 }}>
            {lang === "hi"
              ? "स्थानीय SHA-256 सत्यापन, मास्क्ड पहचान विवरण, समाप्ति अनुस्मारक व ऑफलाइन AI"
              : "100% Local Encrypted-Ready File Hash Archive • Masked Sensitive Identifiers • 90/30/7/1 Expiry Tracking"}
          </div>
        </div>
        <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
          <button type="button" className="btn" onClick={() => setLang((v) => (v === "en" ? "hi" : "en"))}>
            {lang === "en" ? "हिन्दी" : "EN"}
          </button>
          <button type="button" className="btn" onClick={() => void handleVerifyIntegrity()}>
            <FileCheck2 size={14} /> Verify Vault Hashes
          </button>
          <button type="button" className="btn" onClick={() => setRevealSensitive((v) => !v)}>
            {revealSensitive ? <EyeOff size={14} /> : <Eye size={14} />}
            {revealSensitive ? "Mask Sensitive IDs" : "Reveal Sensitive IDs"}
          </button>
        </div>
      </div>

      {/* KPI Row */}
      <div style={{ display: "grid", gridTemplateColumns: "repeat(4, minmax(140px, 1fr))", gap: 10 }}>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Stored Vault Docs</div>
          <div style={{ fontSize: 20, fontWeight: 700 }}>{docs.length}</div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Due / Expiring ≤30d</div>
          <div style={{ fontSize: 20, fontWeight: 700, color: dueSoonCount > 0 ? "#fbbf24" : "#34d399" }}>
            {dueSoonCount}
          </div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Scheduled Reminders</div>
          <div style={{ fontSize: 20, fontWeight: 700 }}>{reminders.length}</div>
        </div>
        <div className="status-card" style={{ padding: 12 }}>
          <div style={{ fontSize: 11, color: "#94a3b8" }}>Integrity Check</div>
          <div style={{ fontSize: 14, fontWeight: 600, color: "#38bdf8" }}>
            {integrity ? `${integrity.verified_hashes}/${integrity.document_count} OK` : "Ready"}
          </div>
        </div>
      </div>

      {error && (
        <div className="error-banner" style={{ display: "flex", alignItems: "center", gap: 8 }}>
          <AlertTriangle size={16} />
          <span>{error}</span>
        </div>
      )}
      {notice && (
        <div
          style={{
            padding: "8px 12px",
            borderRadius: 6,
            background: "rgba(16, 185, 129, 0.14)",
            border: "1px solid rgba(16, 185, 129, 0.35)",
            color: "#6ee7b7",
            fontSize: 13,
            display: "flex",
            alignItems: "center",
            gap: 8,
          }}
        >
          <CheckCircle2 size={16} />
          <span>{notice}</span>
        </div>
      )}

      {/* Tabs */}
      <div style={{ display: "flex", gap: 8, borderBottom: "1px solid #1e293b", paddingBottom: 8 }}>
        {(
          [
            ["library", "Vault Library & OCR Fields"],
            ["expiries", "Expiry & Renewals"],
            ["versions", "Version History & Compare"],
            ["ai", "AI Document Assistant"],
          ] as Array<[TabId, string]>
        ).map(([id, label]) => (
          <button
            key={id}
            type="button"
            className={`btn ${tab === id ? "btn-primary" : ""}`}
            onClick={() => setTab(id)}
          >
            {label}
          </button>
        ))}
      </div>

      {tab === "library" && (
        <div style={{ display: "grid", gridTemplateColumns: "340px 1fr", gap: 14, alignItems: "start" }}>
          {/* Left Panel: Import + Filters + Doc List */}
          <div style={{ display: "flex", flexDirection: "column", gap: 10 }}>
            <div className="status-card" style={{ padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
              <strong style={{ fontSize: 13, display: "flex", alignItems: "center", gap: 6 }}>
                <FilePlus2 size={15} /> Import Document to Local Vault
              </strong>
              <input
                className="input-control"
                placeholder="Document title (optional)"
                value={importTitle}
                onChange={(e) => setImportTitle(e.target.value)}
              />
              <select
                className="input-control"
                value={importCategory}
                onChange={(e) => setImportCategory(e.target.value)}
              >
                {VAULT_CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
              <input
                className="input-control"
                placeholder="Optional local file path (or leave blank to browse)"
                value={manualPath}
                onChange={(e) => setManualPath(e.target.value)}
              />
              <label style={{ fontSize: 12, color: "#cbd5e1", display: "flex", alignItems: "center", gap: 6 }}>
                <input
                  type="checkbox"
                  checked={allowDuplicate}
                  onChange={(e) => setAllowDuplicate(e.target.checked)}
                />
                Allow duplicate SHA-256 file import
              </label>
              <button
                type="button"
                className="btn btn-primary"
                disabled={busy}
                onClick={() => void handleBrowseAndImport()}
              >
                {manualPath.trim() ? "Import Specified File" : "Browse & Import Securely"}
              </button>
            </div>

            <div className="status-card" style={{ padding: 12, display: "flex", flexDirection: "column", gap: 8 }}>
              <div style={{ display: "flex", gap: 6 }}>
                <input
                  className="input-control"
                  placeholder="New folder name..."
                  value={newFolderName}
                  onChange={(e) => setNewFolderName(e.target.value)}
                />
                <button type="button" className="btn" onClick={() => void handleCreateFolder()}>
                  <FolderPlus size={14} />
                </button>
              </div>
              <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <Search size={14} color="#94a3b8" />
                <input
                  className="input-control"
                  placeholder="FTS5 search title, text, tags..."
                  value={searchQuery}
                  onChange={(e) => setSearchQuery(e.target.value)}
                />
              </div>
              <select
                className="input-control"
                value={categoryFilter}
                onChange={(e) => setCategoryFilter(e.target.value)}
              >
                <option value="">All Categories</option>
                {VAULT_CATEGORIES.map((c) => (
                  <option key={c} value={c}>
                    {c}
                  </option>
                ))}
              </select>
              <select
                className="input-control"
                value={folderFilter}
                onChange={(e) => setFolderFilter(e.target.value)}
              >
                <option value="">All Vault Folders</option>
                {folders.map((f) => (
                  <option key={f.id} value={f.id}>
                    {f.name}
                  </option>
                ))}
              </select>
              <label style={{ fontSize: 12, color: "#cbd5e1", display: "flex", alignItems: "center", gap: 6 }}>
                <input
                  type="checkbox"
                  checked={expiringOnly}
                  onChange={(e) => setExpiringOnly(e.target.checked)}
                />
                Only documents with active expiries
              </label>
            </div>

            <div className="status-card" style={{ padding: 10, maxHeight: 380, overflowY: "auto" }}>
              {docs.length === 0 ? (
                <div style={{ fontSize: 12, color: "#94a3b8", padding: 10 }}>
                  No vault documents matched your filter.
                </div>
              ) : (
                docs.map((d) => (
                  <button
                    key={d.id}
                    type="button"
                    onClick={() => setSelectedDocId(d.id)}
                    style={{
                      width: "100%",
                      textAlign: "left",
                      padding: "8px 10px",
                      marginBottom: 6,
                      borderRadius: 6,
                      border: selectedDocId === d.id ? "1px solid var(--accent)" : "1px solid var(--border-subtle)",
                      background: selectedDocId === d.id ? "var(--accent-soft)" : "var(--bg-secondary)",
                      color: "var(--text-primary)",
                      cursor: "pointer",
                    }}
                  >
                    <div style={{ fontWeight: 600, fontSize: 13 }}>{d.title}</div>
                    <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 2 }}>
                      {d.category} • .{d.mime_ext} • v{d.active_version_num}
                    </div>
                  </button>
                ))
              )}
            </div>
          </div>

          {/* Right Panel: Selected Document Inspector */}
          <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 12 }}>
            {!detail ? (
              <div style={{ fontSize: 13, color: "#94a3b8" }}>
                Select a vault document to inspect metadata, approve AI category suggestions, review masked
                extracted fields, link to Finance/Tasks, or verify SHA-256 checksums.
              </div>
            ) : (
              <>
                <div style={{ display: "flex", justifyContent: "space-between", alignItems: "flex-start", gap: 8 }}>
                  <div>
                    <h3 style={{ margin: 0 }}>{detail.document.title}</h3>
                    <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 2 }}>
                      File: {detail.document.original_filename} ({(detail.document.file_size_bytes / 1024).toFixed(1)} KB)
                      • SHA-256: <code>{detail.document.sha256_hash.slice(0, 14)}…</code>
                    </div>
                  </div>
                  <div style={{ display: "flex", gap: 6 }}>
                    <button
                      type="button"
                      className="btn btn-primary"
                      disabled={busy}
                      onClick={() => void handleAiClassifyExtract()}
                    >
                      <Sparkles size={14} /> AI Classify & Extract
                    </button>
                    <button type="button" className="btn btn-danger" onClick={() => void handleDeleteDoc()}>
                      <Trash2 size={14} /> Delete
                    </button>
                  </div>
                </div>

                {detail.document.ai_suggested_category && !detail.document.category_approved && (
                  <div
                    style={{
                      padding: 10,
                      borderRadius: 6,
                      background: "rgba(56, 189, 248, 0.12)",
                      border: "1px solid rgba(56, 189, 248, 0.35)",
                      display: "flex",
                      justifyContent: "space-between",
                      alignItems: "center",
                    }}
                  >
                    <span style={{ fontSize: 13 }}>
                      AI Suggested Category: <strong>{detail.document.ai_suggested_category}</strong> (Pending approval)
                    </span>
                    <button
                      type="button"
                      className="btn btn-primary"
                      onClick={() => void handleApproveCategory(detail.document.ai_suggested_category!)}
                    >
                      Approve Category
                    </button>
                  </div>
                )}

                <div>
                  <label style={{ fontSize: 12, color: "#94a3b8", display: "block", marginBottom: 4 }}>
                    Searchable OCR / Extracted Text (Saved Locally to FTS5)
                  </label>
                  <textarea
                    className="input-control"
                    rows={5}
                    value={plainTextEdit}
                    onChange={(e) => setPlainTextEdit(e.target.value)}
                  />
                  <div style={{ marginTop: 6, display: "flex", gap: 8 }}>
                    <button type="button" className="btn" onClick={() => void handleSaveTextAndFavorite()}>
                      Save Searchable Text
                    </button>
                    <button
                      type="button"
                      className="btn"
                      onClick={() => void handleSaveTextAndFavorite(!detail.document.is_favorite)}
                    >
                      {detail.document.is_favorite ? "Unfavorite" : "Favorite"}
                    </button>
                  </div>
                </div>

                <div>
                  <strong style={{ fontSize: 13 }}>
                    Extracted Fields ({detail.extracted_fields.length}) — Sensitive IDs Masked by Default
                  </strong>
                  {detail.extracted_fields.length === 0 ? (
                    <div style={{ fontSize: 12, color: "#94a3b8", marginTop: 4 }}>
                      No extracted fields yet. Run "AI Classify & Extract" to generate draft field extractions.
                    </div>
                  ) : (
                    <div style={{ display: "flex", flexDirection: "column", gap: 6, marginTop: 6 }}>
                      {detail.extracted_fields.map((f) => (
                        <div
                          key={f.id}
                          style={{
                            padding: 8,
                            borderRadius: 6,
                            border: "1px solid var(--border-subtle)",
                            background: "var(--bg-secondary)",
                            display: "flex",
                            gap: 8,
                            alignItems: "center",
                            flexWrap: "wrap",
                          }}
                        >
                          <span style={{ fontSize: 12, fontWeight: 600, minWidth: 130 }}>{f.field_name}</span>
                          <input
                            className="input-control"
                            style={{ flex: 1, minWidth: 180 }}
                            value={fieldEdits[f.id] ?? f.display_value}
                            onChange={(e) =>
                              setFieldEdits((prev) => ({ ...prev, [f.id]: e.target.value }))
                            }
                          />
                          <span style={{ fontSize: 11, color: "#94a3b8" }}>
                            {f.status} {f.is_sensitive ? "• PII" : ""}
                          </span>
                          <button
                            type="button"
                            className="btn btn-primary"
                            onClick={() => void handleReviewField(f.id, "approved")}
                          >
                            Approve
                          </button>
                          <button
                            type="button"
                            className="btn"
                            onClick={() => void handleReviewField(f.id, "rejected")}
                          >
                            Reject
                          </button>
                        </div>
                      ))}
                    </div>
                  )}
                </div>

                {/* Cross-module link: Finance */}
                <div style={{ borderTop: "1px solid #1e293b", paddingTop: 10 }}>
                  <strong style={{ fontSize: 13, display: "flex", alignItems: "center", gap: 6 }}>
                    <Landmark size={14} /> Link to Personal Finance (Receipt / Statement / Loan)
                  </strong>
                  <div style={{ display: "flex", gap: 8, marginTop: 6, flexWrap: "wrap" }}>
                    <select
                      className="input-control"
                      value={finTxId}
                      onChange={(e) => setFinTxId(e.target.value)}
                    >
                      <option value="">Select Transaction...</option>
                      {finTxs.map((t) => (
                        <option key={t.id} value={t.id}>
                          {t.tx_date} • {t.title} ({t.tx_type})
                        </option>
                      ))}
                    </select>
                    <select
                      className="input-control"
                      value={finAccId}
                      onChange={(e) => setFinAccId(e.target.value)}
                    >
                      <option value="">Select Account...</option>
                      {finAccounts.map((a) => (
                        <option key={a.id} value={a.id}>
                          {a.name} ({a.account_type})
                        </option>
                      ))}
                    </select>
                    <button type="button" className="btn" onClick={() => void handleLinkFinance()}>
                      Link to Finance
                    </button>
                  </div>
                </div>
              </>
            )}
          </div>
        </div>
      )}

      {tab === "expiries" && (
        <div style={{ display: "grid", gridTemplateColumns: "360px 1fr", gap: 14 }}>
          <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 8 }}>
            <strong style={{ fontSize: 13, display: "flex", alignItems: "center", gap: 6 }}>
              <CalendarClock size={15} /> Add Expiry / Renewal Schedule
            </strong>
            <div style={{ fontSize: 12, color: "#94a3b8" }}>
              Selected Document: <strong>{detail?.document.title ?? "Select a doc in Library first"}</strong>
            </div>
            <select
              className="input-control"
              value={lifecycleType}
              onChange={(e) => setLifecycleType(e.target.value)}
            >
              <option value="expiry">Document Expiry</option>
              <option value="renewal">Insurance / Policy Renewal</option>
              <option value="warranty">Warranty End Date</option>
              <option value="certificate">Certificate Validity</option>
              <option value="subscription">Subscription Date</option>
            </select>
            <input
              type="date"
              className="input-control"
              value={expiryDate}
              onChange={(e) => setExpiryDate(e.target.value)}
            />
            <input
              className="input-control"
              placeholder="Notes (policy provider, amount, portal)..."
              value={expiryNotes}
              onChange={(e) => setExpiryNotes(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              disabled={!detail}
              onClick={() => void handleAddExpiry()}
            >
              Schedule Expiry + 90/30/7/1 Reminders
            </button>
          </div>

          <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 10 }}>
            <strong>Tracked Document Expiries ({expiries.length})</strong>
            {expiries.map((ex) => (
              <div
                key={ex.id}
                style={{
                  padding: 10,
                  borderRadius: 6,
                  border: "1px solid var(--border-subtle)",
                  background: "var(--bg-secondary)",
                  display: "flex",
                  justifyContent: "space-between",
                  alignItems: "center",
                  flexWrap: "wrap",
                  gap: 8,
                }}
              >
                <div>
                  <div style={{ fontWeight: 600 }}>
                    {ex.doc_title} — <span style={{ color: "#38bdf8" }}>{ex.lifecycle_type}</span>
                  </div>
                  <div style={{ fontSize: 12, color: "#94a3b8" }}>
                    Due: {ex.expiry_date} ({ex.days_remaining} days remaining) • Status: {ex.renewal_status}
                  </div>
                </div>
                <div style={{ display: "flex", gap: 6 }}>
                  <button type="button" className="btn" onClick={() => void handleCreateRenewalTask(ex)}>
                    Create Renewal Task
                  </button>
                  {ex.renewal_status !== "renewed" && (
                    <button type="button" className="btn btn-primary" onClick={() => void handleMarkRenewed(ex.id)}>
                      Mark Renewed
                    </button>
                  )}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}

      {tab === "versions" && (
        <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 12 }}>
          <strong style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <FileDiff size={16} /> Document Version History & Comparison
          </strong>
          {!detail ? (
            <div style={{ fontSize: 13, color: "#94a3b8" }}>Select a document in Library first.</div>
          ) : (
            <>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <input
                  className="input-control"
                  style={{ flex: 1 }}
                  placeholder="Version notes (e.g., Renewed 2027 certificate)"
                  value={versionNotes}
                  onChange={(e) => setVersionNotes(e.target.value)}
                />
                <button type="button" className="btn btn-primary" onClick={() => void handleAttachVersion()}>
                  Attach Replacement Version
                </button>
              </div>
              <div style={{ display: "flex", gap: 8, alignItems: "center" }}>
                <span>Compare Version</span>
                <input
                  type="number"
                  className="input-control"
                  style={{ width: 80 }}
                  value={verA}
                  onChange={(e) => setVerA(Number(e.target.value))}
                />
                <span>vs</span>
                <input
                  type="number"
                  className="input-control"
                  style={{ width: 80 }}
                  value={verB}
                  onChange={(e) => setVerB(Number(e.target.value))}
                />
                <button type="button" className="btn" onClick={() => void handleCompareVersions()}>
                  Compare Versions
                </button>
              </div>
              {diffResult && (
                <div style={{ padding: 10, borderRadius: 6, background: "var(--bg-secondary)", border: "1px solid var(--border-subtle)" }}>
                  <div style={{ fontSize: 12, color: "#fbbf24", marginBottom: 6 }}>{diffResult.disclaimer}</div>
                  <div style={{ fontSize: 12, color: "#34d399" }}>
                    <strong>Added ({diffResult.added_lines.length}):</strong>
                    {diffResult.added_lines.slice(0, 15).map((l, i) => (
                      <div key={i}>+ {l}</div>
                    ))}
                  </div>
                  <div style={{ fontSize: 12, color: "#f87171", marginTop: 8 }}>
                    <strong>Removed ({diffResult.removed_lines.length}):</strong>
                    {diffResult.removed_lines.slice(0, 15).map((l, i) => (
                      <div key={i}>- {l}</div>
                    ))}
                  </div>
                </div>
              )}
            </>
          )}
        </div>
      )}

      {tab === "ai" && (
        <div className="status-card" style={{ padding: 14, display: "flex", flexDirection: "column", gap: 10 }}>
          <strong style={{ display: "flex", alignItems: "center", gap: 6 }}>
            <Bot size={16} /> Local AI Document Assistant (Prompt-Injection Protected)
          </strong>
          <div style={{ fontSize: 12, color: "#94a3b8" }}>
            Selected Document: <strong>{detail?.document.title ?? "Select a document in Library first"}</strong> •
            Document text is treated strictly as untrusted input and processed via local Ollama (`llama3.2:3b`).
          </div>
          <div style={{ display: "flex", gap: 8 }}>
            <input
              className="input-control"
              placeholder="Ask a question about this document (e.g., What is the renewal date and key clauses?)..."
              value={aiQuestion}
              onChange={(e) => setAiQuestion(e.target.value)}
            />
            <button
              type="button"
              className="btn btn-primary"
              disabled={!detail || busy}
              onClick={() => void handleAskAi()}
            >
              Ask Local AI
            </button>
          </div>
          {aiResponse && (
            <div style={{ padding: 12, borderRadius: 6, background: "var(--bg-secondary)", border: "1px solid var(--border-subtle)" }}>
              <div style={{ whiteSpace: "pre-wrap", fontSize: 13 }}>{aiResponse.answer}</div>
              <div style={{ marginTop: 8, fontSize: 11, color: "#94a3b8" }}>{aiResponse.disclaimer}</div>
            </div>
          )}
        </div>
      )}
    </div>
  );
};
