import * as pdfjsLib from "pdfjs-dist";
import type { PDFDocumentProxy } from "pdfjs-dist";

// Offline-bundled worker inside Vite (zero external CDN requests)
pdfjsLib.GlobalWorkerOptions.workerSrc = new URL(
  "pdfjs-dist/build/pdf.worker.min.mjs",
  import.meta.url
).toString();

export interface RenderedPdfPage {
  pageNumber: number;
  pngDataUrl: string;
  textLayer: string;
}

export function base64ToUint8Array(base64: string): Uint8Array {
  const clean = base64.includes(",") ? base64.split(",")[1] : base64;
  const bin = atob(clean);
  const bytes = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) {
    bytes[i] = bin.charCodeAt(i);
  }
  return bytes;
}

export async function openPdfFromBytes(bytes: Uint8Array): Promise<PDFDocumentProxy> {
  const loadingTask = pdfjsLib.getDocument({ data: bytes });
  return loadingTask.promise;
}

/**
 * Render a single PDF page incrementally and release canvas + PDF page buffers immediately
 * to stay well within an 8GB RAM budget on large multipage PDFs.
 */
export async function renderPdfPageIncremental(
  pdf: PDFDocumentProxy,
  pageNumber: number,
  scale = 1.6
): Promise<RenderedPdfPage> {
  const page = await pdf.getPage(pageNumber);
  const viewport = page.getViewport({ scale });

  const canvas = document.createElement("canvas");
  const ctx = canvas.getContext("2d");
  if (!ctx) {
    page.cleanup();
    throw new Error("2D canvas context unavailable for PDF rendering");
  }

  canvas.width = Math.max(1, Math.floor(viewport.width));
  canvas.height = Math.max(1, Math.floor(viewport.height));

  try {
    await page.render({ canvasContext: ctx, canvas, viewport }).promise;
    const pngDataUrl = canvas.toDataURL("image/png");

    const textContent = await page.getTextContent();
    const textLayer = textContent.items
      .map((item) => ("str" in item ? item.str : ""))
      .join(" ")
      .replace(/\s+/g, " ")
      .trim();

    return { pageNumber, pngDataUrl, textLayer };
  } finally {
    // Release canvas & PDF.js page memory immediately
    canvas.width = 0;
    canvas.height = 0;
    page.cleanup();
  }
}
