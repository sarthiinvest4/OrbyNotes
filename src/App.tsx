import { useCallback, useEffect, useState } from "react";
import { Header } from "./components/Header";
import { NoteEditor, type SortDir, type SortField } from "./components/NoteEditor";
import { RelationshipsPanel } from "./components/RelationshipsPanel";
import { SearchModal } from "./components/SearchModal";
import { Sidebar, type NavSection } from "./components/Sidebar";
import { VaultToolsModal } from "./components/VaultToolsModal";
import { Home } from "./pages/Home";
import { AskAI } from "./pages/AskAI";
import { DigitalVault } from "./pages/DigitalVault";
import { Finance } from "./pages/Finance";
import { Knowledge } from "./pages/Knowledge";
import { Productivity } from "./pages/Productivity";
import { Scan } from "./pages/Scan";
import { Settings } from "./pages/Settings";
import { Study } from "./pages/Study";
import { SyncCenter } from "./pages/SyncCenter";
import { Voice } from "./pages/Voice";
import {
  isTauriRuntime,
  tauriApi,
  type DocumentRecord,
  type FolderRecord,
  type NoteRecord,
  type NoteRelationships,
  type NoteSummaryItem,
  type OcrStatus,
  type OllamaStatus,
  type RecordingRecord,
  type SystemStatus,
  type TagRecord,
  type WhisperStatus,
} from "./services/tauri";

export default function App() {
  const [section, setSection] = useState<NavSection>("home");
  const [systemStatus, setSystemStatus] = useState<SystemStatus | null>(null);
  const [ollamaStatus, setOllamaStatus] = useState<OllamaStatus | null>(null);
  const [whisperStatus, setWhisperStatus] = useState<WhisperStatus | null>(null);
  const [ocrStatus, setOcrStatus] = useState<OcrStatus | null>(null);

  const [notes, setNotes] = useState<NoteRecord[]>([]);
  const [folders, setFolders] = useState<FolderRecord[]>([]);
  const [tags, setTags] = useState<TagRecord[]>([]);
  const [selectedFolderId, setSelectedFolderId] = useState<string | null>(null);
  const [selectedTag, setSelectedTag] = useState<string | null>(null);
  const [sortBy, setSortBy] = useState<SortField>("updated_at");
  const [sortDir, setSortDir] = useState<SortDir>("desc");

  const [activeNote, setActiveNote] = useState<NoteRecord | null>(null);
  const [isDraft, setIsDraft] = useState(false);
  const [relationships, setRelationships] = useState<NoteRelationships | null>(null);
  const [orphanNotes, setOrphanNotes] = useState<NoteSummaryItem[]>([]);
  const [linkedDocuments, setLinkedDocuments] = useState<DocumentRecord[]>([]);
  const [linkedRecordings, setLinkedRecordings] = useState<RecordingRecord[]>([]);
  const [activeDocumentId, setActiveDocumentId] = useState<string | null>(null);
  const [activeRecordingId, setActiveRecordingId] = useState<string | null>(null);
  const [activeSeekMs, setActiveSeekMs] = useState<number | null>(null);

  const [distractionFree, setDistractionFree] = useState(false);
  const [sidebarCollapsed, setSidebarCollapsed] = useState(false);
  const [searchOpen, setSearchOpen] = useState(false);
  const [vaultToolsOpen, setVaultToolsOpen] = useState(false);
  const [folderToDelete, setFolderToDelete] = useState<FolderRecord | null>(null);
  const [moveTargetFolderId, setMoveTargetFolderId] = useState<string>("");

  const [refreshing, setRefreshing] = useState(false);
  const [runtimeError, setRuntimeError] = useState<string | null>(null);

  const loadRelationships = useCallback(async (noteId: string | null) => {
    if (!isTauriRuntime()) return;
    try {
      const orphans = await tauriApi.listOrphanNotes();
      setOrphanNotes(orphans);
      if (noteId) {
        const [rel, docs, recs] = await Promise.all([
          tauriApi.getNoteRelationships(noteId),
          tauriApi.getNoteLinkedDocuments(noteId).catch(() => []),
          tauriApi.getNoteLinkedRecordings(noteId).catch(() => []),
        ]);
        setRelationships(rel);
        setLinkedDocuments(docs);
        setLinkedRecordings(recs);
      } else {
        setRelationships(null);
        setLinkedDocuments([]);
        setLinkedRecordings([]);
      }
    } catch {
      setRelationships(null);
    }
  }, []);

  const loadWorkspaceData = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const filter =
      section === "home" || section === "all" || section === "recent" ? "all" : section;
    const effectiveSortBy = section === "recent" ? "updated_at" : sortBy;
    const effectiveSortDir = section === "recent" ? "desc" : sortDir;

    const [noteList, folderList, tagList, sys] = await Promise.all([
      tauriApi.queryNotes({
        filter,
        folderId: section === "folders" ? selectedFolderId : null,
        tagName: section === "tags" ? selectedTag : null,
        sortBy: effectiveSortBy,
        sortDir: effectiveSortDir,
        limit: 150,
        offset: 0,
      }),
      tauriApi.listFolders(),
      tauriApi.listTags(),
      tauriApi.getSystemStatus(),
    ]);

    setNotes(noteList);
    setFolders(folderList);
    setTags(tagList);
    setSystemStatus(sys);

    setActiveNote((prev) => {
      if (isDraft) return prev;
      if (prev) {
        const match = noteList.find((n) => n.id === prev.id);
        if (match) return match;
      }
      return noteList[0] ?? null;
    });
  }, [section, selectedFolderId, selectedTag, sortBy, sortDir, isDraft]);

  const loadAllDiagnostics = useCallback(async () => {
    if (!isTauriRuntime()) {
      setRuntimeError(
        "Running in browser preview without Tauri desktop shell. Launch with `npm run tauri dev` to enable Rust SQLite, vault storage, FTS5 search, backups, Ollama, Whisper, and OCR."
      );
      return;
    }

    setRefreshing(true);
    setRuntimeError(null);
    try {
      const [ollama, whisper, ocr] = await Promise.all([
        tauriApi.checkOllamaStatus(),
        tauriApi.checkWhisperStatus(),
        tauriApi.checkOcrStatus(),
      ]);
      setOllamaStatus(ollama);
      setWhisperStatus(whisper);
      setOcrStatus(ocr);
      await loadWorkspaceData();
    } catch (err) {
      setRuntimeError(err instanceof Error ? err.message : String(err));
    } finally {
      setRefreshing(false);
    }
  }, [loadWorkspaceData]);

  useEffect(() => {
    loadAllDiagnostics();
  }, [loadAllDiagnostics]);

  useEffect(() => {
    loadWorkspaceData().catch((err) =>
      setRuntimeError(err instanceof Error ? err.message : String(err))
    );
  }, [loadWorkspaceData]);

  useEffect(() => {
    void loadRelationships(!isDraft && activeNote ? activeNote.id : null);
  }, [activeNote?.id, isDraft, loadRelationships]);

  // Global Ctrl+K / Cmd+K shortcut for FTS5 Search modal
  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") {
        e.preventDefault();
        setSearchOpen((v) => !v);
      } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
        e.preventDefault();
        setSidebarCollapsed((v) => !v);
      } else if (e.key === "Escape") {
        setSearchOpen(false);
        setVaultToolsOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, []);

  const handleCreateNewNote = () => {
    if (section === "home" || section === "trash" || section === "archived") {
      setSection("all");
    }
    setIsDraft(true);
    setActiveNote(null);
  };

  const handleOpenNote = (note: NoteRecord) => {
    if (section === "home") {
      setSection("all");
    }
    setIsDraft(false);
    setActiveNote(note);
  };

  const handleOpenNoteById = async (noteId: string) => {
    const note = await tauriApi.getNote(noteId);
    if (section === "home" || section === "trash" || section === "archived") {
      setSection("all");
    }
    setIsDraft(false);
    setActiveNote(note);
    await loadRelationships(note.id);
  };

  const handleOpenNoteByTitle = async (title: string) => {
    const existing = notes.find((n) => n.title.toLowerCase() === title.toLowerCase());
    if (existing) {
      handleOpenNote(existing);
      return;
    }
    const hits = await tauriApi.searchNotes({ query: title, titleOnly: true, exactPhrase: true, limit: 5 });
    const exactHit = hits.find((h) => h.title.toLowerCase() === title.toLowerCase());
    if (exactHit) {
      await handleOpenNoteById(exactHit.note_id);
      return;
    }
    if (window.confirm(`Note "[[${title}]]" does not exist yet. Create it now?`)) {
      const created = await tauriApi.saveNote({
        title,
        content: `# ${title}\n\n`,
      });
      setSection("all");
      setIsDraft(false);
      setActiveNote(created.note);
      await loadWorkspaceData();
      await loadRelationships(created.note.id);
    }
  };

  const handleNotePersisted = async (saved: NoteRecord) => {
    setIsDraft(false);
    setActiveNote(saved);
    await loadWorkspaceData();
    await loadRelationships(saved.id);
  };

  const handleConfirmDeleteFolder = async () => {
    if (!folderToDelete) return;
    await tauriApi.deleteFolder(
      folderToDelete.id,
      moveTargetFolderId || null,
      true
    );
    if (selectedFolderId === folderToDelete.id) {
      setSelectedFolderId(null);
    }
    setFolderToDelete(null);
    setMoveTargetFolderId("");
    await loadWorkspaceData();
  };

  const sectionLabelMap: Record<NavSection, string> = {
    home: "Dashboard",
    all: "All Notes",
    recent: "Recent Notes",
    favorites: "Favorites",
    folders: "Folders",
    tags: selectedTag ? `Tag: #${selectedTag}` : "Tags",
    archived: "Archived Notes",
    trash: "Trash",
    scan: "Document Scanner & OCR",
    voice: "Voice",
    ask: "Ask AI",
    flashcards: "Smart Study & Flashcards",
    knowledge: "Knowledge Graph & PKM",
    productivity: "Productivity, Tasks & Calendar",
    finance: "Personal Finance & Budgeting",
    vault: "Personal Digital Vault",
    sync: "End-to-End Encrypted Sync Center",
    settings: "Settings",
  };

  return (
    <div className="app-shell">
      {!distractionFree && (
        <Sidebar
          active={section}
          collapsed={sidebarCollapsed}
          onToggleCollapse={() => setSidebarCollapsed((v) => !v)}
          folders={folders}
          selectedFolderId={selectedFolderId}
          tags={tags}
          selectedTag={selectedTag}
          onSelect={(next) => {
            setSection(next);
            setIsDraft(false);
          }}
          onSelectFolder={setSelectedFolderId}
          onSelectTag={setSelectedTag}
          onCreateFolder={async (name, parentId) => {
            await tauriApi.createFolder(name, parentId);
            await loadWorkspaceData();
          }}
          onRenameFolder={async (fid, name) => {
            await tauriApi.renameFolder(fid, name);
            await loadWorkspaceData();
          }}
          onDeleteFolder={(folder) => {
            setFolderToDelete(folder);
            setMoveTargetFolderId(folder.parent_id ?? "");
          }}
          onOpenSearch={() => setSearchOpen(true)}
          onOpenVaultTools={() => setVaultToolsOpen(true)}
        />
      )}

      <div className="main-column">
        {!distractionFree && (
          <Header
            title={sectionLabelMap[section]}
            offlineMode={systemStatus?.offline_mode ?? true}
            onCreateNote={handleCreateNewNote}
            onOpenSearch={() => setSearchOpen(true)}
            onOpenVaultTools={() => setVaultToolsOpen(true)}
            onRefresh={loadAllDiagnostics}
            refreshing={refreshing}
          />
        )}

        {section === "home" ? (
          <Home
            systemStatus={systemStatus}
            ollamaStatus={ollamaStatus}
            whisperStatus={whisperStatus}
            ocrStatus={ocrStatus}
            notes={notes}
            runtimeError={runtimeError}
            onCreateNote={handleCreateNewNote}
            onOpenNote={handleOpenNote}
            onNavigate={(next) => setSection(next)}
          />
        ) : section === "scan" ? (
          <Scan
            ocrStatus={ocrStatus}
            notes={notes}
            initialDocumentId={activeDocumentId}
            onRefreshDiagnostics={loadAllDiagnostics}
            onNoteCreatedOrUpdated={async (savedNote) => {
              await loadWorkspaceData();
              await loadRelationships(savedNote.id);
            }}
          />
        ) : section === "voice" ? (
          <Voice
            whisperStatus={whisperStatus}
            notes={notes}
            initialRecordingId={activeRecordingId}
            initialSeekMs={activeSeekMs}
            onRefreshDiagnostics={loadAllDiagnostics}
            onNoteCreatedOrUpdated={async (savedNote) => {
              await loadWorkspaceData();
              await loadRelationships(savedNote.id);
            }}
          />
        ) : section === "ask" ? (
          <AskAI
            ollamaStatus={ollamaStatus}
            folders={folders}
            tags={tags}
            onRefreshDiagnostics={loadAllDiagnostics}
            onOpenNoteId={(nid) => void handleOpenNoteById(nid)}
            onOpenDocumentId={(docId) => {
              setActiveDocumentId(docId);
              setSection("scan");
            }}
            onOpenRecording={(recId, startMs) => {
              setActiveRecordingId(recId);
              setActiveSeekMs(startMs);
              setSection("voice");
            }}
            onSaveDraftAsNote={async (draftTitle, draftContent) => {
              const saved = await tauriApi.saveNote({
                title: draftTitle,
                content: draftContent,
              });
              await loadWorkspaceData();
              return saved.note;
            }}
          />
        ) : section === "flashcards" ? (
          <Study
            notes={notes}
            folders={folders}
            ollamaStatus={ollamaStatus}
            onOpenNoteId={(nid) => void handleOpenNoteById(nid)}
            onSaveDraftAsNote={async (draftTitle, draftContent) => {
              const saved = await tauriApi.saveNote({
                title: draftTitle,
                content: draftContent,
              });
              await loadWorkspaceData();
              return saved.note;
            }}
          />
        ) : section === "knowledge" ? (
          <Knowledge
            notes={notes}
            onOpenNoteId={(nid) => void handleOpenNoteById(nid)}
            onOpenDocumentId={(docId) => {
              setActiveDocumentId(docId);
              setSection("scan");
            }}
          />
        ) : section === "productivity" ? (
          <Productivity
            notes={notes}
            onOpenNoteId={(nid) => void handleOpenNoteById(nid)}
          />
        ) : section === "finance" ? (
          <Finance />
        ) : section === "vault" ? (
          <DigitalVault />
        ) : section === "sync" ? (
          <SyncCenter />
        ) : section === "settings" ? (
          <Settings
            systemStatus={systemStatus}
            ollamaStatus={ollamaStatus}
            whisperStatus={whisperStatus}
            ocrStatus={ocrStatus}
            onOpenSync={() => setSection("sync")}
            onOpenVaultTools={() => setVaultToolsOpen(true)}
            onOpenAskAi={() => setSection("ask")}
          />
        ) : (
          <div className="workspace-3col">
            <NoteEditor
              notes={notes}
              activeNote={activeNote}
              folders={folders}
              isDraft={isDraft}
              isTrashView={section === "trash"}
              isArchivedView={section === "archived"}
              sortBy={sortBy}
              sortDir={sortDir}
              distractionFree={distractionFree}
              onChangeSort={(f, d) => {
                setSortBy(f);
                setSortDir(d);
              }}
              onToggleDistractionFree={() => setDistractionFree((v) => !v)}
              onSelectNote={handleOpenNote}
              onNewDraft={handleCreateNewNote}
              onNotePersisted={handleNotePersisted}
              onOpenNoteByTitle={handleOpenNoteByTitle}
              onToggleFavorite={async (id) => {
                const updated = await tauriApi.toggleFavorite(id);
                setActiveNote(updated);
                await loadWorkspaceData();
              }}
              onSetArchived={async (id, archived) => {
                await tauriApi.setArchived(id, archived);
                setActiveNote(null);
                await loadWorkspaceData();
              }}
              onMoveToFolder={async (noteId, fid) => {
                const updated = await tauriApi.moveNoteToFolder(noteId, fid);
                setActiveNote(updated);
                await loadWorkspaceData();
              }}
              onAssignTag={async (noteId, tagName) => {
                const updated = await tauriApi.assignTagToNote(noteId, tagName);
                setActiveNote(updated);
                await loadWorkspaceData();
                await loadRelationships(updated.id);
              }}
              onRemoveTag={async (noteId, tagName) => {
                const updated = await tauriApi.removeTagFromNote(noteId, tagName);
                setActiveNote(updated);
                await loadWorkspaceData();
                await loadRelationships(updated.id);
              }}
              onRenameWithLinks={async (noteId, newTitle) => {
                const res = await tauriApi.renameNote(noteId, newTitle);
                setActiveNote(res.note);
                await loadWorkspaceData();
                await loadRelationships(res.note.id);
              }}
              onSoftDelete={async (id) => {
                await tauriApi.deleteNote(id);
                setActiveNote(null);
                await loadWorkspaceData();
              }}
              onRestore={async (id) => {
                const restored = await tauriApi.restoreNote(id);
                setSection("all");
                setActiveNote(restored);
                await loadWorkspaceData();
              }}
              onPermanentDelete={async (id) => {
                if (window.confirm("Permanently delete this note and remove its file from vault/? This cannot be undone.")) {
                  await tauriApi.permanentDeleteNote(id, true);
                  setActiveNote(null);
                  await loadWorkspaceData();
                }
              }}
              onExportSingle={async (id) => {
                const rep = await tauriApi.exportNotes([id]);
                if (rep.files.length > 0) {
                  const blob = new Blob([rep.files[0].content], {
                    type: "text/markdown;charset=utf-8",
                  });
                  const url = URL.createObjectURL(blob);
                  const a = document.createElement("a");
                  a.href = url;
                  a.download = rep.files[0].filename;
                  a.click();
                  URL.revokeObjectURL(url);
                }
              }}
            />

            {!distractionFree && (
              <RelationshipsPanel
                note={!isDraft ? activeNote : null}
                relationships={relationships}
                orphanNotes={orphanNotes}
                linkedDocuments={linkedDocuments}
                linkedRecordings={linkedRecordings}
                onOpenNoteById={(id) => void handleOpenNoteById(id)}
                onCreateFromBrokenLink={(t) => void handleOpenNoteByTitle(t)}
                onOpenDocumentId={(docId) => {
                  setActiveDocumentId(docId);
                  setSection("scan");
                }}
                onOpenRecordingId={(recId) => {
                  setActiveRecordingId(recId);
                  setActiveSeekMs(null);
                  setSection("voice");
                }}
              />
            )}
          </div>
        )}
      </div>

      {/* Safe Folder Deletion Modal (moves notes safely instead of deleting them) */}
      {folderToDelete && (
        <div className="modal-backdrop" onClick={() => setFolderToDelete(null)}>
          <div className="modal-card" style={{ width: 460 }} onClick={(e) => e.stopPropagation()}>
            <div className="modal-header">
              <strong>Delete Folder "{folderToDelete.name}"</strong>
            </div>
            <div className="modal-body">
              <div style={{ fontSize: 13, color: "#cbd5e1" }}>
                Deleting this folder will <strong>never delete its notes</strong>. Choose where to
                move any notes inside "{folderToDelete.name}":
              </div>
              <select
                className="input-control"
                value={moveTargetFolderId}
                onChange={(e) => setMoveTargetFolderId(e.target.value)}
              >
                <option value="">Root (No folder)</option>
                {folders
                  .filter((f) => f.id !== folderToDelete.id)
                  .map((f) => (
                    <option key={f.id} value={f.id}>
                      {f.name}
                    </option>
                  ))}
              </select>
              <div style={{ display: "flex", justifyContent: "flex-end", gap: 8 }}>
                <button type="button" className="btn" onClick={() => setFolderToDelete(null)}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn btn-danger"
                  onClick={() => void handleConfirmDeleteFolder()}
                >
                  Confirm Delete Folder
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      <SearchModal
        open={searchOpen}
        folders={folders}
        tags={tags}
        onClose={() => setSearchOpen(false)}
        onSelectNoteId={(id) => void handleOpenNoteById(id)}
        onSelectDocumentId={(docId) => {
          setActiveDocumentId(docId);
          setSection("scan");
        }}
        onSelectRecording={(recId, startMs) => {
          setActiveRecordingId(recId);
          setActiveSeekMs(startMs);
          setSection("voice");
        }}
      />

      <VaultToolsModal
        open={vaultToolsOpen}
        notes={notes}
        onClose={() => setVaultToolsOpen(false)}
        onVaultUpdated={loadWorkspaceData}
      />
    </div>
  );
}
