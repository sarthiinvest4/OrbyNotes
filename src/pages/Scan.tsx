import React, { useCallback, useEffect, useRef, useState } from "react";
import { open as openNativeDialog } from "@tauri-apps/plugin-dialog";
import {
  ArrowDown,
  ArrowUp,
  Camera,
  CheckCircle2,
  Copy,
  Crop,
  FilePlus,
  FileText,
  FileUp,
  ImagePlus,
  Link2,
  Play,
  RefreshCw,
  RotateCcw,
  RotateCw,
  ScanLine,
  ScanText,
  Sliders,
  Square,
  Trash2,
  XCircle,
} from "lucide-react";
import {
  base64ToUint8Array,
  openPdfFromBytes,
  renderPdfPageIncremental,
} from "../services/pdfProcessor";
import {
  isTauriRuntime,
  tauriApi,
  type CropRect,
  type DocumentDetail,
  type DocumentPageView,
  type DocumentRecord,
  type NormalizedQuad,
  type NoteRecord,
  type OcrStatus,
} from "../services/tauri";

interface ScanProps {
  ocrStatus: OcrStatus | null;
  notes: NoteRecord[];
  initialDocumentId?: string | null;
  onRefreshDiagnostics: () => Promise<void>;
  onNoteCreatedOrUpdated: (note: NoteRecord) => Promise<void>;
}

const ENHANCEMENTS = [
  { id: "original", label: "Original" },
  { id: "grayscale", label: "Grayscale" },
  { id: "bw", label: "Black & White" },
  { id: "adaptive_threshold", label: "Adaptive Threshold" },
  { id: "contrast", label: "Contrast Boost" },
  { id: "sharpen", label: "Sharpen" },
];

export const Scan: React.FC<ScanProps> = ({
  ocrStatus,
  notes,
  initialDocumentId,
  onRefreshDiagnostics,
  onNoteCreatedOrUpdated,
}) => {
  const [documents, setDocuments] = useState<DocumentRecord[]>([]);
  const [activeDoc, setActiveDoc] = useState<DocumentDetail | null>(null);
  const [activePageId, setActivePageId] = useState<string | null>(null);
  const [thumbs, setThumbs] = useState<Record<string, string>>({});
  const [previewUrl, setPreviewUrl] = useState<string | null>(null);
  const [compareOriginal, setCompareOriginal] = useState(false);

  // Image CV / Enhancement controls
  const [rotation, setRotation] = useState(0);
  const [enhancement, setEnhancement] = useState("original");
  const [brightness, setBrightness] = useState(0);
  const [contrast, setContrast] = useState(1.0);
  const [cropEnabled, setCropEnabled] = useState(false);
  const [crop, setCrop] = useState<CropRect>({ x: 0.05, y: 0.05, width: 0.9, height: 0.9 });
  const [detectedQuad, setDetectedQuad] = useState<NormalizedQuad | null>(null);

  // OCR & PDF incremental state
  const [ocrLang, setOcrLang] = useState("eng+hin");
  const [ocrPsm, setOcrPsm] = useState(6);
  const [forcePdfOcr, setForcePdfOcr] = useState(false);
  const [correctedText, setCorrectedText] = useState("");
  const [showRawExtracted, setShowRawExtracted] = useState(false);
  const [lastOcrTimeMs, setLastOcrTimeMs] = useState<number | null>(null);
  const [progressText, setProgressText] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);
  const [banner, setBanner] = useState<{ type: "ok" | "err" | "warn"; text: string } | null>(null);

  // Linking / Note Append state
  const [appendTargetNoteId, setAppendTargetNoteId] = useState("");
  const [pendingAppendConfirm, setPendingAppendConfirm] = useState(false);

  // Camera state
  const [cameraOpen, setCameraOpen] = useState(false);
  const [cameras, setCameras] = useState<MediaDeviceInfo[]>([]);
  const [selectedDeviceId, setSelectedDeviceId] = useState("");
  const [retakeTargetPageId, setRetakeTargetPageId] = useState<string | null>(null);
  const videoRef = useRef<HTMLVideoElement | null>(null);
  const streamRef = useRef<MediaStream | null>(null);
  const cancelRef = useRef(false);

  const activePage: DocumentPageView | null =
    activeDoc?.pages.find((p) => p.id === activePageId) ?? activeDoc?.pages[0] ?? null;

  const loadDocumentsList = useCallback(async () => {
    if (!isTauriRuntime()) return;
    const list = await tauriApi.listDocuments();
    setDocuments(list);
  }, []);

  const openDocument = useCallback(async (docId: string) => {
    const detail = await tauriApi.getDocumentDetail(docId);
    setActiveDoc(detail);
    setActivePageId(detail.pages[0]?.id ?? null);

    // Load low-resolution thumbnails sequentially to minimize peak RAM on 8GB PCs
    const loadedThumbs: Record<string, string> = {};
    for (const p of detail.pages) {
      try {
        loadedThumbs[p.id] = await tauriApi.readDocumentImage(p.id, "thumbnail");
      } catch {
        // Ignore missing thumbnail
      }
    }
    setThumbs(loadedThumbs);
  }, []);

  useEffect(() => {
    void loadDocumentsList();
  }, [loadDocumentsList]);

  useEffect(() => {
    if (initialDocumentId) {
      void openDocument(initialDocumentId);
    }
  }, [initialDocumentId, openDocument]);

  // Sync active page editor state & load single full-page preview
  useEffect(() => {
    if (!activePage) {
      setPreviewUrl(null);
      setCorrectedText("");
      return;
    }
    setRotation(activePage.rotation);
    setEnhancement(activePage.enhancement_mode || "original");
    setCorrectedText(activePage.corrected_text || activePage.extracted_text || "");
    setDetectedQuad(null);
    if (activePage.crop_json) {
      try {
        const parsed = JSON.parse(activePage.crop_json) as CropRect | null;
        if (parsed) {
          setCrop(parsed);
          setCropEnabled(true);
        }
      } catch {
        setCropEnabled(false);
      }
    } else {
      setCropEnabled(false);
    }

    const variant =
      !compareOriginal && activePage.processed_image_path ? "processed" : "original";
    tauriApi
      .readDocumentImage(activePage.id, variant)
      .then(setPreviewUrl)
      .catch(() => setPreviewUrl(null));
  }, [activePage?.id, activePage?.processed_image_path, compareOriginal]);

  // Stop camera stream on unmount
  useEffect(() => {
    return () => {
      streamRef.current?.getTracks().forEach((t) => t.stop());
    };
  }, []);

  const stopCamera = () => {
    streamRef.current?.getTracks().forEach((t) => t.stop());
    streamRef.current = null;
    setCameraOpen(false);
    setRetakeTargetPageId(null);
  };

  const startCamera = async (deviceId?: string, retakePageId?: string) => {
    setBanner(null);
    if (!navigator.mediaDevices?.getUserMedia) {
      setBanner({
        type: "warn",
        text: "Camera API unavailable in this environment. Use Import Image or Import PDF instead.",
      });
      return;
    }
    try {
      streamRef.current?.getTracks().forEach((t) => t.stop());
      const stream = await navigator.mediaDevices.getUserMedia({
        video: deviceId ? { deviceId: { exact: deviceId } } : { facingMode: "environment" },
      });
      streamRef.current = stream;
      const devices = await navigator.mediaDevices.enumerateDevices();
      const videoDevices = devices.filter((d) => d.kind === "videoinput");
      setCameras(videoDevices);
      if (!deviceId && videoDevices[0]) {
        setSelectedDeviceId(videoDevices[0].deviceId);
      }
      setRetakeTargetPageId(retakePageId ?? null);
      setCameraOpen(true);
      requestAnimationFrame(() => {
        if (videoRef.current) {
          videoRef.current.srcObject = stream;
        }
      });
    } catch (err) {
      setBanner({
        type: "warn",
        text: `Camera permission/hardware unavailable (${err instanceof Error ? err.message : String(err)}). Use Import Image or Import PDF.`,
      });
    }
  };

  const captureCameraFrame = async () => {
    const video = videoRef.current;
    if (!video || !video.videoWidth) return;
    const canvas = document.createElement("canvas");
    canvas.width = video.videoWidth;
    canvas.height = video.videoHeight;
    const ctx = canvas.getContext("2d");
    if (!ctx) return;
    ctx.drawImage(video, 0, 0);
    const pngDataUrl = canvas.toDataURL("image/png");
    canvas.width = 0;
    canvas.height = 0;

    setBusy(true);
    try {
      if (retakeTargetPageId && activeDoc) {
        await tauriApi.retakeDocumentPage(retakeTargetPageId, pngDataUrl);
        await openDocument(activeDoc.document.id);
        setBanner({ type: "ok", text: "Page retaken and original snapshot updated." });
        stopCamera();
      } else {
        const detail = await tauriApi.importImageBytes({
          documentId: activeDoc?.document.id ?? null,
          title: activeDoc ? activeDoc.document.title : `Camera Scan ${new Date().toLocaleTimeString()}`,
          filename: `camera_${Date.now()}.png`,
          base64Data: pngDataUrl,
          docType: "camera",
        });
        await loadDocumentsList();
        await openDocument(detail.document.id);
        setActivePageId(detail.pages[detail.pages.length - 1]?.id ?? null);
        setBanner({
          type: "ok",
          text: `Captured page ${detail.pages.length} locally. Capture more pages or close camera.`,
        });
      }
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleImportImages = async () => {
    setBanner(null);
    if (!isTauriRuntime()) {
      setBanner({ type: "warn", text: "Launch with `npm run tauri dev` for native file import." });
      return;
    }
    try {
      const selected = await openNativeDialog({
        multiple: true,
        title: "Import Document Images (OrbyNotes)",
        filters: [
          { name: "Images", extensions: ["jpg", "jpeg", "png", "webp", "tif", "tiff"] },
        ],
      });
      if (!selected) return;
      const paths = Array.isArray(selected) ? selected : [selected];
      setBusy(true);
      setProgressText(`Importing ${paths.length} image(s)...`);
      const detail = await tauriApi.importDocumentImages(paths);
      await loadDocumentsList();
      await openDocument(detail.document.id);
      setBanner({
        type: "ok",
        text: `Imported ${detail.pages.length} image page(s). Original files preserved safely.`,
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
      setProgressText(null);
    }
  };

  const processPdfIncrementally = async (docId: string, maxPagesToProcess?: number) => {
    cancelRef.current = false;
    setBusy(true);
    try {
      setProgressText("Opening local PDF stream...");
      const pdfB64 = await tauriApi.readDocumentPdf(docId);
      const pdf = await openPdfFromBytes(base64ToUint8Array(pdfB64));
      const total = pdf.numPages;
      const count = maxPagesToProcess ? Math.min(total, maxPagesToProcess) : total;

      for (let p = 1; p <= count; p++) {
        if (cancelRef.current) {
          setBanner({ type: "warn", text: `Cancelled PDF processing after page ${p - 1}.` });
          break;
        }
        setProgressText(`Rendering & processing PDF page ${p} of ${total} (8GB RAM incremental)...`);
        const rendered = await renderPdfPageIncremental(pdf, p, 1.5);
        await tauriApi.extractTextFromPdfPage({
          documentId: docId,
          pageNumber: p,
          pngBase64: rendered.pngDataUrl,
          extractedPdfText: rendered.textLayer,
          forceOcr: forcePdfOcr,
          language: ocrLang,
          psm: ocrPsm,
        });
      }
      await pdf.cleanup();
      await loadDocumentsList();
      await openDocument(docId);
      if (!cancelRef.current) {
        setBanner({
          type: "ok",
          text: `Processed ${count} of ${total} PDF page(s) incrementally.`,
        });
      }
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
      setProgressText(null);
    }
  };

  const handleImportPdf = async () => {
    setBanner(null);
    if (!isTauriRuntime()) {
      setBanner({ type: "warn", text: "Launch with `npm run tauri dev` for native PDF import." });
      return;
    }
    try {
      const selected = await openNativeDialog({
        multiple: false,
        title: "Import PDF Document (OrbyNotes)",
        filters: [{ name: "PDF Documents", extensions: ["pdf"] }],
      });
      if (!selected || Array.isArray(selected)) return;
      setBusy(true);
      setProgressText("Validating and storing original PDF...");
      const detail = await tauriApi.importPdfDocument(selected);
      await processPdfIncrementally(detail.document.id);
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
      setBusy(false);
      setProgressText(null);
    }
  };

  const handleAutoDetectBounds = async () => {
    if (!activePage) return;
    setBusy(true);
    try {
      const res = await tauriApi.detectDocumentCorners(activePage.id);
      if (res.detected && res.quad) {
        setDetectedQuad(res.quad);
        setCrop({
          x: res.quad.tl.x,
          y: res.quad.tl.y,
          width: Math.max(0.1, res.quad.tr.x - res.quad.tl.x),
          height: Math.max(0.1, res.quad.bl.y - res.quad.tl.y),
        });
        setCropEnabled(true);
      }
      setBanner({ type: res.detected ? "ok" : "warn", text: res.message });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleApplyPageEdits = async () => {
    if (!activePage || !activeDoc) return;
    setBusy(true);
    try {
      const updated = await tauriApi.applyPageProcessing(activePage.id, {
        rotation,
        enhancement,
        brightness,
        contrast,
        crop: cropEnabled ? crop : null,
        quad: cropEnabled ? detectedQuad : null,
      });
      setCompareOriginal(false);
      await openDocument(activeDoc.document.id);
      setActivePageId(updated.id);
      setBanner({
        type: "ok",
        text: "Saved enhanced/cropped page separately; original image remains untouched.",
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  };

  const handleRunPageOcr = async () => {
    if (!activePage || !activeDoc) return;
    setBusy(true);
    setProgressText(`Running Tesseract OCR (${ocrLang}) on page ${activePage.page_number}...`);
    try {
      const res = await tauriApi.extractTextFromImage(activePage.id, ocrLang, ocrPsm);
      setLastOcrTimeMs(res.processing_time_ms);
      await openDocument(activeDoc.document.id);
      setBanner({
        type: res.warning ? "warn" : "ok",
        text:
          res.warning ??
          `OCR extracted ${res.word_count} words in ${res.processing_time_ms} ms${
            res.confidence !== null ? ` (avg confidence ${res.confidence}%)` : ""
          }.`,
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
      setProgressText(null);
    }
  };

  const handleRunAllPagesOcr = async () => {
    if (!activeDoc) return;
    cancelRef.current = false;
    setBusy(true);
    setProgressText(`Running sequential OCR (${ocrLang}) across ${activeDoc.pages.length} page(s)...`);
    try {
      const summary = await tauriApi.processDocumentOcr({
        documentId: activeDoc.document.id,
        language: ocrLang,
        psm: ocrPsm,
      });
      setLastOcrTimeMs(summary.total_time_ms);
      await openDocument(activeDoc.document.id);
      setBanner({
        type: summary.cancelled ? "warn" : "ok",
        text: summary.cancelled
          ? `OCR cancelled after ${summary.processed_pages} page(s).`
          : `Processed ${summary.processed_pages} page(s) in ${summary.total_time_ms} ms.`,
      });
    } catch (err) {
      setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
      setProgressText(null);
    }
  };

  const handleCancelOperation = async () => {
    cancelRef.current = true;
    await tauriApi.cancelOcrProcessing().catch(() => {});
  };

  const handleMovePageOrder = async (pageId: string, delta: -1 | 1) => {
    if (!activeDoc) return;
    const ids = activeDoc.pages.map((p) => p.id);
    const idx = ids.indexOf(pageId);
    const target = idx + delta;
    if (idx < 0 || target < 0 || target >= ids.length) return;
    [ids[idx], ids[target]] = [ids[target], ids[idx]];
    const updated = await tauriApi.reorderDocumentPages(activeDoc.document.id, ids);
    setActiveDoc(updated);
  };

  const handleRemovePage = async (pageId: string) => {
    if (!activeDoc) return;
    if (!window.confirm("Remove this page from the document? This updates page numbering.")) {
      return;
    }
    const updated = await tauriApi.removeDocumentPage(activeDoc.document.id, pageId, true);
    setActiveDoc(updated);
    setActivePageId(updated.pages[0]?.id ?? null);
  };

  return (
    <div className="content-scroll" style={{ display: "flex", flexDirection: "column", gap: 16 }}>
      {/* Scanner Dashboard Header */}
      <div className="card" style={{ gap: 12 }}>
        <div className="card-head">
          <div className="card-title">
            <ScanLine size={17} color="#38bdf8" />
            <span>Document Scanner &amp; OCR Studio (Phase 2)</span>
          </div>
          <div style={{ display: "flex", flexWrap: "wrap", gap: 8 }}>
            <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleImportImages()} disabled={busy}>
              <ImagePlus size={14} /> Import Image(s)
            </button>
            <button type="button" className="btn btn-primary btn-sm" onClick={() => void handleImportPdf()} disabled={busy}>
              <FileUp size={14} /> Import PDF
            </button>
            <button
              type="button"
              className="btn btn-sm"
              onClick={() => (cameraOpen ? stopCamera() : void startCamera())}
              disabled={busy}
            >
              <Camera size={14} /> {cameraOpen ? "Close Camera" : "Scan with Camera"}
            </button>
            <button type="button" className="btn btn-sm" onClick={() => void onRefreshDiagnostics()}>
              <RefreshCw size={13} />
            </button>
          </div>
        </div>

        <div style={{ display: "flex", flexWrap: "wrap", gap: 12, fontSize: 12, color: "#94a3b8" }}>
          <span>
            Tesseract OCR:{" "}
            <strong style={{ color: ocrStatus?.available ? "#34d399" : "#fbbf24" }}>
              {ocrStatus?.available ? ocrStatus.version ?? "Ready" : "Not Installed"}
            </strong>
          </span>
          <span>
            Languages:{" "}
            <strong>
              eng ({ocrStatus?.eng_available ? "OK" : "Missing"}) · hin (
              {ocrStatus?.hin_available ? "OK" : "Missing"})
            </strong>
          </span>
          <span title={ocrStatus?.handwriting_status}>
            Handwriting OCR: <strong style={{ color: "#fbbf24" }}>Experimental (Manual Correction)</strong>
          </span>
        </div>

        {ocrStatus?.error && (
          <div className="banner-notice banner-warn">
            {ocrStatus.error} — {ocrStatus.install_instructions}
          </div>
        )}
        {banner && (
          <div className={`banner-notice ${banner.type === "ok" ? "banner-ok" : banner.type === "warn" ? "banner-warn" : "banner-err"}`}>
            {banner.text}
          </div>
        )}
        {progressText && (
          <div className="banner-notice banner-ok" style={{ display: "flex", justifyContent: "space-between", alignItems: "center" }}>
            <span>{progressText}</span>
            <button type="button" className="btn btn-sm btn-danger" onClick={() => void handleCancelOperation()}>
              <XCircle size={13} /> Cancel
            </button>
          </div>
        )}
      </div>

      {/* Live Camera Capture Panel */}
      {cameraOpen && (
        <div className="card">
          <div className="card-head">
            <div className="card-title">
              <Camera size={15} /> {retakeTargetPageId ? "Retake Page" : "Live Camera Capture"}
            </div>
            <div style={{ display: "flex", gap: 8 }}>
              {cameras.length > 1 && (
                <select
                  className="input-control"
                  value={selectedDeviceId}
                  onChange={(e) => {
                    setSelectedDeviceId(e.target.value);
                    void startCamera(e.target.value, retakeTargetPageId ?? undefined);
                  }}
                >
                  {cameras.map((c, idx) => (
                    <option key={c.deviceId} value={c.deviceId}>
                      {c.label || `Camera ${idx + 1}`}
                    </option>
                  ))}
                </select>
              )}
              <button type="button" className="btn btn-primary btn-sm" onClick={() => void captureCameraFrame()} disabled={busy}>
                <Square size={13} /> Capture Page
              </button>
              <button type="button" className="btn btn-sm" onClick={stopCamera}>
                Done
              </button>
            </div>
          </div>
          <video
            ref={videoRef}
            autoPlay
            playsInline
            style={{ width: "100%", maxHeight: 320, borderRadius: 8, background: "#020617" }}
          />
        </div>
      )}

      {/* Recent Documents Strip */}
      <div className="card">
        <div className="card-head">
          <div className="card-title">
            <FileText size={15} /> Recent Documents ({documents.length})
          </div>
        </div>
        {documents.length === 0 ? (
          <div className="card-body">
            No scanned or imported documents yet. Import an image, PDF, or capture with your camera.
          </div>
        ) : (
          <div style={{ display: "flex", gap: 8, flexWrap: "wrap" }}>
            {documents.map((d) => (
              <button
                key={d.id}
                type="button"
                className={`btn btn-sm ${activeDoc?.document.id === d.id ? "btn-primary" : ""}`}
                onClick={() => void openDocument(d.id)}
              >
                {d.title} ({d.document_type.toUpperCase()} · {d.page_count}p)
              </button>
            ))}
          </div>
        )}
      </div>

      {/* 3-Pane Document Workspace */}
      {activeDoc && (
        <div
          style={{
            display: "grid",
            gridTemplateColumns: "210px 1.15fr 1fr",
            gap: 14,
            minHeight: 540,
          }}
        >
          {/* Left: Page Thumbnails & Multipage Management */}
          <aside className="card" style={{ padding: 10, overflowY: "auto" }}>
            <div className="card-head">
              <strong style={{ fontSize: 12 }}>Pages ({activeDoc.pages.length})</strong>
              <button
                type="button"
                className="btn btn-sm"
                title="Run OCR on all pages"
                disabled={busy || activeDoc.pages.length === 0}
                onClick={() => void handleRunAllPagesOcr()}
              >
                <Play size={12} /> All
              </button>
            </div>

            {activeDoc.document.document_type === "pdf" && (
              <label style={{ fontSize: 11, color: "#94a3b8", display: "flex", gap: 5, alignItems: "center" }}>
                <input
                  type="checkbox"
                  checked={forcePdfOcr}
                  onChange={(e) => setForcePdfOcr(e.target.checked)}
                />
                Force OCR on text PDFs
              </label>
            )}

            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              {activeDoc.pages.map((p, idx) => (
                <div
                  key={p.id}
                  onClick={() => setActivePageId(p.id)}
                  style={{
                    border:
                      activePage?.id === p.id
                        ? "1px solid #38bdf8"
                        : "1px solid rgba(148,163,184,0.16)",
                    borderRadius: 8,
                    padding: 6,
                    cursor: "pointer",
                    background: activePage?.id === p.id ? "rgba(56,189,248,0.1)" : "#0b1120",
                  }}
                >
                  {thumbs[p.id] && (
                    <img
                      src={thumbs[p.id]}
                      alt={`Page ${p.page_number}`}
                      style={{ width: "100%", borderRadius: 4, maxHeight: 120, objectFit: "contain" }}
                    />
                  )}
                  <div style={{ display: "flex", justifyContent: "space-between", alignItems: "center", marginTop: 4, fontSize: 11 }}>
                    <span>Page {p.page_number}</span>
                    <span style={{ color: p.processing_status === "completed" || p.processing_status === "pdf_text" ? "#34d399" : "#94a3b8" }}>
                      {p.processing_status}
                    </span>
                  </div>
                  <div style={{ display: "flex", gap: 4, marginTop: 4 }}>
                    <button
                      type="button"
                      className="tool-btn"
                      disabled={idx === 0}
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleMovePageOrder(p.id, -1);
                      }}
                    >
                      <ArrowUp size={11} />
                    </button>
                    <button
                      type="button"
                      className="tool-btn"
                      disabled={idx === activeDoc.pages.length - 1}
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleMovePageOrder(p.id, 1);
                      }}
                    >
                      <ArrowDown size={11} />
                    </button>
                    <button
                      type="button"
                      className="tool-btn"
                      title="Retake with camera"
                      onClick={(e) => {
                        e.stopPropagation();
                        void startCamera(selectedDeviceId || undefined, p.id);
                      }}
                    >
                      <Camera size={11} />
                    </button>
                    <button
                      type="button"
                      className="tool-btn"
                      title="Remove page"
                      onClick={(e) => {
                        e.stopPropagation();
                        void handleRemovePage(p.id);
                      }}
                    >
                      <Trash2 size={11} color="#f87171" />
                    </button>
                  </div>
                </div>
              ))}
            </div>
          </aside>

          {/* Center: Document Preview + Crop / Rotate / Enhancement Controls */}
          <section className="card" style={{ gap: 10 }}>
            <div className="card-head">
              <strong style={{ fontSize: 13 }}>
                {activeDoc.document.title} — Page {activePage?.page_number ?? 1}
              </strong>
              <div style={{ display: "flex", gap: 6 }}>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setRotation((r) => (r + 270) % 360)}
                  title="Rotate 90° left"
                >
                  <RotateCcw size={13} />
                </button>
                <button
                  type="button"
                  className="btn btn-sm"
                  onClick={() => setRotation((r) => (r + 90) % 360)}
                  title="Rotate 90° right"
                >
                  <RotateCw size={13} />
                </button>
                <button type="button" className="btn btn-sm" onClick={() => void handleAutoDetectBounds()} disabled={busy || !activePage}>
                  <Crop size={13} /> Auto-Detect
                </button>
                <button
                  type="button"
                  className={`btn btn-sm ${compareOriginal ? "btn-primary" : ""}`}
                  onClick={() => setCompareOriginal((v) => !v)}
                >
                  {compareOriginal ? "Showing Original" : "Compare Original"}
                </button>
              </div>
            </div>

            <div style={{ display: "flex", flexWrap: "wrap", gap: 8, alignItems: "center", fontSize: 12 }}>
              <Sliders size={13} color="#38bdf8" />
              <select
                className="input-control"
                value={enhancement}
                onChange={(e) => setEnhancement(e.target.value)}
                aria-label="Enhancement mode"
              >
                {ENHANCEMENTS.map((e) => (
                  <option key={e.id} value={e.id}>
                    {e.label}
                  </option>
                ))}
              </select>
              <label style={{ display: "flex", alignItems: "center", gap: 4 }}>
                Bright
                <input
                  type="range"
                  min={-40}
                  max={40}
                  value={brightness}
                  onChange={(e) => setBrightness(Number(e.target.value))}
                />
              </label>
              <label style={{ display: "flex", alignItems: "center", gap: 4 }}>
                Contrast
                <input
                  type="range"
                  min={0.6}
                  max={1.8}
                  step={0.1}
                  value={contrast}
                  onChange={(e) => setContrast(Number(e.target.value))}
                />
              </label>
              <label style={{ display: "flex", alignItems: "center", gap: 4 }}>
                <input
                  type="checkbox"
                  checked={cropEnabled}
                  onChange={(e) => setCropEnabled(e.target.checked)}
                />
                Manual Crop
              </label>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                onClick={() => void handleApplyPageEdits()}
                disabled={busy || !activePage}
              >
                Apply Edits
              </button>
            </div>

            {cropEnabled && (
              <div style={{ display: "grid", gridTemplateColumns: "repeat(4, 1fr)", gap: 6, fontSize: 11 }}>
                <label>
                  Left ({Math.round(crop.x * 100)}%)
                  <input
                    type="range"
                    min={0}
                    max={0.7}
                    step={0.02}
                    value={crop.x}
                    onChange={(e) => setCrop({ ...crop, x: Number(e.target.value) })}
                  />
                </label>
                <label>
                  Top ({Math.round(crop.y * 100)}%)
                  <input
                    type="range"
                    min={0}
                    max={0.7}
                    step={0.02}
                    value={crop.y}
                    onChange={(e) => setCrop({ ...crop, y: Number(e.target.value) })}
                  />
                </label>
                <label>
                  Width ({Math.round(crop.width * 100)}%)
                  <input
                    type="range"
                    min={0.2}
                    max={1}
                    step={0.02}
                    value={crop.width}
                    onChange={(e) => setCrop({ ...crop, width: Number(e.target.value) })}
                  />
                </label>
                <label>
                  Height ({Math.round(crop.height * 100)}%)
                  <input
                    type="range"
                    min={0.2}
                    max={1}
                    step={0.02}
                    value={crop.height}
                    onChange={(e) => setCrop({ ...crop, height: Number(e.target.value) })}
                  />
                </label>
              </div>
            )}

            <div
              style={{
                flex: 1,
                background: "#020617",
                borderRadius: 8,
                display: "flex",
                alignItems: "center",
                justifyContent: "center",
                padding: 10,
                overflow: "auto",
                minHeight: 340,
              }}
            >
              {previewUrl ? (
                <img
                  src={previewUrl}
                  alt="Active document page"
                  style={{ maxWidth: "100%", maxHeight: 440, objectFit: "contain" }}
                />
              ) : (
                <span style={{ color: "#64748b", fontSize: 12 }}>No page preview available.</span>
              )}
            </div>
          </section>

          {/* Right: OCR Text Correction & Note Linking */}
          <section className="card" style={{ gap: 10 }}>
            <div className="card-head">
              <div className="card-title">
                <ScanText size={15} color="#38bdf8" /> OCR Text Editor
              </div>
              <div style={{ display: "flex", gap: 6 }}>
                <select
                  className="input-control"
                  value={ocrLang}
                  onChange={(e) => setOcrLang(e.target.value)}
                  aria-label="OCR language"
                >
                  <option value="eng+hin">Hindi + English (eng+hin)</option>
                  <option value="eng">English (eng)</option>
                  <option value="hin">Hindi (hin)</option>
                </select>
                <select
                  className="input-control"
                  value={ocrPsm}
                  onChange={(e) => setOcrPsm(Number(e.target.value))}
                  aria-label="Tesseract PSM"
                >
                  <option value={6}>PSM 6 (Block)</option>
                  <option value={3}>PSM 3 (Auto)</option>
                  <option value={4}>PSM 4 (Column)</option>
                  <option value={11}>PSM 11 (Sparse)</option>
                </select>
              </div>
            </div>

            <div style={{ display: "flex", gap: 6, flexWrap: "wrap", alignItems: "center" }}>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={busy || !activePage}
                onClick={() => void handleRunPageOcr()}
              >
                <Play size={13} /> Run OCR (Page)
              </button>
              <button
                type="button"
                className="btn btn-sm"
                disabled={!activePage}
                onClick={async () => {
                  if (!activePage) return;
                  await tauriApi.saveOcrCorrection(activePage.id, correctedText);
                  await openDocument(activeDoc.document.id);
                  setBanner({
                    type: "ok",
                    text: "Saved corrected text (original OCR output preserved separately).",
                  });
                }}
              >
                <CheckCircle2 size={13} /> Save Correction
              </button>
              <button
                type="button"
                className="btn btn-sm"
                onClick={() => void navigator.clipboard.writeText(correctedText)}
              >
                <Copy size={13} /> Copy
              </button>
            </div>

            <div style={{ fontSize: 11.5, color: "#94a3b8", display: "flex", justifyContent: "space-between" }}>
              <span>
                Confidence:{" "}
                <strong>
                  {activePage?.confidence !== null && activePage?.confidence !== undefined
                    ? `${activePage.confidence}%`
                    : "N/A"}
                </strong>
                {lastOcrTimeMs !== null ? ` · ${lastOcrTimeMs} ms` : ""}
              </span>
              <button
                type="button"
                className="tool-btn"
                onClick={() => setShowRawExtracted((v) => !v)}
              >
                {showRawExtracted ? "Hide Raw OCR" : "View Raw OCR"}
              </button>
            </div>

            {showRawExtracted && (
              <div
                style={{
                  background: "#020617",
                  border: "1px solid rgba(148,163,184,0.16)",
                  borderRadius: 6,
                  padding: 8,
                  fontSize: 11.5,
                  color: "#94a3b8",
                  maxHeight: 110,
                  overflowY: "auto",
                  whiteSpace: "pre-wrap",
                }}
              >
                {activePage?.extracted_text || "(No raw OCR extracted yet)"}
              </div>
            )}

            <textarea
              className="markdown-textarea"
              style={{ minHeight: 230, border: "1px solid rgba(148,163,184,0.18)", borderRadius: 8 }}
              value={correctedText}
              onChange={(e) => setCorrectedText(e.target.value)}
              placeholder="Extracted OCR text will appear here for review and manual correction..."
            />

            <div style={{ display: "flex", flexDirection: "column", gap: 8 }}>
              <button
                type="button"
                className="btn btn-primary btn-sm"
                disabled={busy}
                onClick={async () => {
                  try {
                    const note = await tauriApi.saveOcrAsNote(activeDoc.document.id);
                    await onNoteCreatedOrUpdated(note);
                    setBanner({
                      type: "ok",
                      text: `Saved OCR document as linked note "${note.title}" (${note.file_path}).`,
                    });
                  } catch (err) {
                    setBanner({ type: "err", text: err instanceof Error ? err.message : String(err) });
                  }
                }}
              >
                <FilePlus size={13} /> Save Document as New Markdown Note
              </button>

              <div style={{ display: "flex", gap: 6 }}>
                <select
                  className="input-control"
                  style={{ flex: 1 }}
                  value={appendTargetNoteId}
                  onChange={(e) => {
                    setAppendTargetNoteId(e.target.value);
                    setPendingAppendConfirm(false);
                  }}
                >
                  <option value="">Link / Append to existing note...</option>
                  {notes.map((n) => (
                    <option key={n.id} value={n.id}>
                      {n.title}
                    </option>
                  ))}
                </select>
                <button
                  type="button"
                  className="btn btn-sm"
                  disabled={!appendTargetNoteId || busy}
                  onClick={() => setPendingAppendConfirm(true)}
                >
                  <Link2 size={13} /> Append
                </button>
              </div>

              {pendingAppendConfirm && appendTargetNoteId && (
                <div className="banner-notice banner-warn" style={{ display: "flex", flexDirection: "column", gap: 6 }}>
                  <span>Confirm appending OCR text to this existing note?</span>
                  <div style={{ display: "flex", gap: 6 }}>
                    <button type="button" className="btn btn-sm" onClick={() => setPendingAppendConfirm(false)}>
                      Cancel
                    </button>
                    <button
                      type="button"
                      className="btn btn-primary btn-sm"
                      onClick={async () => {
                        const updated = await tauriApi.appendOcrToNote(
                          activeDoc.document.id,
                          appendTargetNoteId,
                          true
                        );
                        setPendingAppendConfirm(false);
                        await onNoteCreatedOrUpdated(updated);
                        setBanner({
                          type: "ok",
                          text: `Appended OCR text and linked document to "${updated.title}".`,
                        });
                      }}
                    >
                      Confirm Append &amp; Link
                    </button>
                  </div>
                </div>
              )}
            </div>
          </section>
        </div>
      )}
    </div>
  );
};
