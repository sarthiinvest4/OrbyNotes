import React, { useEffect, useState } from "react";
import {
  CheckCircle2,
  Download,
  FolderUp,
  HardDrive,
  RotateCcw,
  ShieldAlert,
  Upload,
  X,
} from "lucide-react";
import {
  tauriApi,
  type BackupSummary,
  type ImportMarkdownInput,
  type ImportReport,
  type NoteRecord,
} from "../services/tauri";

interface VaultToolsModalProps {
  open: boolean;
  notes: NoteRecord[];
  onClose: () => void;
  onVaultUpdated: () => Promise<void>;
}

function downloadTextFile(filename: string, content: string) {
  const blob = new Blob([content], { type: "text/markdown;charset=utf-8" });
  const url = URL.createObjectURL(blob);
  const a = document.createElement("a");
  a.href = url;
  a.download = filename;
  a.click();
  URL.revokeObjectURL(url);
}

export const VaultToolsModal: React.FC<VaultToolsModalProps> = ({
  open,
  notes,
  onClose,
  onVaultUpdated,
}) => {
  const [backups, setBackups] = useState<BackupSummary[]>([]);
  const [selectedExportIds, setSelectedExportIds] = useState<string[]>([]);
  const [pendingRestoreName, setPendingRestoreName] = useState<string | null>(null);
  const [importReport, setImportReport] = useState<ImportReport | null>(null);
  const [statusMsg, setStatusMsg] = useState<{ type: "ok" | "err"; text: string } | null>(null);
  const [busy, setBusy] = useState(false);

  const loadBackups = async () => {
    try {
      const list = await tauriApi.listBackups();
      setBackups(list);
    } catch (err) {
      setStatusMsg({
        type: "err",
        text: err instanceof Error ? err.message : String(err),
      });
    }
  };

  useEffect(() => {
    if (open) {
      setStatusMsg(null);
      setImportReport(null);
      setPendingRestoreName(null);
      loadBackups();
    }
  }, [open]);

  if (!open) return null;

  const handleCreateBackup = async () => {
    setBusy(true);
    setStatusMsg(null);
    try {
      const manifest = await tauriApi.createBackup();
      setStatusMsg({
        type: "ok",
        text: `Created verified backup '${manifest.backup_name}' (${manifest.note_count} notes, ${manifest.files.length} vault files).`,
      });
      await loadBackups();
    } catch (err) {
      setStatusMsg({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleVerifyBackup = async (name: string) => {
    setBusy(true);
    try {
      const m = await tauriApi.verifyBackup(name);
      setStatusMsg({
        type: "ok",
        text: `Integrity verified for '${m.backup_name}': SQLite PRAGMA integrity_check ok + ${m.files.length} SHA-256 file checksums matched.`,
      });
    } catch (err) {
      setStatusMsg({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleConfirmRestore = async () => {
    if (!pendingRestoreName) return;
    setBusy(true);
    try {
      const m = await tauriApi.restoreBackup(pendingRestoreName, true);
      setPendingRestoreName(null);
      await onVaultUpdated();
      await loadBackups();
      setStatusMsg({
        type: "ok",
        text: `Restored '${m.backup_name}' safely (an automatic pre-restore backup was saved first).`,
      });
    } catch (err) {
      setStatusMsg({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleFilesSelected = async (fileList: FileList | null, includeRelativeFolders: boolean) => {
    if (!fileList || fileList.length === 0) return;
    setBusy(true);
    setStatusMsg(null);
    try {
      const inputs: ImportMarkdownInput[] = [];
      for (const f of Array.from(fileList)) {
        const text = await f.text();
        const relPath = (f as File & { webkitRelativePath?: string }).webkitRelativePath || "";
        let folderPath: string | null = null;
        if (includeRelativeFolders && relPath.includes("/")) {
          const parts = relPath.split("/");
          parts.pop();
          folderPath = parts.join("/");
        }
        inputs.push({ filename: f.name, content: text, folder_path: folderPath });
      }
      const report = await tauriApi.importMarkdownFiles(inputs);
      setImportReport(report);
      await onVaultUpdated();
      setStatusMsg({
        type: report.failed_count > 0 ? "err" : "ok",
        text: `Imported ${report.imported_count} file(s), ${report.failed_count} failed.`,
      });
    } catch (err) {
      setStatusMsg({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleExport = async (noteIds: string[] | null) => {
    setBusy(true);
    try {
      const rep = await tauriApi.exportNotes(noteIds);
      if (rep.files.length === 1) {
        downloadTextFile(rep.files[0].filename, rep.files[0].content);
      }
      setStatusMsg({
        type: "ok",
        text: `Exported ${rep.exported_count} note(s) into backups/exports/${rep.export_folder_name}/`,
      });
    } catch (err) {
      setStatusMsg({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const toggleExportSelection = (id: string) => {
    setSelectedExportIds((prev) =>
      prev.includes(id) ? prev.filter((x) => x !== id) : [...prev, id]
    );
  };

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8, fontWeight: 700 }}>
            <HardDrive size={16} color="#38bdf8" />
            Local Backup, Restore, Import &amp; Export
          </div>
          <button type="button" className="tool-btn" onClick={onClose} aria-label="Close modal">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          {statusMsg && (
            <div className={`banner-notice ${statusMsg.type === "ok" ? "banner-ok" : "banner-err"}`}>
              {statusMsg.text}
            </div>
          )}

          {pendingRestoreName && (
            <div className="banner-notice banner-warn" style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <div style={{ display: "flex", alignItems: "center", gap: 6, fontWeight: 600 }}>
                <ShieldAlert size={15} />
                Confirm Restore from '{pendingRestoreName}'
              </div>
              <div>
                Restoring replaces the current SQLite database and vault files. A pre-restore
                safety backup will be created automatically first.
              </div>
              <div style={{ display: "flex", gap: 8 }}>
                <button type="button" className="btn" onClick={() => setPendingRestoreName(null)}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn btn-primary"
                  onClick={handleConfirmRestore}
                  disabled={busy}
                >
                  Confirm Restore
                </button>
              </div>
            </div>
          )}

          {/* Backup & Restore */}
          <section className="card">
            <div className="card-head">
              <div className="card-title">Local Vault Backups (Zero Cloud)</div>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={handleCreateBackup}
                disabled={busy}
              >
                Create Backup Now
              </button>
            </div>
            {backups.length === 0 ? (
              <div className="card-body">No local backups created yet.</div>
            ) : (
              <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                {backups.map((b) => (
                  <div
                    key={b.backup_name}
                    style={{
                      display: "flex",
                      alignItems: "center",
                      justifyContent: "space-between",
                      gap: 8,
                      padding: "7px 10px",
                      borderRadius: 8,
                      border: "1px solid rgba(148,163,184,0.16)",
                      fontSize: 12,
                    }}
                  >
                    <div>
                      <div style={{ fontWeight: 600 }}>{b.backup_name}</div>
                      <div style={{ fontSize: 11, color: "#94a3b8" }}>
                        {b.note_count} notes · {b.file_count} files ·{" "}
                        {b.verified ? "Verified SHA-256" : "Unverified"}
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: 6 }}>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => handleVerifyBackup(b.backup_name)}
                        disabled={busy}
                      >
                        <CheckCircle2 size={12} /> Verify
                      </button>
                      <button
                        type="button"
                        className="btn btn-sm"
                        onClick={() => setPendingRestoreName(b.backup_name)}
                        disabled={busy}
                      >
                        <RotateCcw size={12} /> Restore
                      </button>
                    </div>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Import Markdown */}
          <section className="card">
            <div className="card-head">
              <div className="card-title">Import Markdown Notes</div>
            </div>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 10 }}>
              <label className="btn btn-sm" style={{ cursor: "pointer" }}>
                <Upload size={13} /> Import .md File(s)
                <input
                  type="file"
                  accept=".md,.markdown,.txt"
                  multiple
                  style={{ display: "none" }}
                  onChange={(e) => handleFilesSelected(e.target.files, false)}
                />
              </label>

              <label className="btn btn-sm" style={{ cursor: "pointer" }}>
                <FolderUp size={13} /> Import Folder
                <input
                  type="file"
                  multiple
                  {...({ webkitdirectory: "", directory: "" } as Record<string, string>)}
                  style={{ display: "none" }}
                  onChange={(e) => handleFilesSelected(e.target.files, true)}
                />
              </label>
            </div>
            {importReport && (
              <div style={{ fontSize: 11.5, color: "#94a3b8", maxHeight: 120, overflowY: "auto" }}>
                {importReport.items.map((it, idx) => (
                  <div key={idx} style={{ color: it.success ? "#34d399" : "#f87171" }}>
                    {it.source_filename}:{" "}
                    {it.success ? `Saved as ${it.saved_file_path}` : it.error}
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Export Markdown */}
          <section className="card">
            <div className="card-head">
              <div className="card-title">Export Markdown</div>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={busy || selectedExportIds.length === 0}
                  onClick={() => handleExport(selectedExportIds)}
                >
                  <Download size={12} /> Export Selected ({selectedExportIds.length})
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={busy || notes.length === 0}
                  onClick={() => handleExport(null)}
                >
                  <Download size={12} /> Export Complete Vault
                </button>
              </div>
            </div>
            <div style={{ maxHeight: 140, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
              {notes.map((n) => (
                <label
                  key={n.id}
                  style={{ display: "flex", alignItems: "center", gap: 8, fontSize: 12, cursor: "pointer" }}
                >
                  <input
                    type="checkbox"
                    checked={selectedExportIds.includes(n.id)}
                    onChange={() => toggleExportSelection(n.id)}
                  />
                  <span>{n.title}</span>
                  <span style={{ color: "#64748b", fontSize: 11 }}>({n.file_path})</span>
                </label>
              ))}
            </div>
          </section>
        </div>
      </div>
    </div>
  );
};
