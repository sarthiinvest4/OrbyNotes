import React, { useEffect, useState } from "react";
import { Clock, Search, X } from "lucide-react";
import {
  tauriApi,
  type FolderRecord,
  type OcrSearchHit,
  type RecentSearchItem,
  type SearchHit,
  type TagRecord,
  type TranscriptSearchHit,
} from "../services/tauri";

interface SearchModalProps {
  open: boolean;
  folders: FolderRecord[];
  tags: TagRecord[];
  onClose: () => void;
  onSelectNoteId: (noteId: string) => void;
  onSelectDocumentId: (documentId: string) => void;
  onSelectRecording: (recordingId: string, startMs: number) => void;
}

/** Safely render FTS5 snippet highlighting only <mark>...</mark> without raw HTML injection. */
function renderHighlightedSnippet(snippet: string): React.ReactNode {
  const parts = snippet.split(/(<mark>.*?<\/mark>)/g);
  return parts.map((part, i) => {
    if (part.startsWith("<mark>") && part.endsWith("</mark>")) {
      return <mark key={i}>{part.slice(6, -7)}</mark>;
    }
    return <span key={i}>{part}</span>;
  });
}

export const SearchModal: React.FC<SearchModalProps> = ({
  open,
  folders,
  tags,
  onClose,
  onSelectNoteId,
  onSelectDocumentId,
  onSelectRecording,
}) => {
  const [query, setQuery] = useState("");
  const [titleOnly, setTitleOnly] = useState(false);
  const [exactPhrase, setExactPhrase] = useState(false);
  const [tagFilter, setTagFilter] = useState("");
  const [folderFilter, setFolderFilter] = useState("");
  const [hits, setHits] = useState<SearchHit[]>([]);
  const [ocrHits, setOcrHits] = useState<OcrSearchHit[]>([]);
  const [voiceHits, setVoiceHits] = useState<TranscriptSearchHit[]>([]);
  const [recent, setRecent] = useState<RecentSearchItem[]>([]);
  const [searching, setSearching] = useState(false);
  const [elapsedMs, setElapsedMs] = useState<number | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (!open) return;
    tauriApi.listRecentSearches().then(setRecent).catch(() => setRecent([]));
  }, [open]);

  useEffect(() => {
    if (!open) return;
    const trimmed = query.trim();
    if (!trimmed) {
      setHits([]);
      setOcrHits([]);
      setVoiceHits([]);
      setElapsedMs(null);
      return;
    }
    const timer = window.setTimeout(async () => {
      setSearching(true);
      setError(null);
      const t0 = performance.now();
      try {
        const [res, docRes, recRes] = await Promise.all([
          tauriApi.searchNotes({
            query: trimmed,
            titleOnly,
            exactPhrase,
            tagFilter: tagFilter || null,
            folderFilter: folderFilter || null,
            limit: 40,
          }),
          tauriApi.searchOcrDocuments(trimmed, 20).catch(() => []),
          tauriApi.searchTranscripts(trimmed, 20).catch(() => []),
        ]);
        setHits(res);
        setOcrHits(docRes);
        setVoiceHits(recRes);
        setElapsedMs(Math.round(performance.now() - t0));
        tauriApi.listRecentSearches().then(setRecent).catch(() => {});
      } catch (err) {
        setError(err instanceof Error ? err.message : String(err));
      } finally {
        setSearching(false);
      }
    }, 220);
    return () => window.clearTimeout(timer);
  }, [open, query, titleOnly, exactPhrase, tagFilter, folderFilter]);

  if (!open) return null;

  return (
    <div className="modal-backdrop" onClick={onClose}>
      <div className="modal-card" onClick={(e) => e.stopPropagation()}>
        <div className="modal-header">
          <div style={{ display: "flex", alignItems: "center", gap: 8, flex: 1 }}>
            <Search size={16} color="#38bdf8" />
            <input
              autoFocus
              type="text"
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder="Search titles, content, tags, and folder names..."
              style={{
                flex: 1,
                background: "transparent",
                border: "none",
                outline: "none",
                color: "#f1f5f9",
                fontSize: 14,
              }}
            />
          </div>
          <button type="button" className="tool-btn" onClick={onClose} aria-label="Close search">
            <X size={16} />
          </button>
        </div>

        <div className="modal-body">
          <div style={{ display: "flex", flexWrap: "wrap", gap: 10, alignItems: "center", fontSize: 12 }}>
            <label style={{ display: "flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={titleOnly}
                onChange={(e) => setTitleOnly(e.target.checked)}
              />
              Title only
            </label>
            <label style={{ display: "flex", alignItems: "center", gap: 5, cursor: "pointer" }}>
              <input
                type="checkbox"
                checked={exactPhrase}
                onChange={(e) => setExactPhrase(e.target.checked)}
              />
              Exact phrase
            </label>
            <select
              className="input-control"
              value={tagFilter}
              onChange={(e) => setTagFilter(e.target.value)}
            >
              <option value="">All Tags</option>
              {tags.map((t) => (
                <option key={t.id} value={t.name}>
                  #{t.name}
                </option>
              ))}
            </select>
            <select
              className="input-control"
              value={folderFilter}
              onChange={(e) => setFolderFilter(e.target.value)}
            >
              <option value="">All Folders</option>
              {folders.map((f) => (
                <option key={f.id} value={f.id}>
                  {f.name}
                </option>
              ))}
            </select>
            {elapsedMs !== null && (
              <span style={{ marginLeft: "auto", color: "#64748b" }}>
                {hits.length} results ({elapsedMs} ms)
              </span>
            )}
          </div>

          {error && <div className="banner-notice banner-err">{error}</div>}

          {!query.trim() && recent.length > 0 && (
            <div>
              <div
                style={{
                  display: "flex",
                  alignItems: "center",
                  justifyContent: "space-between",
                  fontSize: 11,
                  color: "#64748b",
                  marginBottom: 6,
                }}
              >
                <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
                  <Clock size={12} /> Recent Searches
                </span>
                <button
                  type="button"
                  className="tool-btn"
                  onClick={async () => {
                    await tauriApi.clearRecentSearches();
                    setRecent([]);
                  }}
                >
                  Clear
                </button>
              </div>
              <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
                {recent.map((r) => (
                  <button
                    key={r.id}
                    type="button"
                    className="btn btn-sm"
                    onClick={() => setQuery(r.query)}
                  >
                    {r.query}
                  </button>
                ))}
              </div>
            </div>
          )}

          {searching && <div style={{ fontSize: 12, color: "#94a3b8" }}>Searching SQLite FTS5...</div>}

          {!searching && query.trim() && hits.length === 0 && ocrHits.length === 0 && voiceHits.length === 0 && (
            <div style={{ fontSize: 12.5, color: "#64748b", padding: "12px 0" }}>
              No matching notes, documents, or voice transcripts found.
            </div>
          )}

          {voiceHits.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ fontSize: 11, fontWeight: 700, color: "#38bdf8", textTransform: "uppercase" }}>
                Voice Transcripts ({voiceHits.length})
              </div>
              {voiceHits.map((v) => {
                const secs = Math.floor(v.start_ms / 1000);
                const mmss = `${String(Math.floor(secs / 60)).padStart(2, "0")}:${String(secs % 60).padStart(2, "0")}`;
                return (
                  <button
                    key={v.segment_id}
                    type="button"
                    className="recent-row"
                    style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}
                    onClick={() => {
                      onSelectRecording(v.recording_id, v.start_ms);
                      onClose();
                    }}
                  >
                    <div style={{ width: "100%", display: "flex", justifyContent: "space-between" }}>
                      <span style={{ fontWeight: 600, fontSize: 13 }}>{v.recording_title}</span>
                      <span style={{ fontSize: 11, color: "#38bdf8" }}>[{mmss}]</span>
                    </div>
                    <div style={{ fontSize: 12, color: "#94a3b8" }}>
                      {renderHighlightedSnippet(v.snippet)}
                    </div>
                  </button>
                );
              })}
            </div>
          )}

          {ocrHits.length > 0 && (
            <div style={{ display: "flex", flexDirection: "column", gap: 6 }}>
              <div style={{ fontSize: 11, fontWeight: 700, color: "#38bdf8", textTransform: "uppercase" }}>
                Scanned Documents / OCR ({ocrHits.length})
              </div>
              {ocrHits.map((d) => (
                <button
                  key={`${d.document_id}-${d.page_id}`}
                  type="button"
                  className="recent-row"
                  style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}
                  onClick={() => {
                    onSelectDocumentId(d.document_id);
                    onClose();
                  }}
                >
                  <div style={{ width: "100%", display: "flex", justifyContent: "space-between" }}>
                    <span style={{ fontWeight: 600, fontSize: 13 }}>{d.document_title}</span>
                    <span style={{ fontSize: 11, color: "#64748b" }}>{d.document_type.toUpperCase()}</span>
                  </div>
                  <div style={{ fontSize: 12, color: "#94a3b8" }}>
                    {renderHighlightedSnippet(d.snippet)}
                  </div>
                </button>
              ))}
            </div>
          )}

          <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
            {hits.map((h) => (
              <button
                key={h.note_id}
                type="button"
                className="recent-row"
                style={{ flexDirection: "column", alignItems: "flex-start", gap: 4 }}
                onClick={() => {
                  onSelectNoteId(h.note_id);
                  onClose();
                }}
              >
                <div
                  style={{
                    width: "100%",
                    display: "flex",
                    justifyContent: "space-between",
                    alignItems: "center",
                  }}
                >
                  <span style={{ fontWeight: 600, fontSize: 13 }}>{h.title}</span>
                  <span style={{ fontSize: 11, color: "#64748b" }}>
                    {h.folder_name ? `${h.folder_name} · ` : ""}
                    {h.matched_by}
                  </span>
                </div>
                <div style={{ fontSize: 12, color: "#94a3b8" }}>
                  {renderHighlightedSnippet(h.snippet || h.file_path)}
                </div>
              </button>
            ))}
          </div>
        </div>
      </div>
    </div>
  );
};
