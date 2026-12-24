import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import ReactMarkdown from "react-markdown";
import remarkGfm from "remark-gfm";
import {
  AlertTriangle,
  Archive,
  Bold,
  CheckCircle2,
  CheckSquare,
  Code,
  Columns,
  Download,
  Eye,
  FilePlus2,
  Heading1,
  Heading2,
  Heading3,
  Image as ImageIcon,
  Italic,
  Link2,
  List,
  ListOrdered,
  Maximize2,
  Minimize2,
  PenLine,
  Quote,
  RotateCcw,
  Save,
  Star,
  Table,
  Trash2,
  X,
} from "lucide-react";
import {
  tauriApi,
  type FolderRecord,
  type NoteRecord,
  type NoteSummaryItem,
} from "../services/tauri";

export type SortField = "updated_at" | "created_at" | "title";
export type SortDir = "asc" | "desc";
type ViewMode = "split" | "edit" | "preview";

interface NoteEditorProps {
  notes: NoteRecord[];
  activeNote: NoteRecord | null;
  folders: FolderRecord[];
  isDraft: boolean;
  isTrashView: boolean;
  isArchivedView: boolean;
  sortBy: SortField;
  sortDir: SortDir;
  distractionFree: boolean;
  onChangeSort: (field: SortField, dir: SortDir) => void;
  onToggleDistractionFree: () => void;
  onSelectNote: (note: NoteRecord) => void;
  onNewDraft: () => void;
  onNotePersisted: (note: NoteRecord) => Promise<void>;
  onOpenNoteByTitle: (title: string) => Promise<void>;
  onToggleFavorite: (id: string) => Promise<void>;
  onSetArchived: (id: string, archived: boolean) => Promise<void>;
  onMoveToFolder: (noteId: string, folderId: string | null) => Promise<void>;
  onAssignTag: (noteId: string, tag: string) => Promise<void>;
  onRemoveTag: (noteId: string, tag: string) => Promise<void>;
  onRenameWithLinks: (noteId: string, newTitle: string) => Promise<void>;
  onSoftDelete: (id: string) => Promise<void>;
  onRestore: (id: string) => Promise<void>;
  onPermanentDelete: (id: string) => Promise<void>;
  onExportSingle: (id: string) => Promise<void>;
}

/** Convert [[Note Title]] syntax into safe markdown links for live preview without mutating raw text */
function preprocessWikiLinks(markdown: string): string {
  return markdown.replace(
    /\[\[([^\]|#]+)(?:#([^\]|]+))?(?:\|([^\]]+))?\]\]/g,
    (_m, target: string, _heading: string, alias: string) => {
      const label = (alias || target).trim();
      const encoded = encodeURIComponent(target.trim());
      return `[${label}](wikilink://${encoded})`;
    }
  );
}

export const NoteEditor: React.FC<NoteEditorProps> = ({
  notes,
  activeNote,
  folders,
  isDraft,
  isTrashView,
  isArchivedView,
  sortBy,
  sortDir,
  distractionFree,
  onChangeSort,
  onToggleDistractionFree,
  onSelectNote,
  onNewDraft,
  onNotePersisted,
  onOpenNoteByTitle,
  onToggleFavorite,
  onSetArchived,
  onMoveToFolder,
  onAssignTag,
  onRemoveTag,
  onRenameWithLinks,
  onSoftDelete,
  onRestore,
  onPermanentDelete,
  onExportSingle,
}) => {
  const [viewMode, setViewMode] = useState<ViewMode>("split");
  const [title, setTitle] = useState("");
  const [content, setContent] = useState("");
  const [folderId, setFolderId] = useState<string>("");
  const [targetFilename, setTargetFilename] = useState("");
  const [tagInput, setTagInput] = useState("");
  const [saveState, setSaveState] = useState<"saved" | "saving" | "dirty" | "error">("saved");
  const [lastSavedAt, setLastSavedAt] = useState<string | null>(null);
  const [feedback, setFeedback] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);
  const [pendingOverwrite, setPendingOverwrite] = useState(false);

  // Wiki-link autocomplete state
  const [wikiQuery, setWikiQuery] = useState<string | null>(null);
  const [wikiTriggerPos, setWikiTriggerPos] = useState<number>(-1);
  const [wikiSuggestions, setWikiSuggestions] = useState<NoteSummaryItem[]>([]);

  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const stableIdRef = useRef<string | null>(null);
  const lastSavedSnapshotRef = useRef<{ title: string; content: string; folderId: string }>({
    title: "",
    content: "",
    folderId: "",
  });
  const latestDraftRef = useRef<{ title: string; content: string; folderId: string; filename: string }>({
    title: "",
    content: "",
    folderId: "",
    filename: "",
  });
  const debounceTimerRef = useRef<number | null>(null);
  const inFlightRef = useRef(false);
  const queuedSaveRef = useRef(false);

  // Load selected note or clean draft into editor state
  useEffect(() => {
    if (debounceTimerRef.current) {
      window.clearTimeout(debounceTimerRef.current);
      debounceTimerRef.current = null;
    }
    setPendingOverwrite(false);
    setFeedback(null);
    setWikiQuery(null);

    if (isDraft) {
      stableIdRef.current = null;
      setTitle("");
      setContent("");
      setFolderId("");
      setTargetFilename("");
      lastSavedSnapshotRef.current = { title: "", content: "", folderId: "" };
      latestDraftRef.current = { title: "", content: "", folderId: "", filename: "" };
      setSaveState("saved");
      setLastSavedAt(null);
    } else if (activeNote) {
      const fid = activeNote.folder_id ?? "";
      stableIdRef.current = activeNote.id;
      setTitle(activeNote.title);
      setContent(activeNote.content);
      setFolderId(fid);
      setTargetFilename(activeNote.file_path);
      lastSavedSnapshotRef.current = {
        title: activeNote.title,
        content: activeNote.content,
        folderId: fid,
      };
      latestDraftRef.current = {
        title: activeNote.title,
        content: activeNote.content,
        folderId: fid,
        filename: activeNote.file_path,
      };
      setSaveState("saved");
      setLastSavedAt(activeNote.updated_at);
    }
  }, [activeNote?.id, isDraft]);

  // Keep latestDraftRef synchronized for blur / shutdown / serialized saves
  useEffect(() => {
    latestDraftRef.current = {
      title,
      content,
      folderId,
      filename: targetFilename,
    };
  }, [title, content, folderId, targetFilename]);

  const executeSave = useCallback(
    async (confirmOverwrite = false, manualTrigger = false) => {
      const draft = latestDraftRef.current;
      const snap = lastSavedSnapshotRef.current;
      const isNewUneditedDraft =
        stableIdRef.current === null &&
        !draft.title.trim() &&
        !draft.content.trim() &&
        !manualTrigger;

      if (isNewUneditedDraft) {
        return;
      }

      if (
        !confirmOverwrite &&
        !manualTrigger &&
        stableIdRef.current !== null &&
        draft.title === snap.title &&
        draft.content === snap.content &&
        draft.folderId === snap.folderId
      ) {
        setSaveState("saved");
        return;
      }

      if (inFlightRef.current) {
        queuedSaveRef.current = true;
        return;
      }

      inFlightRef.current = true;
      setSaveState("saving");

      try {
        const res = await tauriApi.saveNote({
          id: stableIdRef.current,
          title: draft.title,
          content: draft.content,
          folderId: draft.folderId || null,
          targetFilename: stableIdRef.current ? null : draft.filename.trim() || null,
          confirmOverwrite,
        });

        // Lock in stable ID immediately so subsequent autosaves NEVER duplicate the note
        stableIdRef.current = res.note.id;
        lastSavedSnapshotRef.current = {
          title: res.note.title,
          content: res.note.content,
          folderId: res.note.folder_id ?? "",
        };
        setPendingOverwrite(false);
        setSaveState("saved");
        setLastSavedAt(res.note.updated_at);
        if (manualTrigger && !res.unchanged) {
          setFeedback({ type: "ok", text: `${res.message} (${res.note.file_path})` });
        }
        await onNotePersisted(res.note);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        if (msg.startsWith("OVERWRITE_CONFIRMATION_REQUIRED:")) {
          setPendingOverwrite(true);
          setSaveState("dirty");
          setFeedback({
            type: "warn",
            text: msg.replace("OVERWRITE_CONFIRMATION_REQUIRED:", "").trim(),
          });
        } else {
          setSaveState("error");
          setFeedback({ type: "err", text: msg });
        }
      } finally {
        inFlightRef.current = false;
        if (queuedSaveRef.current) {
          queuedSaveRef.current = false;
          void executeSave(false, false);
        }
      }
    },
    [onNotePersisted]
  );

  // Debounced autosave (950ms after typing stops)
  const scheduleAutosave = useCallback(() => {
    if (isTrashView) return;
    setSaveState("dirty");
    if (debounceTimerRef.current) {
      window.clearTimeout(debounceTimerRef.current);
    }
    debounceTimerRef.current = window.setTimeout(() => {
      debounceTimerRef.current = null;
      void executeSave(false, false);
    }, 950);
  }, [executeSave, isTrashView]);

  // Warn / flush on window unload when dirty
  useEffect(() => {
    const onBeforeUnload = (e: BeforeUnloadEvent) => {
      if (saveState === "dirty" || saveState === "saving") {
        void executeSave(false, false);
        e.preventDefault();
        e.returnValue = "";
      }
    };
    window.addEventListener("beforeunload", onBeforeUnload);
    return () => window.removeEventListener("beforeunload", onBeforeUnload);
  }, [saveState, executeSave]);

  // Fetch wiki-link autocomplete suggestions
  useEffect(() => {
    if (wikiQuery === null) {
      setWikiSuggestions([]);
      return;
    }
    const timer = window.setTimeout(() => {
      tauriApi
        .autocompleteNoteTitles(wikiQuery)
        .then((items) => setWikiSuggestions(items.filter((i) => i.id !== stableIdRef.current)))
        .catch(() => setWikiSuggestions([]));
    }, 120);
    return () => window.clearTimeout(timer);
  }, [wikiQuery]);

  const wordCount = useMemo(() => {
    const t = content.trim();
    return t ? t.split(/\s+/).length : 0;
  }, [content]);

  const readingMinutes = useMemo(() => {
    if (wordCount === 0) return 0;
    return Math.max(1, Math.ceil(wordCount / 200));
  }, [wordCount]);

  const insertSnippet = (before: string, after = "", placeholder = "") => {
    const el = textareaRef.current;
    if (!el) return;
    const start = el.selectionStart ?? content.length;
    const end = el.selectionEnd ?? content.length;
    const selected = content.slice(start, end) || placeholder;
    const updated = content.slice(0, start) + before + selected + after + content.slice(end);
    setContent(updated);
    scheduleAutosave();
    requestAnimationFrame(() => {
      el.focus();
      const cursorPos = start + before.length + selected.length;
      el.setSelectionRange(cursorPos, cursorPos);
    });
  };

  const handleEditorKeyDown = (e: React.KeyboardEvent<HTMLTextAreaElement>) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "b") {
      e.preventDefault();
      insertSnippet("**", "**", "bold text");
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "i") {
      e.preventDefault();
      insertSnippet("*", "*", "italic text");
    } else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "s") {
      e.preventDefault();
      void executeSave(false, true);
    } else if (e.key === "Tab") {
      e.preventDefault();
      insertSnippet("  ");
    }
  };

  const handleContentChange = (val: string, cursorPos: number | null) => {
    setContent(val);
    scheduleAutosave();

    const pos = cursorPos ?? val.length;
    const before = val.slice(0, pos);
    const openIdx = before.lastIndexOf("[[");
    const closeIdx = before.lastIndexOf("]]");
    if (openIdx !== -1 && openIdx > closeIdx) {
      const candidate = before.slice(openIdx + 2);
      if (!candidate.includes("\n")) {
        setWikiTriggerPos(openIdx);
        setWikiQuery(candidate);
        return;
      }
    }
    setWikiQuery(null);
    setWikiTriggerPos(-1);
  };

  const insertAutocompleteLink = (targetTitle: string) => {
    const el = textareaRef.current;
    if (!el || wikiTriggerPos < 0) return;
    const cursor = el.selectionStart ?? content.length;
    const next = content.slice(0, wikiTriggerPos) + `[[${targetTitle}]]` + content.slice(cursor);
    setContent(next);
    setWikiQuery(null);
    setWikiTriggerPos(-1);
    scheduleAutosave();
    requestAnimationFrame(() => el.focus());
  };

  const renderedPreview = useMemo(() => preprocessWikiLinks(content), [content]);

  const saveLabel =
    saveState === "saving"
      ? "Saving..."
      : saveState === "dirty"
      ? "Unsaved changes"
      : saveState === "error"
      ? "Save error"
      : "Saved";

  return (
    <div className="workspace-3col">
      {/* Note List Pane */}
      {!distractionFree && (
        <aside className="notes-list-pane">
          <div style={{ display: "flex", gap: 6 }}>
            <button
              type="button"
              className="btn btn-primary"
              style={{ flex: 1, justifyContent: "center" }}
              onClick={onNewDraft}
            >
              <FilePlus2 size={14} /> New Note
            </button>
          </div>

          <div style={{ display: "flex", gap: 6 }}>
            <select
              className="input-control"
              style={{ flex: 1 }}
              value={sortBy}
              onChange={(e) => onChangeSort(e.target.value as SortField, sortDir)}
              aria-label="Sort notes by"
            >
              <option value="updated_at">Sort: Updated</option>
              <option value="created_at">Sort: Created</option>
              <option value="title">Sort: Title (A-Z)</option>
            </select>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => onChangeSort(sortBy, sortDir === "desc" ? "asc" : "desc")}
              title="Toggle sort direction"
            >
              {sortDir === "desc" ? "↓" : "↑"}
            </button>
          </div>

          {notes.length === 0 ? (
            <div style={{ fontSize: 12, color: "#64748b", padding: "14px 4px" }}>
              No notes in this view. Click <strong>New Note</strong> to start writing.
            </div>
          ) : (
            notes.map((n) => {
              const selected = !isDraft && activeNote?.id === n.id;
              return (
                <button
                  key={n.id}
                  type="button"
                  onClick={() => onSelectNote(n)}
                  className={`note-list-item ${selected ? "active" : ""}`}
                >
                  <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 6 }}>
                    <span
                      style={{
                        fontSize: 13,
                        fontWeight: 600,
                        overflow: "hidden",
                        textOverflow: "ellipsis",
                        whiteSpace: "nowrap",
                      }}
                    >
                      {n.title || "Untitled Note"}
                    </span>
                    {n.is_favorite && <Star size={12} color="#fbbf24" />}
                  </div>
                  <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 2 }}>
                    {n.word_count} words · {n.file_path}
                  </div>
                </button>
              );
            })
          )}
        </aside>
      )}

      {/* Main Editor + Preview Pane */}
      <section className="editor-pane">
        {/* Formatting & View Toolbar */}
        <div className="editor-toolbar">
          <div className="toolbar-group">
            <button type="button" className="tool-btn" title="Heading 1" onClick={() => insertSnippet("# ", "", "Heading 1")}>
              <Heading1 size={14} />
            </button>
            <button type="button" className="tool-btn" title="Heading 2" onClick={() => insertSnippet("## ", "", "Heading 2")}>
              <Heading2 size={14} />
            </button>
            <button type="button" className="tool-btn" title="Heading 3" onClick={() => insertSnippet("### ", "", "Heading 3")}>
              <Heading3 size={14} />
            </button>
            <button type="button" className="tool-btn" title="Bold (Ctrl+B)" onClick={() => insertSnippet("**", "**", "bold")}>
              <Bold size={14} />
            </button>
            <button type="button" className="tool-btn" title="Italic (Ctrl+I)" onClick={() => insertSnippet("*", "*", "italic")}>
              <Italic size={14} />
            </button>
            <button type="button" className="tool-btn" title="Bullet List" onClick={() => insertSnippet("- ", "", "List item")}>
              <List size={14} />
            </button>
            <button type="button" className="tool-btn" title="Numbered List" onClick={() => insertSnippet("1. ", "", "Step one")}>
              <ListOrdered size={14} />
            </button>
            <button type="button" className="tool-btn" title="Checklist" onClick={() => insertSnippet("- [ ] ", "", "Task")}>
              <CheckSquare size={14} />
            </button>
            <button type="button" className="tool-btn" title="Code Block" onClick={() => insertSnippet("```\n", "\n```", "code")}>
              <Code size={14} />
            </button>
            <button
              type="button"
              className="tool-btn"
              title="Table"
              onClick={() => insertSnippet("\n| Column 1 | Column 2 |\n| --- | --- |\n| Value A | Value B |\n")}
            >
              <Table size={14} />
            </button>
            <button type="button" className="tool-btn" title="Blockquote" onClick={() => insertSnippet("> ", "", "Quote")}>
              <Quote size={14} />
            </button>
            <button type="button" className="tool-btn" title="Link" onClick={() => insertSnippet("[", "](https://example.com)", "link text")}>
              <Link2 size={14} />
            </button>
            <button type="button" className="tool-btn" title="Image reference" onClick={() => insertSnippet("![", "](./image.png)", "alt text")}>
              <ImageIcon size={14} />
            </button>
            <button type="button" className="tool-btn" title="Insert [[Wiki Link]]" onClick={() => insertSnippet("[[", "]]", "Note Title")}>
              [[Link]]
            </button>
          </div>

          <div className="toolbar-group">
            <button
              type="button"
              className={`tool-btn ${viewMode === "edit" ? "active" : ""}`}
              onClick={() => setViewMode("edit")}
              title="Editor only"
            >
              <PenLine size={13} />
            </button>
            <button
              type="button"
              className={`tool-btn ${viewMode === "split" ? "active" : ""}`}
              onClick={() => setViewMode("split")}
              title="Split editor & preview"
            >
              <Columns size={13} />
            </button>
            <button
              type="button"
              className={`tool-btn ${viewMode === "preview" ? "active" : ""}`}
              onClick={() => setViewMode("preview")}
              title="Preview only"
            >
              <Eye size={13} />
            </button>
            <button
              type="button"
              className="tool-btn"
              onClick={onToggleDistractionFree}
              title={distractionFree ? "Exit distraction-free mode" : "Distraction-free writing mode"}
            >
              {distractionFree ? <Minimize2 size={14} /> : <Maximize2 size={14} />}
            </button>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={() => void executeSave(false, true)}
              disabled={saveState === "saving" || isTrashView}
            >
              <Save size={13} /> Save
            </button>
          </div>
        </div>

        {/* Title, Folder, Tags & Organization Controls */}
        <div className="editor-meta-strip">
          <div style={{ flex: 1, minWidth: 220, display: "flex", alignItems: "center", gap: 8 }}>
            <input
              type="text"
              className="input-title"
              value={title}
              disabled={isTrashView}
              onChange={(e) => {
                setTitle(e.target.value);
                scheduleAutosave();
              }}
              onBlur={() => void executeSave(false, false)}
              placeholder="Note title (empty defaults to Untitled Note)"
            />
            {!isDraft && activeNote && !isTrashView && (
              <button
                type="button"
                className="btn btn-sm"
                title="Rename note and update [[wiki-links]] across vault"
                onClick={async () => {
                  const next = window.prompt(
                    "Rename note (updates incoming [[wiki-links]] safely):",
                    title
                  );
                  if (next && next.trim() && next.trim() !== title.trim()) {
                    await onRenameWithLinks(activeNote.id, next.trim());
                  }
                }}
              >
                Rename + Links
              </button>
            )}
          </div>

          <div style={{ display: "flex", flexWrap: "wrap", alignItems: "center", gap: 6 }}>
            <select
              className="input-control"
              value={folderId}
              disabled={isTrashView}
              onChange={async (e) => {
                const nextFid = e.target.value;
                setFolderId(nextFid);
                if (!isDraft && activeNote) {
                  await onMoveToFolder(activeNote.id, nextFid || null);
                } else {
                  scheduleAutosave();
                }
              }}
              aria-label="Note folder"
            >
              <option value="">Folder: Root</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  Folder: {f.name}
                </option>
              ))}
            </select>

            {isDraft && (
              <input
                type="text"
                className="input-control"
                style={{ width: 160 }}
                value={targetFilename}
                onChange={(e) => setTargetFilename(e.target.value)}
                placeholder="Auto filename.md"
              />
            )}

            {!isDraft && activeNote && !isTrashView && (
              <>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void onToggleFavorite(activeNote.id)}
                  title="Toggle Favorite"
                >
                  <Star size={13} color={activeNote.is_favorite ? "#fbbf24" : "#94a3b8"} />
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void onSetArchived(activeNote.id, !activeNote.is_archived)}
                  title={isArchivedView || activeNote.is_archived ? "Unarchive" : "Archive"}
                >
                  <Archive size={13} />
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => void onExportSingle(activeNote.id)}
                  title="Export note as Markdown"
                >
                  <Download size={13} />
                </button>
                <button
                  type="button"
                  className="btn btn-sm btn-danger"
                  onClick={() => void onSoftDelete(activeNote.id)}
                  title="Move to Trash"
                >
                  <Trash2 size={13} />
                </button>
              </>
            )}

            {!isDraft && activeNote && isTrashView && (
              <>
                <button
                  type="button"
                  className="btn btn-sm btn-primary"
                  onClick={() => void onRestore(activeNote.id)}
                >
                  <RotateCcw size={13} /> Restore
                </button>
                <button
                  type="button"
                  className="btn btn-sm btn-danger"
                  onClick={() => void onPermanentDelete(activeNote.id)}
                >
                  <Trash2 size={13} /> Delete Forever
                </button>
              </>
            )}
          </div>
        </div>

        {/* Tags Bar */}
        {!isDraft && activeNote && (
          <div
            style={{
              display: "flex",
              flexWrap: "wrap",
              alignItems: "center",
              gap: 6,
              padding: "6px 18px",
              borderBottom: "1px solid rgba(148,163,184,0.1)",
            }}
          >
            {activeNote.tags.map((tag) => (
              <span key={tag} className="tag-chip">
                #{tag}
                {!isTrashView && (
                  <button
                    type="button"
                    style={{
                      background: "transparent",
                      border: "none",
                      color: "inherit",
                      cursor: "pointer",
                      padding: 0,
                      display: "inline-flex",
                    }}
                    onClick={() => void onRemoveTag(activeNote.id, tag)}
                    aria-label={`Remove tag ${tag}`}
                  >
                    <X size={11} />
                  </button>
                )}
              </span>
            ))}
            {!isTrashView && (
              <form
                onSubmit={async (e) => {
                  e.preventDefault();
                  if (!tagInput.trim()) return;
                  await onAssignTag(activeNote.id, tagInput.trim());
                  setTagInput("");
                }}
                style={{ display: "flex", gap: 4 }}
              >
                <input
                  type="text"
                  className="input-control"
                  style={{ width: 120, padding: "3px 7px" }}
                  value={tagInput}
                  onChange={(e) => setTagInput(e.target.value)}
                  placeholder="+ Add tag..."
                />
              </form>
            )}
          </div>
        )}

        {feedback && (
          <div style={{ padding: "8px 18px 0" }}>
            <div
              className={`banner-notice ${
                feedback.type === "ok"
                  ? "banner-ok"
                  : feedback.type === "warn"
                  ? "banner-warn"
                  : "banner-err"
              }`}
              style={{ display: "flex", alignItems: "center", gap: 8 }}
            >
              {feedback.type === "ok" ? <CheckCircle2 size={14} /> : <AlertTriangle size={14} />}
              <span>{feedback.text}</span>
            </div>
          </div>
        )}

        {pendingOverwrite && (
          <div style={{ padding: "8px 18px 0" }}>
            <div
              className="banner-notice banner-warn"
              style={{ display: "flex", alignItems: "center", justifyContent: "space-between", gap: 10 }}
            >
              <span>
                File already exists in <code>vault/</code>. Confirm overwrite or clear filename to
                auto-generate a unique name.
              </span>
              <div style={{ display: "flex", gap: 6 }}>
                <button type="button" className="btn btn-sm" onClick={() => setPendingOverwrite(false)}>
                  Cancel
                </button>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={() => void executeSave(true, true)}
                >
                  Confirm Overwrite
                </button>
              </div>
            </div>
          </div>
        )}

        {/* Split / Edit / Preview Body */}
        <div className="editor-body-split">
          {(viewMode === "edit" || viewMode === "split") && (
            <div className={`editor-col ${viewMode === "split" ? "split-left" : ""}`}>
              <textarea
                ref={textareaRef}
                className="markdown-textarea"
                value={content}
                disabled={isTrashView}
                onKeyDown={handleEditorKeyDown}
                onChange={(e) => handleContentChange(e.target.value, e.target.selectionStart)}
                onBlur={() => void executeSave(false, false)}
                placeholder="Write Markdown notes here... Type [[ for wiki-link autocomplete or #tag to tag."
              />

              {wikiQuery !== null && wikiSuggestions.length > 0 && (
                <div className="autocomplete-popup">
                  <div style={{ fontSize: 10.5, color: "#94a3b8", padding: "6px 10px", borderBottom: "1px solid rgba(148,163,184,0.16)" }}>
                    Link to note
                  </div>
                  {wikiSuggestions.map((s) => (
                    <button
                      key={s.id}
                      type="button"
                      className="note-list-item"
                      style={{ borderRadius: 0 }}
                      onMouseDown={(e) => {
                        e.preventDefault();
                        insertAutocompleteLink(s.title);
                      }}
                    >
                      {s.title}
                    </button>
                  ))}
                </div>
              )}
            </div>
          )}

          {(viewMode === "preview" || viewMode === "split") && (
            <div className="preview-col md-preview">
              {content.trim() ? (
                <ReactMarkdown
                  remarkPlugins={[remarkGfm]}
                  components={{
                    a: ({ href, children }) => {
                      if (href?.startsWith("wikilink://")) {
                        const target = decodeURIComponent(href.replace("wikilink://", ""));
                        return (
                          <button
                            type="button"
                            className="wikilink-chip"
                            onClick={() => void onOpenNoteByTitle(target)}
                          >
                            [[{children}]]
                          </button>
                        );
                      }
                      return (
                        <a href={href} target="_blank" rel="noreferrer" style={{ color: "#38bdf8" }}>
                          {children}
                        </a>
                      );
                    },
                  }}
                >
                  {renderedPreview}
                </ReactMarkdown>
              ) : (
                <div style={{ color: "#64748b", fontStyle: "italic", fontSize: 13 }}>
                  Live Markdown preview appears here (H1–H6, checklists, tables, code blocks, [[wiki-links]]).
                </div>
              )}
            </div>
          )}
        </div>

        {/* Bottom Status Bar */}
        <div className="editor-statusbar">
          <div style={{ display: "flex", alignItems: "center", gap: 12 }}>
            <span
              style={{
                color:
                  saveState === "saved"
                    ? "#34d399"
                    : saveState === "error"
                    ? "#f87171"
                    : "#fbbf24",
                fontWeight: 600,
              }}
            >
              {saveLabel}
            </span>
            <span>
              Last saved: {lastSavedAt ? new Date(lastSavedAt).toLocaleTimeString() : "Not saved yet"}
            </span>
          </div>
          <div>
            {wordCount} words · {content.length} chars · {readingMinutes} min read
          </div>
        </div>
      </section>
    </div>
  );
};
