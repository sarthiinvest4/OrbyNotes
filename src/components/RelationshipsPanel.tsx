import React from "react";
import { AlertCircle, ArrowLeft, ArrowRight, FileScan, Link2, Mic, Sparkles, Unlink } from "lucide-react";
import type { DocumentRecord, NoteRecord, NoteRelationships, NoteSummaryItem, RecordingRecord } from "../services/tauri";

interface RelationshipsPanelProps {
  note: NoteRecord | null;
  relationships: NoteRelationships | null;
  orphanNotes: NoteSummaryItem[];
  linkedDocuments: DocumentRecord[];
  linkedRecordings: RecordingRecord[];
  onOpenNoteById: (id: string) => void;
  onCreateFromBrokenLink: (title: string) => void;
  onOpenDocumentId: (documentId: string) => void;
  onOpenRecordingId: (recordingId: string) => void;
}

export const RelationshipsPanel: React.FC<RelationshipsPanelProps> = ({
  note,
  relationships,
  orphanNotes,
  linkedDocuments,
  linkedRecordings,
  onOpenNoteById,
  onCreateFromBrokenLink,
  onOpenDocumentId,
  onOpenRecordingId,
}) => {
  if (!note) {
    return (
      <aside className="relationships-pane">
        <div className="rel-section-title">Note Relationships</div>
        <div style={{ fontSize: 12, color: "#64748b" }}>
          Select or save a note to inspect outgoing links, backlinks, related notes, and orphan notes.
        </div>
      </aside>
    );
  }

  return (
    <aside className="relationships-pane">
      <div>
        <div className="rel-section-title">
          <span>Metadata</span>
        </div>
        <div style={{ fontSize: 11.5, color: "#94a3b8", lineHeight: 1.6 }}>
          <div>File: {note.file_path}</div>
          <div>Created: {new Date(note.created_at).toLocaleString()}</div>
          <div>Updated: {new Date(note.updated_at).toLocaleString()}</div>
        </div>
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <ArrowLeft size={12} /> Backlinks
          </span>
          <span>{relationships?.backlink_count ?? 0}</span>
        </div>
        {relationships && relationships.incoming_backlinks.length > 0 ? (
          relationships.incoming_backlinks.map((b) => (
            <button
              key={b.id}
              type="button"
              className="rel-item"
              onClick={() => onOpenNoteById(b.id)}
            >
              <div style={{ fontWeight: 600, color: "#38bdf8" }}>[[{b.title}]]</div>
              <div style={{ fontSize: 10.5, color: "#64748b" }}>{b.file_path}</div>
            </button>
          ))
        ) : (
          <div style={{ fontSize: 11.5, color: "#64748b" }}>No incoming backlinks yet.</div>
        )}
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <ArrowRight size={12} /> Outgoing Links
          </span>
          <span>{relationships?.outgoing_links.length ?? 0}</span>
        </div>
        {relationships && relationships.outgoing_links.length > 0 ? (
          relationships.outgoing_links.map((link) => (
            <button
              key={link.title}
              type="button"
              className="rel-item"
              onClick={() => {
                if (link.note_id && !link.is_broken) {
                  onOpenNoteById(link.note_id);
                } else {
                  onCreateFromBrokenLink(link.title);
                }
              }}
            >
              <div style={{ display: "flex", alignItems: "center", justifyContent: "space-between" }}>
                <span style={{ color: link.is_broken ? "#fbbf24" : "#f1f5f9" }}>
                  [[{link.title}]]
                </span>
                {link.is_broken ? (
                  <AlertCircle size={12} color="#fbbf24" />
                ) : (
                  <Link2 size={12} color="#38bdf8" />
                )}
              </div>
              {link.is_broken && (
                <div style={{ fontSize: 10.5, color: "#fbbf24" }}>
                  Broken link — click to create note
                </div>
              )}
            </button>
          ))
        ) : (
          <div style={{ fontSize: 11.5, color: "#64748b" }}>
            Use [[Note Title]] in Markdown to link notes.
          </div>
        )}
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <Sparkles size={12} /> Related Notes
          </span>
          <span>{relationships?.related_notes.length ?? 0}</span>
        </div>
        {relationships && relationships.related_notes.length > 0 ? (
          relationships.related_notes.map((r) => (
            <button
              key={r.id}
              type="button"
              className="rel-item"
              onClick={() => onOpenNoteById(r.id)}
            >
              <div style={{ fontWeight: 600 }}>{r.title}</div>
              <div style={{ fontSize: 10.5, color: "#64748b" }}>{r.reason}</div>
            </button>
          ))
        ) : (
          <div style={{ fontSize: 11.5, color: "#64748b" }}>
            Add shared #tags to discover related notes.
          </div>
        )}
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <FileScan size={12} /> Linked Documents
          </span>
          <span>{linkedDocuments.length}</span>
        </div>
        {linkedDocuments.length > 0 ? (
          linkedDocuments.map((d) => (
            <button
              key={d.id}
              type="button"
              className="rel-item"
              onClick={() => onOpenDocumentId(d.id)}
            >
              <div style={{ fontWeight: 600, color: "#38bdf8" }}>{d.title}</div>
              <div style={{ fontSize: 10.5, color: "#64748b" }}>
                {d.document_type.toUpperCase()} · {d.page_count} page(s)
              </div>
            </button>
          ))
        ) : (
          <div style={{ fontSize: 11.5, color: "#64748b" }}>
            No scanned documents linked to this note.
          </div>
        )}
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <Mic size={12} /> Linked Audio
          </span>
          <span>{linkedRecordings.length}</span>
        </div>
        {linkedRecordings.length > 0 ? (
          linkedRecordings.map((r) => (
            <button
              key={r.id}
              type="button"
              className="rel-item"
              onClick={() => onOpenRecordingId(r.id)}
            >
              <div style={{ fontWeight: 600, color: "#38bdf8" }}>{r.title}</div>
              <div style={{ fontSize: 10.5, color: "#64748b" }}>
                {Math.floor(r.duration_ms / 1000)}s · {r.audio_format.toUpperCase()}
              </div>
            </button>
          ))
        ) : (
          <div style={{ fontSize: 11.5, color: "#64748b" }}>
            No voice recordings linked to this note.
          </div>
        )}
      </div>

      <div>
        <div className="rel-section-title">
          <span style={{ display: "flex", alignItems: "center", gap: 5 }}>
            <Unlink size={12} /> Orphan Notes
          </span>
          <span>{orphanNotes.length}</span>
        </div>
        {orphanNotes.slice(0, 6).map((o) => (
          <button
            key={o.id}
            type="button"
            className="rel-item"
            onClick={() => onOpenNoteById(o.id)}
          >
            <div>{o.title}</div>
          </button>
        ))}
      </div>
    </aside>
  );
};
