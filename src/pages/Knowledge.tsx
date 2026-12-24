import React, { useCallback, useEffect, useMemo, useRef, useState } from "react";
import {
  AlertTriangle,
  Check,
  Compass,
  FileText,
  FlaskConical,
  GitBranch,
  LayoutDashboard,
  Link2,
  List,
  Network,
  Pencil,
  RefreshCw,
  Search,
  Sparkles,
  Trash2,
  Workflow,
  X,
  ZoomIn,
  ZoomOut,
} from "lucide-react";
import { KnowledgePkmPanels } from "../components/KnowledgePkmPanels";
import {
  isTauriRuntime,
  tauriApi,
  type ConceptRecord,
  type ConnectionSuggestionRecord,
  type GraphSubgraph,
  type KnowledgeEntityRecord,
  type KnowledgeExplorerSnapshot,
  type NoteRecord,
} from "../services/tauri";

type KnowledgeTab = "dashboard" | "graph" | "connections" | "explorer" | "maps" | "research";

interface KnowledgeProps {
  notes: NoteRecord[];
  onOpenNoteId: (noteId: string) => void;
  onOpenDocumentId: (docId: string) => void;
}

const REL_TYPES = [
  "related_to",
  "references",
  "depends_on",
  "explains",
  "contradicts",
  "part_of",
  "example_of",
  "prerequisite_of",
  "supports",
  "custom",
] as const;

const ENTITY_COLORS: Record<string, string> = {
  note: "#38bdf8",
  concept: "#a78bfa",
  topic: "#34d399",
  subject: "#fbbf24",
  document: "#f472b6",
  flashcard: "#60a5fa",
  research_source: "#fb923c",
  project: "#2dd4bf",
};

export const Knowledge: React.FC<KnowledgeProps> = ({
  notes,
  onOpenNoteId,
  onOpenDocumentId,
}) => {
  const [tab, setTab] = useState<KnowledgeTab>("dashboard");
  const [uiLang, setUiLang] = useState<"en" | "hi">("en");
  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  // Graph & Explorer State
  const [subgraph, setSubgraph] = useState<GraphSubgraph | null>(null);
  const [explorer, setExplorer] = useState<KnowledgeExplorerSnapshot | null>(null);
  const [centerId, setCenterId] = useState<string>("");
  const [depth, setDepth] = useState<number>(2);
  const [entityFilter, setEntityFilter] = useState<string>("");
  const [relFilter, setRelFilter] = useState<string>("");
  const [nodeSearch, setNodeSearch] = useState<string>("");
  const [listFallback, setListFallback] = useState<boolean>(false);

  // Interactive SVG Pan/Zoom/Drag State
  const [zoom, setZoom] = useState(1);
  const [pan, setPan] = useState({ x: 0, y: 0 });
  const [panStart, setPanStart] = useState<{ x: number; y: number } | null>(null);
  const [draggedNode, setDraggedNode] = useState<string | null>(null);
  const [nodePositions, setNodePositions] = useState<Record<string, { x: number; y: number }>>({});
  const [selectedEntity, setSelectedEntity] = useState<KnowledgeEntityRecord | null>(null);
  const graphSvgRef = useRef<SVGSVGElement | null>(null);

  // Manual Relationship Editor
  const [relTargetId, setRelTargetId] = useState("");
  const [relType, setRelType] = useState("related_to");
  const [relCustomLabel, setRelCustomLabel] = useState("");
  const [relBi, setRelBi] = useState(false);
  const [relDesc, setRelDesc] = useState("");

  // Suggestions & Concepts Review State
  const [suggestions, setSuggestions] = useState<ConnectionSuggestionRecord[]>([]);
  const [concepts, setConcepts] = useState<ConceptRecord[]>([]);
  const [extractNoteIds, setExtractNoteIds] = useState<string[]>([]);
  const [extractLang, setExtractLang] = useState("en");
  const [aiBusy, setAiBusy] = useState(false);
  const [contradictA, setContradictA] = useState("");
  const [contradictB, setContradictB] = useState("");

  const loadGraphData = useCallback(async () => {
    if (!isTauriRuntime()) return;
    try {
      const [sub, exp, sugs, conc] = await Promise.all([
        tauriApi.kgGetNeighborhood({
          centerEntityId: centerId || null,
          depth,
          entityTypes: entityFilter ? [entityFilter] : [],
          relationshipTypes: relFilter ? [relFilter] : [],
          maxNodes: 80,
        }),
        tauriApi.kgExploreKnowledge(null, 25),
        tauriApi.kgListSuggestions("pending"),
        tauriApi.kgListConcepts("pending", null, 60),
      ]);
      setSubgraph(sub);
      setExplorer(exp);
      setSuggestions(sugs);
      setConcepts(conc);
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    }
  }, [centerId, depth, entityFilter, relFilter]);

  useEffect(() => {
    if (!isTauriRuntime()) return;
    void tauriApi.kgSyncWorkspace().then(() => loadGraphData()).catch(() => {});
  }, [loadGraphData]);

  // Compute deterministic layout for neighborhood nodes without jumping user-dragged positions
  const computedLayout = useMemo(() => {
    const nodes = subgraph?.nodes ?? [];
    const out: Record<string, { x: number; y: number }> = { ...nodePositions };
    const cx = 390;
    const cy = 225;
    nodes.forEach((n, idx) => {
      if (out[n.id]) return;
      if (centerId && n.id === centerId) {
        out[n.id] = { x: cx, y: cy };
      } else {
        const angle = (idx / Math.max(1, nodes.length)) * Math.PI * 2;
        const radius = idx % 2 === 0 ? 145 : 195;
        out[n.id] = {
          x: Math.round(cx + Math.cos(angle) * radius),
          y: Math.round(cy + Math.sin(angle) * radius * 0.78),
        };
      }
    });
    return out;
  }, [subgraph?.nodes, centerId, nodePositions]);

  const visibleNodes = useMemo(() => {
    const list = subgraph?.nodes ?? [];
    const q = nodeSearch.trim().toLowerCase();
    if (!q) return list;
    return list.filter((n) => n.title.toLowerCase().includes(q) || n.entity_type.toLowerCase().includes(q));
  }, [subgraph?.nodes, nodeSearch]);

  const selectedIncoming = useMemo(
    () =>
      selectedEntity
        ? (subgraph?.edges ?? []).filter(
            (e) =>
              e.target_entity_id === selectedEntity.id ||
              (e.source_entity_id === selectedEntity.id && e.is_bidirectional)
          )
        : [],
    [subgraph?.edges, selectedEntity]
  );

  const selectedOutgoing = useMemo(
    () =>
      selectedEntity
        ? (subgraph?.edges ?? []).filter(
            (e) =>
              e.source_entity_id === selectedEntity.id ||
              (e.target_entity_id === selectedEntity.id && e.is_bidirectional)
          )
        : [],
    [subgraph?.edges, selectedEntity]
  );

  const handleSelectEntity = async (entity: KnowledgeEntityRecord) => {
    try {
      const fresh = await tauriApi.kgGetEntity(entity.id);
      setSelectedEntity(fresh);
    } catch {
      setSelectedEntity(entity);
    }
  };

  const openEntitySource = (ent: KnowledgeEntityRecord) => {
    if (!ent.ref_id) return;
    if (ent.entity_type === "note") onOpenNoteId(ent.ref_id);
    else if (ent.entity_type === "document") onOpenDocumentId(ent.ref_id);
  };

  const tabTitles: Record<KnowledgeTab, string> = {
    dashboard: uiLang === "hi" ? "ज्ञान डैशबोर्ड" : "Dashboard",
    graph: uiLang === "hi" ? "नॉलेज ग्राफ़" : "Knowledge Graph",
    connections: uiLang === "hi" ? "स्मार्ट कनेक्शन" : `Connections & Review (${suggestions.length + concepts.length})`,
    explorer: uiLang === "hi" ? "एक्सप्लोरर" : "Concept Explorer",
    maps: uiLang === "hi" ? "कॉन्सेप्ट मैप" : "Concept Maps",
    research: uiLang === "hi" ? "रिसर्च प्रोजेक्ट" : "Research Workspace",
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      {/* Header & Tabs */}
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <div className="card-title">
            <Network size={17} color="#38bdf8" />
            <span>OrbyNotes — Knowledge Graph &amp; Personal Knowledge Management (Phase 6)</span>
          </div>
          <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
            <select
              className="input-control"
              value={uiLang}
              onChange={(e) => setUiLang(e.target.value as "en" | "hi")}
              aria-label="Knowledge UI language"
            >
              <option value="en">UI: English</option>
              <option value="hi">UI: हिन्दी</option>
            </select>
            <button
              type="button"
              className="btn btn-sm"
              onClick={async () => {
                const n = await tauriApi.kgSyncWorkspace();
                await loadGraphData();
                setBanner({ type: "ok", text: `Synced ${n} workspace entities & explicit [[wiki-links]].` });
              }}
            >
              <RefreshCw size={13} /> Sync Graph
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 6 }}>
          {(
            [
              ["dashboard", tabTitles.dashboard, LayoutDashboard],
              ["graph", tabTitles.graph, Network],
              ["connections", tabTitles.connections, GitBranch],
              ["explorer", tabTitles.explorer, Compass],
              ["maps", tabTitles.maps, Workflow],
              ["research", tabTitles.research, FlaskConical],
            ] as const
          ).map(([id, label, Icon]) => (
            <button
              key={id}
              type="button"
              className={`btn btn-sm ${tab === id ? "btn-primary" : ""}`}
              onClick={() => setTab(id as KnowledgeTab)}
            >
              <Icon size={13} /> {label}
            </button>
          ))}
        </div>

        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
      </div>

      {/* TAB 1: KNOWLEDGE DASHBOARD */}
      {tab === "dashboard" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards">
            <div className="card">
              <div className="card-title">Knowledge Network</div>
              <div className="card-body">
                <div>Total Entities: <strong>{subgraph?.total_entities_count ?? 0}</strong></div>
                <div>Total Relationships: <strong>{subgraph?.total_relationships_count ?? 0}</strong></div>
                <div>Isolated Notes: <strong style={{ color: "#fbbf24" }}>{explorer?.isolated_notes.length ?? 0}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Pending Review Queues</div>
              <div className="card-body">
                <div>Connection Suggestions: <strong>{suggestions.length}</strong></div>
                <div>Extracted Concepts: <strong>{concepts.length}</strong></div>
              </div>
            </div>
            <div className="card">
              <div className="card-title">Privacy &amp; Audit</div>
              <div className="card-body">
                <div>Recent Audit Events: <strong>{explorer?.recent_audit.length ?? 0}</strong></div>
                <div>Graph Edges Never Auto-Created: <strong>Yes</strong></div>
              </div>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Most Connected Knowledge</div>
              {explorer?.most_connected.slice(0, 6).map((e) => (
                <button key={e.id} type="button" className="recent-row" onClick={() => { setCenterId(e.id); setTab("graph"); }}>
                  <span><strong>[{e.entity_type}]</strong> {e.title}</span>
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>{e.degree} links</span>
                </button>
              ))}
            </div>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Audit History (User-Approved Graph Edits)</div>
              {explorer?.recent_audit.slice(0, 6).map((a) => (
                <div key={a.id} style={{ fontSize: 11.5, padding: 6, borderBottom: "1px solid rgba(148,163,184,0.12)" }}>
                  <strong>{a.action_type}</strong> · {a.target_type} · {new Date(a.created_at).toLocaleString()}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* TAB 2: INTERACTIVE KNOWLEDGE GRAPH */}
      {tab === "graph" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 12 }}>
          <div className="card" style={{ padding: 10 }}>
            <div style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center" }}>
              <div style={{ display: "flex", alignItems: "center", gap: 4 }}>
                <Search size={13} color="#94a3b8" />
                <input className="input-control" placeholder="Filter visible nodes..." value={nodeSearch} onChange={(e) => setNodeSearch(e.target.value)} />
              </div>
              <select className="input-control" value={depth} onChange={(e) => setDepth(Number(e.target.value))} aria-label="Graph depth">
                <option value={1}>Depth: 1 hop</option>
                <option value={2}>Depth: 2 hops</option>
                <option value={3}>Depth: 3 hops</option>
              </select>
              <select className="input-control" value={entityFilter} onChange={(e) => setEntityFilter(e.target.value)} aria-label="Entity filter">
                <option value="">All Entity Types</option>
                {Object.keys(ENTITY_COLORS).map((et) => <option key={et} value={et}>{et}</option>)}
              </select>
              <select className="input-control" value={relFilter} onChange={(e) => setRelFilter(e.target.value)} aria-label="Relationship filter">
                <option value="">All Relationships</option>
                {REL_TYPES.map((rt) => <option key={rt} value={rt}>{rt}</option>)}
              </select>
              {centerId && (
                <button type="button" className="btn btn-sm" onClick={() => setCenterId("")}>
                  Reset Focus
                </button>
              )}
              <button type="button" className="btn btn-sm" onClick={() => setZoom((z) => Math.min(2.2, z + 0.2))} title="Zoom in">
                <ZoomIn size={13} />
              </button>
              <button type="button" className="btn btn-sm" onClick={() => setZoom((z) => Math.max(0.5, z - 0.2))} title="Zoom out">
                <ZoomOut size={13} />
              </button>
              <button type="button" className={`btn btn-sm ${listFallback ? "btn-primary" : ""}`} onClick={() => setListFallback((v) => !v)}>
                <List size={13} /> {listFallback ? "Graph View" : "List Fallback"}
              </button>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1.5fr 1fr" }}>
            {/* Graph Canvas or List Fallback */}
            <div className="card" style={{ padding: 10 }}>
              {listFallback ? (
                <div style={{ display: "flex", flexDirection: "column", gap: 6, maxHeight: 460, overflowY: "auto" }}>
                  <div className="card-title">Graph Neighborhood List View ({visibleNodes.length} nodes, {subgraph?.edges.length ?? 0} edges)</div>
                  {visibleNodes.map((n) => (
                    <button key={n.id} type="button" className="recent-row" onClick={() => void handleSelectEntity(n)}>
                      <span><strong>[{n.entity_type}]</strong> {n.title}</span>
                      <span style={{ fontSize: 11, color: "#94a3b8" }}>in:{n.incoming_count} / out:{n.outgoing_count}</span>
                    </button>
                  ))}
                </div>
              ) : (
                <svg
                  ref={graphSvgRef}
                  viewBox="0 0 780 450"
                  style={{ width: "100%", height: 450, background: "#090d16", borderRadius: 8, border: "1px solid rgba(148,163,184,0.18)", cursor: panStart ? "grabbing" : "grab" }}
                  onMouseDown={(e) => {
                    if (e.target === graphSvgRef.current) setPanStart({ x: e.clientX - pan.x, y: e.clientY - pan.y });
                  }}
                  onMouseMove={(e) => {
                    if (draggedNode && graphSvgRef.current) {
                      const rect = graphSvgRef.current.getBoundingClientRect();
                      const rawX = ((e.clientX - rect.left) / rect.width) * 780;
                      const rawY = ((e.clientY - rect.top) / rect.height) * 450;
                      const gx = (rawX - 390 - pan.x) / zoom + 390;
                      const gy = (rawY - 225 - pan.y) / zoom + 225;
                      setNodePositions((prev) => ({ ...prev, [draggedNode]: { x: gx, y: gy } }));
                    } else if (panStart) {
                      setPan({ x: e.clientX - panStart.x, y: e.clientY - panStart.y });
                    }
                  }}
                  onMouseUp={() => {
                    setDraggedNode(null);
                    setPanStart(null);
                  }}
                >
                  <defs>
                    <marker id="kg-arrow" viewBox="0 0 10 10" refX="14" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                      <path d="M 0 0 L 10 5 L 0 10 z" fill="#64748b" />
                    </marker>
                  </defs>
                  <g transform={`translate(${390 + pan.x}, ${225 + pan.y}) scale(${zoom}) translate(-390, -225)`}>
                    {(subgraph?.edges ?? []).map((ed) => {
                      const p1 = computedLayout[ed.source_entity_id];
                      const p2 = computedLayout[ed.target_entity_id];
                      if (!p1 || !p2) return null;
                      const highlighted =
                        selectedEntity &&
                        (ed.source_entity_id === selectedEntity.id || ed.target_entity_id === selectedEntity.id);
                      return (
                        <g key={ed.id}>
                          <line
                            x1={p1.x}
                            y1={p1.y}
                            x2={p2.x}
                            y2={p2.y}
                            stroke={highlighted ? "#38bdf8" : ed.relationship_type === "contradicts" ? "#f87171" : "#475569"}
                            strokeWidth={highlighted ? 2.4 : 1.3}
                            markerEnd={ed.is_bidirectional ? undefined : "url(#kg-arrow)"}
                          />
                          <text x={(p1.x + p2.x) / 2} y={(p1.y + p2.y) / 2 - 4} fill="#94a3b8" fontSize="9" textAnchor="middle">
                            {ed.custom_label || ed.relationship_type}
                          </text>
                        </g>
                      );
                    })}
                    {visibleNodes.map((n) => {
                      const pos = computedLayout[n.id] ?? { x: 390, y: 225 };
                      const isSel = selectedEntity?.id === n.id;
                      const col = ENTITY_COLORS[n.entity_type] ?? "#38bdf8";
                      return (
                        <g
                          key={n.id}
                          style={{ cursor: "pointer" }}
                          onMouseDown={(e) => {
                            e.stopPropagation();
                            setDraggedNode(n.id);
                          }}
                          onClick={(e) => {
                            e.stopPropagation();
                            void handleSelectEntity(n);
                          }}
                        >
                          <circle
                            cx={pos.x}
                            cy={pos.y}
                            r={isSel ? 18 : 13}
                            fill="#0f172a"
                            stroke={col}
                            strokeWidth={isSel ? 3 : 2}
                          />
                          <text x={pos.x} y={pos.y + 26} fill="#e2e8f0" fontSize="10.5" fontWeight={isSel ? "700" : "500"} textAnchor="middle">
                            {n.title.slice(0, 22)}
                          </text>
                        </g>
                      );
                    })}
                  </g>
                </svg>
              )}
            </div>

            {/* Node Inspector & Relationship Creator */}
            <div className="card" style={{ gap: 10, maxHeight: 480, overflowY: "auto" }}>
              {selectedEntity ? (
                <>
                  <div className="card-head">
                    <div>
                      <strong>{selectedEntity.title}</strong>
                      <div style={{ fontSize: 11, color: "#94a3b8" }}>
                        [{selectedEntity.entity_type}] · Degree {selectedEntity.degree} (In: {selectedEntity.incoming_count}, Out: {selectedEntity.outgoing_count})
                      </div>
                    </div>
                    <div style={{ display: "flex", gap: 4 }}>
                      <button type="button" className="btn btn-sm" onClick={() => setCenterId(selectedEntity.id)}>
                        Expand
                      </button>
                      {(selectedEntity.entity_type === "note" || selectedEntity.entity_type === "document") && selectedEntity.ref_id && (
                        <button type="button" className="btn btn-primary btn-sm" onClick={() => openEntitySource(selectedEntity)}>
                          <FileText size={12} /> Open
                        </button>
                      )}
                    </div>
                  </div>
                  <div style={{ fontSize: 12, color: "#cbd5e1" }}>{selectedEntity.summary || "No summary preview."}</div>

                  <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 6 }}>
                    <strong style={{ fontSize: 12 }}>Create Manual Relationship</strong>
                    <select className="input-control" value={relTargetId} onChange={(e) => setRelTargetId(e.target.value)}>
                      <option value="">Target entity...</option>
                      {(subgraph?.nodes ?? []).filter((x) => x.id !== selectedEntity.id).map((x) => (
                        <option key={x.id} value={x.id}>[{x.entity_type}] {x.title}</option>
                      ))}
                    </select>
                    <select className="input-control" value={relType} onChange={(e) => setRelType(e.target.value)}>
                      {REL_TYPES.map((rt) => <option key={rt} value={rt}>{rt}</option>)}
                    </select>
                    {relType === "custom" && (
                      <input className="input-control" placeholder="Custom label..." value={relCustomLabel} onChange={(e) => setRelCustomLabel(e.target.value)} />
                    )}
                    <input className="input-control" placeholder="Reason / description..." value={relDesc} onChange={(e) => setRelDesc(e.target.value)} />
                    <label style={{ fontSize: 12 }}>
                      <input type="checkbox" checked={relBi} onChange={(e) => setRelBi(e.target.checked)} /> Bidirectional
                    </label>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={async () => {
                        if (!relTargetId) return;
                        try {
                          await tauriApi.kgCreateRelationship({
                            sourceEntityId: selectedEntity.id,
                            targetEntityId: relTargetId,
                            relationshipType: relType,
                            customLabel: relType === "custom" ? relCustomLabel : null,
                            isBidirectional: relBi,
                            description: relDesc,
                          });
                          setRelDesc("");
                          await loadGraphData();
                          await handleSelectEntity(selectedEntity);
                          setBanner({ type: "ok", text: "Relationship added & audited." });
                        } catch (err) {
                          setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                        }
                      }}
                    >
                      <Link2 size={12} /> Connect
                    </button>
                  </div>

                  <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 5 }}>
                    <strong style={{ fontSize: 12 }}>Incoming ({selectedIncoming.length}) &amp; Outgoing ({selectedOutgoing.length})</strong>
                    {[...selectedOutgoing, ...selectedIncoming].map((r, i) => (
                      <div key={`${r.id}-${i}`} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", fontSize: 11.5, padding: 5, borderRadius: 6, border: "1px solid rgba(148,163,184,0.14)" }}>
                        <span>
                          {r.source_title} {r.is_bidirectional ? "↔" : "→"} <strong>{r.custom_label || r.relationship_type}</strong> → {r.target_title}
                        </span>
                        <button
                          type="button"
                          className="tool-btn"
                          onClick={async () => {
                            if (window.confirm("Remove this relationship?")) {
                              await tauriApi.kgDeleteRelationship(r.id, true);
                              await loadGraphData();
                              await handleSelectEntity(selectedEntity);
                            }
                          }}
                        >
                          <Trash2 size={11} color="#f87171" />
                        </button>
                      </div>
                    ))}
                  </div>
                </>
              ) : (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>
                  Click any node in the Knowledge Graph (or List Fallback) to inspect incoming/outgoing connections, add relationships, or open the underlying note/document.
                </div>
              )}
            </div>
          </div>
        </div>
      )}

      {/* TAB 3: SMART CONNECTIONS, CONTRADICTIONS & CONCEPT APPROVAL QUEUE */}
      {tab === "connections" && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <div className="card-title"><GitBranch size={14} color="#38bdf8" /> Smart Connection &amp; Duplicate Discovery</div>
              <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    const n = await tauriApi.kgDiscoverConnections();
                    await loadGraphData();
                    setBanner({ type: "ok", text: `Discovered ${n} new connection / overlap suggestion(s) for review.` });
                  }}
                >
                  Discover Offline Connections
                </button>
              </div>
              <div style={{ borderTop: "1px solid rgba(148,163,184,0.14)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 6 }}>
                <strong style={{ fontSize: 12 }}><AlertTriangle size={12} style={{ verticalAlign: "middle" }} /> Assisted Contradiction Check (Local AI)</strong>
                <div style={{ display: "flex", gap: 6, flexWrap: "wrap" }}>
                  <select className="input-control" style={{ flex: 1 }} value={contradictA} onChange={(e) => setContradictA(e.target.value)}>
                    <option value="">Source A...</option>
                    {(subgraph?.nodes ?? []).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                  </select>
                  <select className="input-control" style={{ flex: 1 }} value={contradictB} onChange={(e) => setContradictB(e.target.value)}>
                    <option value="">Source B...</option>
                    {(subgraph?.nodes ?? []).filter((n) => n.id !== contradictA).map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                  </select>
                  <button
                    type="button"
                    className="btn btn-sm"
                    disabled={aiBusy || !contradictA || !contradictB}
                    onClick={async () => {
                      setAiBusy(true);
                      try {
                        await tauriApi.kgAiAnalyzeContradiction(contradictA, contradictB);
                        await loadGraphData();
                        setBanner({ type: "ok", text: "Completed contradiction & nuance analysis. Review in queue below." });
                      } catch (err) {
                        setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                      } finally {
                        setAiBusy(false);
                      }
                    }}
                  >
                    Compare
                  </button>
                </div>
              </div>
            </div>

            <div className="card" style={{ gap: 8 }}>
              <div className="card-title"><Sparkles size={14} color="#38bdf8" /> Local AI Concept Extraction (Max 3 Notes / Batch)</div>
              <div style={{ maxHeight: 110, overflowY: "auto", display: "flex", flexDirection: "column", gap: 4 }}>
                {notes.filter((n) => !n.deleted_at).map((n) => (
                  <label key={n.id} style={{ fontSize: 12, display: "flex", gap: 6, alignItems: "center" }}>
                    <input
                      type="checkbox"
                      checked={extractNoteIds.includes(n.id)}
                      onChange={() =>
                        setExtractNoteIds((prev) =>
                          prev.includes(n.id) ? prev.filter((x) => x !== n.id) : prev.length < 3 ? [...prev, n.id] : prev
                        )
                      }
                    />
                    {n.title}
                  </label>
                ))}
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <select className="input-control" value={extractLang} onChange={(e) => setExtractLang(e.target.value)}>
                  <option value="en">English</option>
                  <option value="hi">Hindi</option>
                  <option value="mixed">Hindi + English</option>
                </select>
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  disabled={aiBusy}
                  onClick={async () => {
                    if (extractNoteIds.length === 0) return;
                    setAiBusy(true);
                    try {
                      const ext = await tauriApi.kgAiExtractConcepts(extractNoteIds, extractLang);
                      await loadGraphData();
                      setBanner({ type: "ok", text: `Extracted ${ext.length} pending concept(s) into review queue.` });
                    } catch (err) {
                      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                    } finally {
                      setAiBusy(false);
                    }
                  }}
                >
                  <Sparkles size={12} /> {aiBusy ? "Extracting..." : "Extract Pending Concepts"}
                </button>
              </div>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <div className="card-title">Pending Connection &amp; Conflict Suggestions ({suggestions.length})</div>
              {suggestions.map((s) => (
                <div key={s.id} style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(148,163,184,0.18)", fontSize: 12, display: "flex", flexDirection: "column", gap: 4 }}>
                  <div>
                    <strong style={{ color: s.suggestion_kind === "contradiction" ? "#f87171" : "#38bdf8" }}>
                      [{s.suggestion_kind}]
                    </strong>{" "}
                    {s.source_title} ↔ {s.target_title}
                  </div>
                  <div style={{ color: "#cbd5e1" }}>{s.reason}</div>
                  {s.conflict_nuance && (
                    <div style={{ fontSize: 11, color: "#fbbf24" }}>Nuance Classification: {s.conflict_nuance}</div>
                  )}
                  <div style={{ fontSize: 11, color: "#94a3b8" }}>Evidence: {s.evidence_excerpt}</div>
                  <div style={{ display: "flex", gap: 6, marginTop: 4 }}>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={async () => {
                        await tauriApi.kgReviewSuggestion(s.id, "accepted");
                        await loadGraphData();
                      }}
                    >
                      <Check size={12} /> Approve Connection
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={async () => {
                        await tauriApi.kgReviewSuggestion(s.id, "dismissed");
                        await loadGraphData();
                      }}
                    >
                      <X size={12} /> Dismiss
                    </button>
                  </div>
                </div>
              ))}
            </div>

            <div className="card" style={{ gap: 8 }}>
              <div className="card-title">Pending Extracted Concepts Queue ({concepts.length})</div>
              {concepts.map((c) => (
                <div key={c.id} style={{ padding: 10, borderRadius: 8, background: "#0b1120", border: "1px solid rgba(148,163,184,0.18)", fontSize: 12, display: "flex", flexDirection: "column", gap: 4 }}>
                  <div><strong>[{c.category}] {c.name}</strong> ({c.language})</div>
                  <div style={{ color: "#cbd5e1" }}>{c.definition}</div>
                  {c.source_excerpt && <div style={{ fontSize: 11, color: "#94a3b8" }}>Source quote: {c.source_excerpt}</div>}
                  <div style={{ display: "flex", gap: 6, marginTop: 4 }}>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={async () => {
                        await tauriApi.kgReviewConcept({ conceptId: c.id, decision: "approved" });
                        await loadGraphData();
                      }}
                    >
                      <Check size={12} /> Approve to Graph
                    </button>
                    <button
                      type="button"
                      className="btn btn-sm"
                      onClick={async () => {
                        const editedDef = window.prompt("Correct definition:", c.definition);
                        if (editedDef !== null) {
                          await tauriApi.kgReviewConcept({ conceptId: c.id, definition: editedDef, decision: "approved" });
                          await loadGraphData();
                        }
                      }}
                    >
                      <Pencil size={12} /> Edit &amp; Approve
                    </button>
                    <button
                      type="button"
                      className="btn btn-danger btn-sm"
                      onClick={async () => {
                        await tauriApi.kgReviewConcept({ conceptId: c.id, decision: "rejected" });
                        await loadGraphData();
                      }}
                    >
                      Reject
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </div>
        </div>
      )}

      {/* TABS 4, 5, 6: EXPLORER, CONCEPT MAPS, RESEARCH WORKSPACE */}
      {(tab === "explorer" || tab === "maps" || tab === "research") && (
        <KnowledgePkmPanels
          activeSubTab={tab}
          notes={notes}
          onOpenNoteId={onOpenNoteId}
          onInspectEntityInGraph={(eid) => {
            setCenterId(eid);
            setTab("graph");
          }}
          setBanner={setBanner}
        />
      )}
    </div>
  );
};
