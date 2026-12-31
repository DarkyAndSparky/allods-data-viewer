import * as pdfjs from "pdfjs-dist";
import workerUrl from "pdfjs-dist/build/pdf.worker.min.mjs?url";
import { h } from "../dom";
import type { Ui } from "../ctx";
import { toAppError } from "../api";
import { tf } from "../i18n";
import { wireCtrlWheelZoom } from "./panzoom";

pdfjs.GlobalWorkerOptions.workerSrc = workerUrl;

type PdfTask = ReturnType<typeof pdfjs.getDocument>;
let activeTask: PdfTask | null = null;
let activeRender: { cancel: () => void } | null = null;
let generation = 0;
const MAX_PAGE_PIXELS = 32 * 1024 * 1024;

export function pdfType(path: string): boolean {
  return /\.pdf$/i.test(path);
}

/** Cancel PDF.js workers/render tasks when the user selects another file. */
export function disposePdfViewer(): void {
  generation++;
  activeRender?.cancel();
  activeRender = null;
  const task = activeTask;
  activeTask = null;
  if (task) void task.destroy();
}

export async function pdfPane(ui: Ui, path: string): Promise<HTMLElement> {
  disposePdfViewer();
  const current = generation;
  const root = h("section", { class: "pdf-viewer" });
  const toolbar = h("div", { class: "toolbar pdf-toolbar" });
  const status = h("span", { class: "muted", text: ui.tr("pdfLoading") });
  const pages = h("div", { class: "pdf-pages" });
  const search = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("pdfSearchPlaceholder"), "aria-label": ui.tr("pdfSearchPlaceholder") } }) as HTMLInputElement;
  const previous = h("button", { class: "btn", text: ui.tr("pdfPrevious"), attrs: { type: "button" } }) as HTMLButtonElement;
  const next = h("button", { class: "btn", text: ui.tr("pdfNext"), attrs: { type: "button" } }) as HTMLButtonElement;
  const zoomOut = h("button", { class: "btn", text: "−", attrs: { type: "button", "aria-label": ui.tr("pdfZoomOut") } }) as HTMLButtonElement;
  const zoomIn = h("button", { class: "btn", text: "+", attrs: { type: "button", "aria-label": ui.tr("pdfZoomIn") } }) as HTMLButtonElement;
  const pageInput = h("input", { class: "pdf-page-input", attrs: { type: "number", min: "1", step: "1", value: "1", "aria-label": ui.tr("pdfPageNumber") } }) as HTMLInputElement;
  const count = h("span", { class: "muted" });
  const zoomLabel = h("span", { class: "muted", text: "100%" });
  const find = h("button", { class: "btn", text: ui.tr("pdfFind"), attrs: { type: "button" } }) as HTMLButtonElement;
  toolbar.append(previous, next, pageInput, count, zoomOut, zoomIn, zoomLabel, search, find, status);
  root.append(toolbar, pages);
  if (!ui.api) { status.textContent = ui.tr("pdfUnavailable"); return root; }
  let pdf: Awaited<PdfTask["promise"]> | null = null;
  let page = 1;
  let scale = 1;
  let renderToken = 0;
  let textCache: string[] | null = null;
  let searchToken = 0;
  const render = async (): Promise<void> => {
    if (!pdf || current !== generation) return;
    activeRender?.cancel();
    activeRender = null;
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
      const pixels = viewport.width * viewport.height;
      if (!Number.isFinite(pixels) || pixels > MAX_PAGE_PIXELS) throw new Error(ui.tr("pdfPageTooLarge"));
      const canvas = document.createElement("canvas");
      canvas.width = Math.ceil(viewport.width);
      canvas.height = Math.ceil(viewport.height);
      canvas.style.maxWidth = scale <= 1 ? "100%" : "none";
      canvas.setAttribute("aria-label", `PDF page ${page}`);
      const context = canvas.getContext("2d");
      if (!context) throw new Error(ui.tr("pdfCanvasUnavailable"));
      pages.append(canvas);
      const task = item.render({ canvas, canvasContext: context, viewport });
      activeRender = task;
      await task.promise;
      if (activeRender === task) activeRender = null;
      if (token === renderToken && current === generation) status.textContent = tf(ui.lang, "pdfPageStatus", { page, total: pdf.numPages });
    } catch (error) {
      if (token === renderToken && current === generation) status.textContent = toAppError(error).detail;
    }
  };
  const setScale = async (percent: number): Promise<void> => {
    scale = Math.max(0.5, Math.min(3, Math.round(percent) / 100));
    zoomLabel.textContent = `${Math.round(scale * 100)}%`;
    await render();
  };
  wireCtrlWheelZoom(pages, () => pages.querySelector("canvas"), () => scale * 100, setScale);
  previous.addEventListener("click", () => { page--; void render(); });
  next.addEventListener("click", () => { page++; void render(); });
  pageInput.addEventListener("change", () => {
    const requested = Number(pageInput.value);
    page = Number.isFinite(requested) ? Math.floor(requested) : 1;
    void render();
  });
  zoomOut.addEventListener("click", () => { void setScale((scale - 0.1) * 100); });
  zoomIn.addEventListener("click", () => { void setScale((scale + 0.1) * 100); });
  const runSearch = async (): Promise<void> => {
    if (!pdf) return;
    const request = ++searchToken;
    const needle = search.value.trim().toLocaleLowerCase();
    if (!needle) {
      status.textContent = tf(ui.lang, "pdfPageStatus", { page, total: pdf.numPages });
      return;
    }
    status.textContent = ui.tr("pdfSearching");
    try {
      if (!textCache) {
        const cache: string[] = [];
        let characters = 0;
        for (let i = 1; i <= pdf.numPages; i++) {
          if (current !== generation || request !== searchToken) return;
          const p = await pdf.getPage(i);
          const content = await p.getTextContent();
          const text = content.items.map((x) => "str" in x ? x.str : "").join(" ");
          characters += text.length * 2;
          if (characters > 16 * 1024 * 1024) {
            status.textContent = ui.tr("pdfSearchTooLarge");
            return;
          }
          cache.push(text);
        }
        if (current !== generation || request !== searchToken) return;
        textCache = cache;
      }
      const start = page;
      for (let offset = 0; offset < pdf.numPages; offset++) {
        if (current !== generation || request !== searchToken) return;
        const candidate = ((start - 1 + offset) % pdf.numPages) + 1;
        if ((textCache[candidate - 1] ?? "").toLocaleLowerCase().includes(needle)) {
          page = candidate;
          await render();
          if (current === generation && request === searchToken) status.textContent = tf(ui.lang, "pdfFound", { page: candidate });
          return;
        }
      }
      if (current === generation && request === searchToken) status.textContent = ui.tr("pdfNoMatch");
    } catch (error) {
      if (current === generation && request === searchToken) status.textContent = toAppError(error).detail;
    }
  };
  find.addEventListener("click", () => void runSearch());
  search.addEventListener("keydown", (event) => { if (event.key === "Enter") void runSearch(); });
  try {
    const bytes = await ui.api.media(path);
    if (current !== generation) return root;
    const task = pdfjs.getDocument({ data: new Uint8Array(bytes), enableXfa: false });
    activeTask = task;
    pdf = await task.promise;
    if (current !== generation) { await task.destroy(); return root; }
    count.textContent = `/ ${pdf.numPages}`;
    await render();
  } catch (error) {
    if (current === generation) {
      pages.replaceChildren(h("p", { class: "office-error", text: toAppError(error).detail }));
      status.textContent = ui.tr("pdfCouldNotOpen");
    }
  }
  return root;
}
