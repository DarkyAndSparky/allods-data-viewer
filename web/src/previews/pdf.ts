import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { h } from "../dom";
import type { Ui } from "../ctx";
import { toAppError } from "../api";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

type PdfTask = ReturnType<typeof pdfjs.getDocument>;
let activeTask: PdfTask | null = null;
let generation = 0;

export function pdfType(path: string): boolean {
  return /\\.pdf$/i.test(path);
}

/** Cancel PDF.js workers/render tasks when the user selects another file. */
export function disposePdfViewer(): void {
  generation++;
  const task = activeTask;
  activeTask = null;
  if (task) void task.destroy();
}

export async function pdfPane(ui: Ui, path: string): Promise<HTMLElement> {
  disposePdfViewer();
  const current = generation;
  const root = h("section", { class: "pdf-viewer" });
  const toolbar = h("div", { class: "toolbar pdf-toolbar" });
  const status = h("span", { class: "muted", text: "Loading PDF…" });
  const pages = h("div", { class: "pdf-pages" });
  const search = h("input", { class: "search", attrs: { type: "search", placeholder: "Find text in document", "aria-label": "Find text in document" } }) as HTMLInputElement;
  const previous = h("button", { class: "btn", text: "Previous", attrs: { type: "button" } }) as HTMLButtonElement;
  const next = h("button", { class: "btn", text: "Next", attrs: { type: "button" } }) as HTMLButtonElement;
  const zoomOut = h("button", { class: "btn", text: "−", attrs: { type: "button", "aria-label": "Zoom out" } }) as HTMLButtonElement;
  const zoomIn = h("button", { class: "btn", text: "+", attrs: { type: "button", "aria-label": "Zoom in" } }) as HTMLButtonElement;
  const pageInput = h("input", { class: "pdf-page-input", attrs: { type: "number", min: "1", value: "1", "aria-label": "Page number" } }) as HTMLInputElement;
  const count = h("span", { class: "muted" });
  const find = h("button", { class: "btn", text: "Find", attrs: { type: "button" } }) as HTMLButtonElement;
  toolbar.append(previous, next, pageInput, count, zoomOut, zoomIn, search, find, status);
  root.append(toolbar, pages);
  if (!ui.api) { status.textContent = "Desktop file service is unavailable."; return root; }
  let pdf: Awaited<ReturnType<PdfTask["promise"]>> | null = null;
  let page = 1;
  let scale = 1;
  let renderToken = 0;
  let textCache: string[] | null = null;
  const render = async (): Promise<void> => {
    if (!pdf || current !== generation) return;
    const token = ++renderToken;
    page = Math.max(1, Math.min(pdf.numPages, page));
    pageInput.value = String(page);
    count.textContent = `/ ${pdf.numPages}`;
    previous.disabled = page <= 1;
    next.disabled = page >= pdf.numPages;
    pages.replaceChildren();
    try {
      const item = await pdf.getPage(page);
      if (token !== renderToken || current !== generation) return;
      const viewport = item.getViewport({ scale });
      const canvas = document.createElement("canvas");
      canvas.width = Math.ceil(viewport.width);
      canvas.height = Math.ceil(viewport.height);
      canvas.setAttribute("aria-label", `PDF page ${page}`);
      const context = canvas.getContext("2d");
      if (!context) throw new Error("Canvas 2D context is unavailable.");
      pages.append(canvas);
      await item.render({ canvas, canvasContext: context, viewport }).promise;
      if (token === renderToken && current === generation) status.textContent = `Page ${page} of ${pdf.numPages}`;
    } catch (error) {
      if (token === renderToken && current === generation) status.textContent = toAppError(error).detail;
    }
  };
  previous.addEventListener("click", () => { page--; void render(); });
  next.addEventListener("click", () => { page++; void render(); });
  pageInput.addEventListener("change", () => { page = Number(pageInput.value) || 1; void render(); });
  zoomOut.addEventListener("click", () => { scale = Math.max(0.5, scale - 0.1); void render(); });
  zoomIn.addEventListener("click", () => { scale = Math.min(3, scale + 0.1); void render(); });
  const runSearch = async (): Promise<void> => {
    if (!pdf) return;
    const needle = search.value.trim().toLocaleLowerCase();
    if (!needle) { status.textContent = `Page ${page} of ${pdf.numPages}`; return; }
    status.textContent = "Searching…";
    try {
      if (!textCache) {
        textCache = [];
        for (let i = 1; i <= pdf.numPages; i++) {
          if (current !== generation) return;
          const p = await pdf.getPage(i);
          const content = await p.getTextContent();
          textCache.push(content.items.map((x) => "str" in x ? x.str : "").join(" "));
        }
      }
      const start = page;
      for (let offset = 0; offset < pdf.numPages; offset++) {
        const candidate = ((start - 1 + offset) % pdf.numPages) + 1;
        if ((textCache[candidate - 1] ?? "").toLocaleLowerCase().includes(needle)) {
          page = candidate; await render(); status.textContent = `Found on page ${candidate}`; return;
        }
      }
      status.textContent = "No matching text found.";
    } catch (error) { status.textContent = toAppError(error).detail; }
  };
  find.addEventListener("click", () => void runSearch());
  search.addEventListener("keydown", (event) => { if (event.key === "Enter") void runSearch(); });
  try {
    const bytes = await ui.api.media(path);
    if (current !== generation) return root;
    const task = pdfjs.getDocument({ data: new Uint8Array(bytes), isEvalSupported: false, enableXfa: false });
    activeTask = task;
    pdf = await task.promise;
    if (current !== generation) { await task.destroy(); return root; }
    count.textContent = `/ ${pdf.numPages}`;
    await render();
  } catch (error) {
    if (current === generation) {
      pages.replaceChildren(h("p", { class: "office-error", text: toAppError(error).detail }));
      status.textContent = "Could not open this PDF.";
    }
  }
  return root;
}
