import React, { useEffect, useRef, useState } from "react";
import {
  Compass,
  Download,
  ExternalLink,
  FileText,
  FlaskConical,
  Link2,
  Plus,
  Sparkles,
  Workflow,
} from "lucide-react";
import {
  tauriApi,
  type ConceptMapDetail,
  type ConceptMapRecord,
  type ConceptRecord,
  type KnowledgeExplorerSnapshot,
  type NoteRecord,
  type ResearchProjectDetail,
  type ResearchProjectRecord,
} from "../services/tauri";

interface KnowledgePkmPanelsProps {
  activeSubTab: "explorer" | "maps" | "research";
  notes: NoteRecord[];
  onOpenNoteId: (noteId: string) => void;
  onInspectEntityInGraph: (entityId: string) => void;
  setBanner: (b: { type: "ok" | "err" | "warn"; text: string } | null) => void;
}

export const KnowledgePkmPanels: React.FC<KnowledgePkmPanelsProps> = ({
  activeSubTab,
  notes,
  onOpenNoteId,
  onInspectEntityInGraph,
  setBanner,
}) => {
  // ---- EXPLORER STATE ----
  const [expQ, setExpQ] = useState("");
  const [expMode, setExpMode] = useState<"list" | "relationships" | "concepts">("list");
  const [snapshot, setSnapshot] = useState<KnowledgeExplorerSnapshot | null>(null);
  const [selectedConcept, setSelectedConcept] = useState<ConceptRecord | null>(null);

  // ---- CONCEPT MAP BUILDER STATE ----
  const [maps, setMaps] = useState<ConceptMapRecord[]>([]);
  const [activeMap, setActiveMap] = useState<ConceptMapDetail | null>(null);
  const [newMapTitle, setNewMapTitle] = useState("");
  const [newMapType, setNewMapType] = useState("mind_map");
  const [nodeLabel, setNodeLabel] = useState("");
  const [nodeNotes, setNodeNotes] = useState("");
  const [nodeGroup, setNodeGroup] = useState("");
  const [nodeColor, setNodeColor] = useState("#38bdf8");
  const [edgeSrcId, setEdgeSrcId] = useState("");
  const [edgeTgtId, setEdgeTgtId] = useState("");
  const [edgeLabel, setEdgeLabel] = useState("");
  const [edgeDir, setEdgeDir] = useState("forward");
  const [dragNodeId, setDragNodeId] = useState<string | null>(null);
  const [localCoords, setLocalCoords] = useState<Record<string, { x: number; y: number }>>({});
  const mapSvgRef = useRef<SVGSVGElement | null>(null);

  // ---- RESEARCH WORKSPACE STATE ----
  const [projects, setProjects] = useState<ResearchProjectRecord[]>([]);
  const [activeProj, setActiveProj] = useState<ResearchProjectDetail | null>(null);
  const [projTitle, setProjTitle] = useState("");
  const [projDesc, setProjDesc] = useState("");
  const [projHyp, setProjHyp] = useState("");
  const [newQText, setNewQText] = useState("");
  const [linkNoteId, setLinkNoteId] = useState("");
  const [findType, setFindType] = useState("evidence");
  const [findQId, setFindQId] = useState("");
  const [findSrcId, setFindSrcId] = useState("");
  const [findContent, setFindContent] = useState("");
  const [findExcerpt, setFindExcerpt] = useState("");
  const [findVerified, setFindVerified] = useState(true);
  const [aiProjBusy, setAiProjBusy] = useState(false);

  const loadExplorer = async () => {
    try {
      const snap = await tauriApi.kgExploreKnowledge(expQ || null, 25);
      setSnapshot(snap);
    } catch {
      // Ignore pre-runtime
    }
  };

  const loadMapsAndResearch = async () => {
    try {
      const [mList, pList] = await Promise.all([
        tauriApi.kgListConceptMaps(),
        tauriApi.kgListResearchProjects(),
      ]);
      setMaps(mList);
      setProjects(pList);
    } catch {
      // Ignore pre-runtime
    }
  };

  useEffect(() => {
    if (activeSubTab === "explorer") void loadExplorer();
    else void loadMapsAndResearch();
  }, [activeSubTab, expQ]);

  const handleExportSvg = () => {
    if (!mapSvgRef.current || !activeMap) return;
    const serializer = new XMLSerializer();
    const rawSvg = serializer.serializeToString(mapSvgRef.current);
    const blob = new Blob([rawSvg], { type: "image/svg+xml;charset=utf-8" });
    const url = URL.createObjectURL(blob);
    const a = document.createElement("a");
    a.href = url;
    a.download = `${activeMap.map.title.replace(/[^a-z0-9_-]+/gi, "_")}.svg`;
    a.click();
    URL.revokeObjectURL(url);
  };

  // ==================== EXPLORER VIEW ====================
  if (activeSubTab === "explorer") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><Compass size={15} color="#38bdf8" /> Knowledge &amp; Concept Explorer</span>
            <div style={{ display: "flex", gap: 6 }}>
              <button type="button" className={`btn btn-sm ${expMode === "list" ? "btn-primary" : ""}`} onClick={() => setExpMode("list")}>
                List View
              </button>
              <button type="button" className={`btn btn-sm ${expMode === "relationships" ? "btn-primary" : ""}`} onClick={() => setExpMode("relationships")}>
                Relationship View
              </button>
              <button type="button" className={`btn btn-sm ${expMode === "concepts" ? "btn-primary" : ""}`} onClick={() => setExpMode("concepts")}>
                Concept Detail View
              </button>
            </div>
          </div>
          <input
            className="input-control"
            placeholder="Search global knowledge entities, definitions, and concepts..."
            value={expQ}
            onChange={(e) => setExpQ(e.target.value)}
          />
        </div>

        {expMode === "list" && (
          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">
                {expQ ? `Search Matches (${snapshot?.matched_entities.length ?? 0})` : "Most Connected Entities"}
              </div>
              {(expQ ? snapshot?.matched_entities : snapshot?.most_connected)?.map((e) => (
                <div key={e.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 7, border: "1px solid rgba(148,163,184,0.16)", borderRadius: 7, fontSize: 12 }}>
                  <div>
                    <strong>[{e.entity_type.toUpperCase()}]</strong> {e.title}{" "}
                    <span style={{ color: "#94a3b8" }}>({e.degree} links)</span>
                  </div>
                  <div style={{ display: "flex", gap: 5 }}>
                    <button type="button" className="btn btn-sm" onClick={() => onInspectEntityInGraph(e.id)}>Graph</button>
                    {e.entity_type === "note" && e.ref_id && (
                      <button type="button" className="btn btn-sm" onClick={() => onOpenNoteId(e.ref_id!)}>Open</button>
                    )}
                  </div>
                </div>
              ))}
            </div>

            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Isolated / Unlinked Notes ({snapshot?.isolated_notes.length ?? 0})</div>
              {snapshot?.isolated_notes.map((e) => (
                <div key={e.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: 7, border: "1px solid rgba(251,191,36,0.28)", borderRadius: 7, fontSize: 12 }}>
                  <span>{e.title}</span>
                  <div style={{ display: "flex", gap: 5 }}>
                    <button type="button" className="btn btn-sm" onClick={() => onInspectEntityInGraph(e.id)}>Connect</button>
                    {e.ref_id && <button type="button" className="btn btn-sm" onClick={() => onOpenNoteId(e.ref_id!)}>Open</button>}
                  </div>
                </div>
              ))}
            </div>
          </div>
        )}

        {expMode === "relationships" && (
          <div className="card" style={{ gap: 6 }}>
            <div className="card-title">Recently Added Knowledge Relationships ({snapshot?.recent_relationships.length ?? 0})</div>
            {snapshot?.recent_relationships.map((r) => (
              <div key={r.id} style={{ fontSize: 12, padding: 8, borderRadius: 7, border: "1px solid rgba(148,163,184,0.16)" }}>
                <strong>{r.source_title}</strong> {r.is_bidirectional ? "↔" : "→"}{" "}
                <span style={{ color: "#38bdf8" }}>[{r.custom_label || r.relationship_type}]</span>{" "}
                <strong>{r.target_title}</strong>{" "}
                <span style={{ color: "#94a3b8" }}>({r.origin})</span>
                {r.description ? <div style={{ color: "#cbd5e1", fontSize: 11.5 }}>{r.description}</div> : null}
              </div>
            ))}
          </div>
        )}

        {expMode === "concepts" && (
          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 6 }}>
              <div className="card-title">Approved Concepts ({snapshot?.matched_concepts.length ?? 0})</div>
              {snapshot?.matched_concepts.map((c) => (
                <button
                  key={c.id}
                  type="button"
                  className="recent-row"
                  onClick={() => setSelectedConcept(c)}
                >
                  <span><strong>[{c.category}]</strong> {c.name}</span>
                  <span style={{ fontSize: 11, color: "#94a3b8" }}>{c.language}</span>
                </button>
              ))}
            </div>
            <div className="card" style={{ gap: 8 }}>
              <div className="card-title">Concept Detail</div>
              {selectedConcept ? (
                <>
                  <strong>{selectedConcept.name} ({selectedConcept.category})</strong>
                  <div style={{ fontSize: 12.5, lineHeight: 1.5 }}>{selectedConcept.definition}</div>
                  {selectedConcept.source_excerpt && (
                    <div style={{ fontSize: 11.5, color: "#94a3b8" }}>Source Excerpt: {selectedConcept.source_excerpt}</div>
                  )}
                  {selectedConcept.source_type === "note" && selectedConcept.source_id && (
                    <button type="button" className="btn btn-primary btn-sm" style={{ alignSelf: "flex-start" }} onClick={() => onOpenNoteId(selectedConcept.source_id!)}>
                      <FileText size={12} /> Open Source Note
                    </button>
                  )}
                </>
              ) : (
                <div style={{ fontSize: 12, color: "#94a3b8" }}>Select an approved concept to inspect definition and original source link.</div>
              )}
            </div>
          </div>
        )}
      </div>
    );
  }

  // ==================== VISUAL CONCEPT MAP BUILDER ====================
  if (activeSubTab === "maps") {
    return (
      <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
        <div className="card" style={{ gap: 10 }}>
          <div className="card-head">
            <span className="card-title"><Workflow size={15} color="#38bdf8" /> Visual Concept Map Builder</span>
            {activeMap && (
              <button type="button" className="btn btn-sm" onClick={handleExportSvg}>
                <Download size={12} /> Export SVG
              </button>
            )}
          </div>
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            <input className="input-control" placeholder="New concept map title..." value={newMapTitle} onChange={(e) => setNewMapTitle(e.target.value)} />
            <select className="input-control" value={newMapType} onChange={(e) => setNewMapType(e.target.value)}>
              <option value="mind_map">Mind Map</option>
              <option value="flow_diagram">Flow Diagram</option>
              <option value="concept_map">Hierarchical Concept Map</option>
              <option value="process_map">Process Map</option>
              <option value="revision_map">Revision Map</option>
            </select>
            <button
              type="button"
              className="btn btn-primary btn-sm"
              onClick={async () => {
                if (!newMapTitle.trim()) return;
                const detail = await tauriApi.kgCreateConceptMap(newMapTitle.trim(), newMapType, "");
                setNewMapTitle("");
                setActiveMap(detail);
                setLocalCoords({});
                await loadMapsAndResearch();
              }}
            >
              <Plus size={12} /> Create Map
            </button>
            <select
              className="input-control"
              value={activeMap?.map.id ?? ""}
              onChange={async (e) => {
                if (!e.target.value) return;
                const detail = await tauriApi.kgGetConceptMapDetail(e.target.value);
                setActiveMap(detail);
                setLocalCoords({});
              }}
            >
              <option value="">Open saved map...</option>
              {maps.map((m) => (
                <option key={m.id} value={m.id}>[{m.map_type}] {m.title}</option>
              ))}
            </select>
          </div>
        </div>

        {activeMap && (
          <div className="grid-cards" style={{ gridTemplateColumns: "300px 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <strong style={{ fontSize: 12.5 }}>Add Node</strong>
              <input className="input-control" placeholder="Node label..." value={nodeLabel} onChange={(e) => setNodeLabel(e.target.value)} />
              <input className="input-control" placeholder="Group label (optional)..." value={nodeGroup} onChange={(e) => setNodeGroup(e.target.value)} />
              <textarea className="input-control" style={{ minHeight: 50 }} placeholder="Node notes..." value={nodeNotes} onChange={(e) => setNodeNotes(e.target.value)} />
              <div style={{ display: "flex", gap: 6, alignItems: "center" }}>
                <input type="color" value={nodeColor} onChange={(e) => setNodeColor(e.target.value)} />
                <button
                  type="button"
                  className="btn btn-primary btn-sm"
                  onClick={async () => {
                    if (!nodeLabel.trim()) return;
                    const idx = activeMap.nodes.length;
                    const det = await tauriApi.kgUpsertConceptMapNode({
                      mapId: activeMap.map.id,
                      label: nodeLabel.trim(),
                      notes: nodeNotes,
                      groupLabel: nodeGroup || null,
                      color: nodeColor,
                      x: 110 + (idx % 4) * 165,
                      y: 80 + Math.floor(idx / 4) * 110,
                    });
                    setNodeLabel("");
                    setNodeNotes("");
                    setActiveMap(det);
                  }}
                >
                  Add Node
                </button>
              </div>

              <div style={{ borderTop: "1px solid rgba(148,163,184,0.16)", paddingTop: 8, display: "flex", flexDirection: "column", gap: 6 }}>
                <strong style={{ fontSize: 12.5 }}>Connect Nodes</strong>
                <select className="input-control" value={edgeSrcId} onChange={(e) => setEdgeSrcId(e.target.value)}>
                  <option value="">Source node...</option>
                  {activeMap.nodes.map((n) => <option key={n.id} value={n.id}>{n.label}</option>)}
                </select>
                <select className="input-control" value={edgeTgtId} onChange={(e) => setEdgeTgtId(e.target.value)}>
                  <option value="">Target node...</option>
                  {activeMap.nodes.map((n) => <option key={n.id} value={n.id}>{n.label}</option>)}
                </select>
                <input className="input-control" placeholder="Edge label..." value={edgeLabel} onChange={(e) => setEdgeLabel(e.target.value)} />
                <select className="input-control" value={edgeDir} onChange={(e) => setEdgeDir(e.target.value)}>
                  <option value="forward">Forward (→)</option>
                  <option value="backward">Backward (←)</option>
                  <option value="bidirectional">Bidirectional (↔)</option>
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (!edgeSrcId || !edgeTgtId) return;
                    const det = await tauriApi.kgCreateConceptMapEdge({
                      mapId: activeMap.map.id,
                      sourceNodeId: edgeSrcId,
                      targetNodeId: edgeTgtId,
                      label: edgeLabel,
                      direction: edgeDir,
                    });
                    setEdgeLabel("");
                    setActiveMap(det);
                  }}
                >
                  Connect Edge
                </button>
              </div>
            </div>

            <div className="card" style={{ padding: 8 }}>
              <div style={{ fontSize: 11, color: "#94a3b8", marginBottom: 4 }}>Drag nodes to rearrange; positions save automatically on release.</div>
              <svg
                ref={mapSvgRef}
                viewBox="0 0 760 440"
                style={{ width: "100%", height: 420, background: "#090d16", borderRadius: 8, border: "1px solid rgba(148,163,184,0.2)" }}
                onMouseMove={(e) => {
                  if (!dragNodeId || !mapSvgRef.current) return;
                  const rect = mapSvgRef.current.getBoundingClientRect();
                  const x = ((e.clientX - rect.left) / rect.width) * 760;
                  const y = ((e.clientY - rect.top) / rect.height) * 440;
                  setLocalCoords((prev) => ({ ...prev, [dragNodeId]: { x, y } }));
                }}
                onMouseUp={async () => {
                  if (!dragNodeId) return;
                  const n = activeMap.nodes.find((x) => x.id === dragNodeId);
                  const pos = localCoords[dragNodeId];
                  setDragNodeId(null);
                  if (n && pos) {
                    const det = await tauriApi.kgUpsertConceptMapNode({
                      mapId: activeMap.map.id,
                      nodeId: n.id,
                      label: n.label,
                      notes: n.notes,
                      groupLabel: n.group_label,
                      color: n.color,
                      x: Math.round(pos.x),
                      y: Math.round(pos.y),
                      linkedEntityId: n.linked_entity_id,
                    });
                    setActiveMap(det);
                  }
                }}
              >
                <defs>
                  <marker id="cm-arrow" viewBox="0 0 10 10" refX="10" refY="5" markerWidth="6" markerHeight="6" orient="auto-start-reverse">
                    <path d="M 0 0 L 10 5 L 0 10 z" fill="#64748b" />
                  </marker>
                </defs>
                {activeMap.edges.map((ed) => {
                  const s = activeMap.nodes.find((n) => n.id === ed.source_node_id);
                  const t = activeMap.nodes.find((n) => n.id === ed.target_node_id);
                  if (!s || !t) return null;
                  const sx = localCoords[s.id]?.x ?? s.x;
                  const sy = localCoords[s.id]?.y ?? s.y;
                  const tx = localCoords[t.id]?.x ?? t.x;
                  const ty = localCoords[t.id]?.y ?? t.y;
                  return (
                    <g key={ed.id}>
                      <line
                        x1={sx}
                        y1={sy}
                        x2={tx}
                        y2={ty}
                        stroke="#64748b"
                        strokeWidth={1.8}
                        markerEnd={ed.direction !== "backward" ? "url(#cm-arrow)" : undefined}
                        markerStart={ed.direction !== "forward" ? "url(#cm-arrow)" : undefined}
                      />
                      {ed.label && (
                        <text x={(sx + tx) / 2} y={(sy + ty) / 2 - 5} fill="#cbd5e1" fontSize="10" textAnchor="middle">
                          {ed.label}
                        </text>
                      )}
                    </g>
                  );
                })}
                {activeMap.nodes.map((n) => {
                  const nx = localCoords[n.id]?.x ?? n.x;
                  const ny = localCoords[n.id]?.y ?? n.y;
                  return (
                    <g key={n.id} style={{ cursor: "grab" }} onMouseDown={() => setDragNodeId(n.id)}>
                      <rect x={nx - 62} y={ny - 20} width={124} height={40} rx={8} fill="#0f172a" stroke={n.color} strokeWidth={2} />
                      <text x={nx} y={ny + 4} fill="#f8fafc" fontSize="11" fontWeight="600" textAnchor="middle">
                        {n.label.slice(0, 18)}
                      </text>
                      {n.group_label && (
                        <text x={nx} y={ny - 24} fill="#94a3b8" fontSize="9.5" textAnchor="middle">
                          {n.group_label}
                        </text>
                      )}
                    </g>
                  );
                })}
              </svg>
            </div>
          </div>
        )}
      </div>
    );
  }

  // ==================== RESEARCH WORKSPACE ====================
  return (
    <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
      <div className="card" style={{ gap: 10 }}>
        <div className="card-head">
          <span className="card-title"><FlaskConical size={15} color="#38bdf8" /> Research Projects Workspace</span>
        </div>
        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr 1fr auto", gap: 8 }}>
          <input className="input-control" placeholder="Project title..." value={projTitle} onChange={(e) => setProjTitle(e.target.value)} />
          <input className="input-control" placeholder="Description..." value={projDesc} onChange={(e) => setProjDesc(e.target.value)} />
          <input className="input-control" placeholder="Working hypothesis..." value={projHyp} onChange={(e) => setProjHyp(e.target.value)} />
          <button
            type="button"
            className="btn btn-primary btn-sm"
            onClick={async () => {
              if (!projTitle.trim()) return;
              const det = await tauriApi.kgCreateResearchProject(projTitle.trim(), projDesc, projHyp);
              setProjTitle("");
              setProjDesc("");
              setProjHyp("");
              setActiveProj(det);
              await loadMapsAndResearch();
            }}
          >
            New Project
          </button>
        </div>

        <select
          className="input-control"
          value={activeProj?.project.id ?? ""}
          onChange={async (e) => {
            if (!e.target.value) return;
            const det = await tauriApi.kgGetResearchProjectDetail(e.target.value);
            setActiveProj(det);
          }}
        >
          <option value="">Select research project ({projects.length})...</option>
          {projects.map((p) => <option key={p.id} value={p.id}>{p.title} ({p.status})</option>)}
        </select>
      </div>

      {activeProj && (
        <div style={{ display: "flex", flexDirection: "column", gap: 14 }}>
          <div className="card" style={{ gap: 8 }}>
            <div className="card-head">
              <div>
                <strong>{activeProj.project.title}</strong>
                {activeProj.project.hypothesis && (
                  <div style={{ fontSize: 12, color: "#94a3b8" }}>Hypothesis: {activeProj.project.hypothesis}</div>
                )}
              </div>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={aiProjBusy}
                onClick={async () => {
                  setAiProjBusy(true);
                  try {
                    const up = await tauriApi.kgAiGenerateResearchSummary(activeProj.project.id);
                    setActiveProj(up);
                    setBanner({ type: "ok", text: "Generated unverified AI research summary draft linked to project sources." });
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  } finally {
                    setAiProjBusy(false);
                  }
                }}
              >
                <Sparkles size={12} /> {aiProjBusy ? "Summarizing..." : "AI Draft Summary"}
              </button>
            </div>
          </div>

          <div className="grid-cards" style={{ gridTemplateColumns: "1fr 1fr" }}>
            <div className="card" style={{ gap: 8 }}>
              <strong style={{ fontSize: 12.5 }}>Research Questions ({activeProj.questions.length})</strong>
              <div style={{ display: "flex", gap: 6 }}>
                <input className="input-control" style={{ flex: 1 }} placeholder="Add research question..." value={newQText} onChange={(e) => setNewQText(e.target.value)} />
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    if (!newQText.trim()) return;
                    const up = await tauriApi.kgAddResearchQuestion(activeProj.project.id, newQText.trim());
                    setNewQText("");
                    setActiveProj(up);
                  }}
                >
                  Add
                </button>
              </div>
              {activeProj.questions.map((q) => (
                <div key={q.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(148,163,184,0.16)" }}>
                  [{q.status}] {q.question_text}
                </div>
              ))}
            </div>

            <div className="card" style={{ gap: 8 }}>
              <strong style={{ fontSize: 12.5 }}>Linked Sources ({activeProj.sources.length})</strong>
              <div style={{ display: "flex", gap: 6 }}>
                <select className="input-control" style={{ flex: 1 }} value={linkNoteId} onChange={(e) => setLinkNoteId(e.target.value)}>
                  <option value="">Link private note...</option>
                  {notes.map((n) => <option key={n.id} value={n.id}>{n.title}</option>)}
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={async () => {
                    const n = notes.find((x) => x.id === linkNoteId);
                    if (!n) return;
                    const up = await tauriApi.kgLinkResearchSource({
                      projectId: activeProj.project.id,
                      sourceType: "note",
                      sourceId: n.id,
                      title: n.title,
                      isExternal: false,
                    });
                    setActiveProj(up);
                  }}
                >
                  <Link2 size={12} /> Link
                </button>
              </div>
              {activeProj.sources.map((s) => (
                <div key={s.id} style={{ fontSize: 12, padding: 6, borderRadius: 6, border: "1px solid rgba(148,163,184,0.16)" }}>
                  <strong>[{s.is_external ? "EXTERNAL" : "PRIVATE"}]</strong> {s.title}
                  {s.url && <ExternalLink size={11} style={{ marginLeft: 5 }} />}
                </div>
              ))}
            </div>
          </div>

          <div className="card" style={{ gap: 8 }}>
            <strong style={{ fontSize: 12.5 }}>Findings &amp; Evidence (Every Finding Must Cite a Linked Source)</strong>
            <div style={{ display: "grid", gridTemplateColumns: "150px 1fr 1fr auto", gap: 6 }}>
              <select className="input-control" value={findType} onChange={(e) => setFindType(e.target.value)}>
                <option value="evidence">Evidence</option>
                <option value="hypothesis">Hypothesis</option>
                <option value="contradiction">Contradiction</option>
              </select>
              <select className="input-control" value={findSrcId} onChange={(e) => setFindSrcId(e.target.value)}>
                <option value="">Supporting source (required)...</option>
                {activeProj.sources.map((s) => <option key={s.id} value={s.id}>{s.title}</option>)}
              </select>
              <select className="input-control" value={findQId} onChange={(e) => setFindQId(e.target.value)}>
                <option value="">Optional question...</option>
                {activeProj.questions.map((q) => <option key={q.id} value={q.id}>{q.question_text}</option>)}
              </select>
              <label style={{ fontSize: 12, display: "flex", alignItems: "center", gap: 4 }}>
                <input type="checkbox" checked={findVerified} onChange={(e) => setFindVerified(e.target.checked)} /> Verified
              </label>
            </div>
            <input className="input-control" placeholder="Finding statement..." value={findContent} onChange={(e) => setFindContent(e.target.value)} />
            <div style={{ display: "flex", gap: 8 }}>
              <input className="input-control" style={{ flex: 1 }} placeholder="Exact supporting excerpt / page ref..." value={findExcerpt} onChange={(e) => setFindExcerpt(e.target.value)} />
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={async () => {
                  try {
                    const up = await tauriApi.kgAddResearchFinding({
                      projectId: activeProj.project.id,
                      questionId: findQId || null,
                      findingType: findType,
                      content: findContent,
                      sourceRefId: findSrcId,
                      sourceExcerpt: findExcerpt,
                      isVerified: findVerified,
                    });
                    setFindContent("");
                    setFindExcerpt("");
                    setActiveProj(up);
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                Save Finding
              </button>
            </div>

            {activeProj.findings.map((f) => (
              <div key={f.id} style={{ fontSize: 12, padding: 8, borderRadius: 7, background: "#0b1120", border: "1px solid rgba(148,163,184,0.16)" }}>
                <strong>[{f.finding_type.toUpperCase()}]</strong>{" "}
                <span style={{ color: f.is_verified ? "#34d399" : "#fbbf24" }}>
                  ({f.is_verified ? "Verified Finding" : "Unverified Draft"})
                </span>{" "}
                — {f.content}
                <div style={{ fontSize: 11, color: "#94a3b8", marginTop: 3 }}>
                  Source: <strong>{f.source_title}</strong> {f.source_excerpt ? `· Excerpt: "${f.source_excerpt}"` : ""}
                </div>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  );
};
