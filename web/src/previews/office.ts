import { toAppError } from "../api";
import { h } from "../dom";
import { tf } from "../i18n";
import type { Ui } from "../ctx";
import { nextZoom, wireCtrlWheelZoom } from "./panzoom";

export type OfficeKind = "docx" | "xlsx" | "pptx" | "odt" | "ods" | "odp" | "legacy";
const TYPES: Record<string, OfficeKind> = { docx:"docx", xlsx:"xlsx", pptx:"pptx", odt:"odt", ods:"ods", odp:"odp", doc:"legacy", xls:"legacy", ppt:"legacy" };
export function officeType(path: string): OfficeKind | null {
  const ext = path.split(/[\\/]/).pop()?.split(".").pop()?.toLowerCase() ?? "";
  return TYPES[ext] ?? null;
}
const MAX = 256 * 1024 * 1024;
const MAX_ENTRY = 128 * 1024 * 1024;
function zipEnd(b: Uint8Array): number {
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength);
  for (let i = b.length - 22; i >= Math.max(0, b.length - 65557); i--) if (v.getUint32(i, true) === 0x06054b50) return i;
  throw new Error("Invalid ZIP archive: end record not found.");
}
async function unzip(b: Uint8Array, isCurrent: () => boolean = () => true): Promise<Map<string, Uint8Array>> {
  if (b.length > MAX) throw new Error("Office file exceeds the 256 MiB preview limit.");
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength), end = zipEnd(b);
  const count = v.getUint16(end + 10, true), centralSize = v.getUint32(end + 12, true);
  let at = v.getUint32(end + 16, true), total = 0;
  if (count > 4096 || at + centralSize > b.length) throw new Error("Invalid or excessive ZIP directory.");
  const out = new Map<string, Uint8Array>(), decoder = new TextDecoder();
  for (let i = 0; i < count; i++) {
    if (!isCurrent()) return out;
    if (v.getUint32(at, true) !== 0x02014b50) throw new Error("Invalid ZIP directory entry.");
    const flags = v.getUint16(at + 8, true), method = v.getUint16(at + 10, true);
    const packedSize = v.getUint32(at + 20, true), size = v.getUint32(at + 24, true);
    const nl = v.getUint16(at + 28, true), el = v.getUint16(at + 30, true), cl = v.getUint16(at + 32, true);
    const offset = v.getUint32(at + 42, true);
    const name = decoder.decode(b.subarray(at + 46, at + 46 + nl)).replace(/\\/g, "/");
    at += 46 + nl + el + cl;
    if (!name || name.endsWith("/")) continue;
    if ((flags & 1) !== 0) throw new Error("Encrypted Office archives are not supported.");
    if (size > MAX_ENTRY || (total += size) > MAX) throw new Error("Office archive expands beyond the 256 MiB safety limit.");
    if (method !== 0 && method !== 8) throw new Error("Unsupported ZIP compression method " + method + ".");
    if (offset + 30 > b.length || v.getUint32(offset, true) !== 0x04034b50) throw new Error("Invalid ZIP local header.");
    const dataAt = offset + 30 + v.getUint16(offset + 26, true) + v.getUint16(offset + 28, true);
    if (dataAt + packedSize > b.length) throw new Error("Truncated ZIP entry.");
    const packed = b.slice(dataAt, dataAt + packedSize);
    const data = method === 0 ? packed : await inflateBounded(packed, size, isCurrent);
    if (!isCurrent()) return out;
    if (data.length !== size) throw new Error("ZIP entry size mismatch: " + name);
    out.set(name, data);
  }
  return out;
}
async function inflateBounded(packed: Uint8Array, expected: number, isCurrent: () => boolean = () => true): Promise<Uint8Array> {
  const owned = packed.buffer.slice(packed.byteOffset, packed.byteOffset + packed.byteLength) as ArrayBuffer;
  const stream = new Blob([owned]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const reader = stream.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
      if (!isCurrent()) {
        await reader.cancel();
        return new Uint8Array();
      }
      const part = await reader.read();
      if (part.done) break;
      total += part.value.length;
      if (total > expected || total > MAX_ENTRY) {
        await reader.cancel();
        throw new Error("ZIP entry expands beyond its declared or permitted size.");
      }
      chunks.push(part.value);
    }
  } finally {
    reader.releaseLock();
  }
  if (total !== expected) throw new Error("ZIP entry size mismatch after decompression.");
  const output = new Uint8Array(total);
  let offset = 0;
  for (const chunk of chunks) { output.set(chunk, offset); offset += chunk.length; }
  return output;
}
function parse(files: Map<string, Uint8Array>, name: string): Document {
  const bytes = files.get(name);
  if (!bytes) throw new Error("Required Office part is missing: " + name);
  const doc = new DOMParser().parseFromString(new TextDecoder().decode(bytes), "application/xml");
  if (doc.querySelector("parsererror")) throw new Error("Could not parse Office XML part: " + name);
  return doc;
}
function els(root: ParentNode, local: string): Element[] { return Array.from(root.querySelectorAll("*")).filter((e) => e.localName === local); }
function txt(root: ParentNode, local: string): string { return els(root, local).map((e) => e.textContent ?? "").join(""); }
function el(tag: string, cls = "", value?: string): HTMLElement {
  const e = document.createElement(tag); if (cls) e.className = cls; if (value !== undefined) e.textContent = value; return e;
}
function docx(files: Map<string, Uint8Array>): HTMLElement {
  const body = els(parse(files, "word/document.xml"), "body")[0];
  if (!body) throw new Error("DOCX document body is empty.");
  const out = el("article", "office-document");
  for (const child of Array.from(body.children)) {
    if (child.localName === "p") {
      const p = el("p", /heading/i.test(els(child, "pStyle")[0]?.getAttribute("val") ?? "") ? "office-heading" : "", txt(child, "t"));
      if (p.textContent || p.className) out.append(p);
    } else if (child.localName === "tbl") {
      const table = el("table", "office-table");
      for (const tr of els(child, "tr")) {
        const row = el("tr");
        for (const tc of Array.from(tr.children).filter((x) => x.localName === "tc")) {
          const td = el("td"); td.textContent = els(tc, "p").map((p) => txt(p, "t")).join("\n"); row.append(td);
        }
        table.append(row);
      }
      out.append(table);
    }
  }
  return out;
}
type Sheet = { name: string; path: string };
function sheets(files: Map<string, Uint8Array>): Sheet[] {
  const book = parse(files, "xl/workbook.xml"), rels = parse(files, "xl/_rels/workbook.xml.rels"), targets = new Map<string,string>();
  for (const r of els(rels, "Relationship")) targets.set(r.getAttribute("Id") ?? "", ((r.getAttribute("Target") ?? "").startsWith("/") ? (r.getAttribute("Target") ?? "").slice(1) : (r.getAttribute("Target") ?? "")));
  return els(book, "sheet").map((s, i) => {
    const target = targets.get(s.getAttribute("r:id") ?? s.getAttribute("id") ?? "") ?? ("worksheets/sheet" + (i + 1) + ".xml");
    const path = target.startsWith("xl/") ? target : "xl/" + (target.startsWith("./") ? target.slice(2) : target);
    return { name: s.getAttribute("name") ?? ("Sheet " + (i + 1)), path };
  }).filter((s) => files.has(s.path));
}
function xlsx(files: Map<string, Uint8Array>, sheet: Sheet): HTMLElement {
  const shared = files.has("xl/sharedStrings.xml") ? els(parse(files, "xl/sharedStrings.xml"), "si").map((s) => txt(s, "t")) : [];
  const table = el("table", "office-table office-sheet");
  for (const source of els(parse(files, sheet.path), "row").slice(0, 1000)) {
    const row = el("tr");
    for (const c of Array.from(source.children).filter((x) => x.localName === "c").slice(0, 80)) {
      const td = el("td"), type = c.getAttribute("t"), value = els(c, "v")[0]?.textContent ?? "";
      td.textContent = type === "s" ? (shared[Number(value)] ?? "") : type === "inlineStr" ? txt(c, "t") : value;
      td.title = c.getAttribute("r") ?? ""; row.append(td);
    }
    table.append(row);
  }
  return table;
}
function pptx(files: Map<string, Uint8Array>): HTMLElement[] {
  const names = Array.from(files.keys()).filter((n) => n.startsWith("ppt/slides/") && /^slide[0-9]+[.]xml$/i.test(n.split("/").pop() ?? "")).sort((a,b) => Number(a.split("slide")[1]?.split(".")[0]) - Number(b.split("slide")[1]?.split(".")[0]));
  return names.map((name, i) => {
    const slide = el("section", "office-slide"); slide.append(el("small", "office-slide-number", "SLIDE " + (i + 1) + " / " + names.length));
    for (const shape of els(parse(files, name), "sp")) {
      const lines = els(shape, "p").map((p) => txt(p, "t")).filter(Boolean);
      if (lines.length) slide.append(el("p", "office-slide-text", lines.join("\n")));
    }
    return slide;
  });
}
function odf(files: Map<string, Uint8Array>, kind: OfficeKind): HTMLElement {
  const doc = parse(files, "content.xml"), out = el("article", "office-document");
  if (kind === "ods") {
    const table = el("table", "office-table office-sheet");
    for (const source of els(doc, "table-row").slice(0, 1000)) {
      const row = el("tr");
      for (const cell of Array.from(source.children).filter((x) => /table-cell|covered-table-cell/.test(x.localName)).slice(0,80)) {
        const td = el("td"); td.textContent = els(cell, "p").map((p) => p.textContent ?? "").join("\n");
        const repeat = Math.min(20, Number(cell.getAttribute("number-columns-repeated") ?? 1));
        for (let i=0;i<repeat;i++) row.append(td.cloneNode(true));
      }
      table.append(row);
    }
    out.append(table);
  } else {
    const blocks = els(doc, kind === "odp" ? "page" : "p");
    for (const block of blocks) { const value = block.textContent?.trim() ?? ""; if (value) out.append(el(kind === "odp" ? "section" : "p", kind === "odp" ? "office-slide" : "", value)); }
  }
  return out;
}
function button(label: string, click: () => void, title?: string): HTMLButtonElement {
  const b = el("button", "btn", label) as HTMLButtonElement;
  b.type = "button";
  if (title) b.setAttribute("aria-label", title);
  b.addEventListener("click", click);
  return b;
}

/** Render the parser's Markdown as safe DOM nodes; source text is never assigned to innerHTML. */
function markdownView(source: string, ui: Ui, isCurrent: () => boolean): HTMLElement {
  const root = el("article", "office-document");
  const maxChars = 8 * 1024 * 1024;
  const truncated = source.length > maxChars;
  const fence = String.fromCharCode(96).repeat(3);
  const lines = source.slice(0, maxChars).replace(/\r/g, "").split("\n");
  const inline = (target: HTMLElement, value: string): void => {
    const pattern = /(\*\*[^*]+\*\*|\*[^*]+\*)/g;
    let offset = 0;
    for (const match of value.matchAll(pattern)) {
      const token = match[0];
      const index = match.index ?? 0;
      target.append(document.createTextNode(value.slice(offset, index)));
      const strong = token.startsWith("**");
      const content = token.slice(strong ? 2 : 1, strong ? -2 : -1);
      const node = el(strong ? "strong" : "em");
      node.textContent = content;
      target.append(node);
      offset = index + token.length;
    }
    target.append(document.createTextNode(value.slice(offset)));
  };
  const cells = (line: string): string[] =>
    line.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((part) => part.trim());
  const isTableRule = (line: string): boolean =>
    /^\s*\|?\s*:?-{3,}:?\s*(\|\s*:?-{3,}:?\s*)+\|?\s*$/.test(line);
  let i = 0;
  let list: HTMLElement | null = null;
  let listKind = "";
  while (i < lines.length && isCurrent()) {
    const line = lines[i] ?? "";
    if (!line.trim()) { list = null; listKind = ""; i++; continue; }
    if (line.startsWith(fence)) {
      const code: string[] = [];
      i++;
      while (i < lines.length && !(lines[i] ?? "").startsWith(fence)) code.push(lines[i++] ?? "");
      if (i < lines.length) i++;
      const pre = el("pre", "office-code");
      const content = el("code");
      content.textContent = code.join("\n");
      pre.append(content);
      root.append(pre);
      list = null;
      continue;
    }
    if (line.includes("|") && isTableRule(lines[i + 1] ?? "")) {
      const table = el("table", "office-table");
      const header = el("tr");
      for (const value of cells(line)) { const th = el("th"); inline(th, value); header.append(th); }
      const head = el("thead"); head.append(header); table.append(head);
      i += 2;
      const body = el("tbody");
      while (i < lines.length && (lines[i] ?? "").includes("|")) {
        const row = el("tr");
        for (const value of cells(lines[i] ?? "")) { const td = el("td"); inline(td, value); row.append(td); }
        body.append(row);
        i++;
      }
      table.append(body);
      root.append(table);
      list = null;
      continue;
    }
    const heading = /^(#{1,6})\s+(.+)$/.exec(line);
    if (heading) {
      const node = el("h" + heading[1]!.length, "office-heading");
      inline(node, heading[2] ?? "");
      root.append(node);
      list = null;
      i++;
      continue;
    }
    const item = /^\s*(?:[-*+]\s+|(\d+)\.\s+)(.+)$/.exec(line);
    if (item) {
      const kind = item[1] ? "ol" : "ul";
      if (!list || listKind !== kind) {
        list = el(kind, "office-list");
        root.append(list);
        listKind = kind;
      }
      const li = el("li");
      inline(li, item[2] ?? "");
      list.append(li);
      i++;
      continue;
    }
    list = null;
    listKind = "";
    const paragraph = [line.trim()];
    i++;
    while (i < lines.length && (lines[i] ?? "").trim() &&
      !/^(#{1,6})\s|^\s*(?:[-*+]\s+|\d+\.\s+)/.test(lines[i] ?? "") &&
      !(lines[i] ?? "").startsWith(fence) &&
      !((lines[i] ?? "").includes("|") && isTableRule(lines[i + 1] ?? ""))) {
      paragraph.push((lines[i] ?? "").trim());
      i++;
    }
    const p = el("p");
    inline(p, paragraph.join(" "));
    root.append(p);
  }
  if (truncated) root.append(el("p", "muted", ui.tr("officeRenderTruncated")));
  return root;
}
export async function officePane(
  ui: Ui,
  path: string,
  kind: OfficeKind,
  isCurrent: () => boolean = () => true,
): Promise<HTMLElement> {
  const root = el("div", "office-viewer"), toolbar = el("div", "toolbar office-toolbar"), status = el("span", "muted"), stage = el("div", "office-stage");
  const zoomLayer = el("div", "office-zoom-layer");
  let zoom = 100;
  const zoomLabel = el("span", "muted", "100%");
  const applyZoom = (value: number): void => {
    zoom = Math.max(50, Math.min(300, value));
    zoomLayer.style.zoom = String(zoom / 100);
    zoomLabel.textContent = `${zoom}%`;
  };
  const zoomOut = button("−", () => applyZoom(nextZoom(zoom, 1)), "Zoom out");
  const zoomIn = button("+", () => applyZoom(nextZoom(zoom, -1)), "Zoom in");
  const zoomReset = button("100%", () => applyZoom(100), "Reset zoom");
  toolbar.append(zoomOut, zoomIn, zoomReset, zoomLabel);
  stage.append(zoomLayer);
  wireCtrlWheelZoom(stage, () => zoomLayer, () => zoom, applyZoom);
  root.append(toolbar, status, stage);
  if (!ui.api) { status.textContent = ui.tr("officeUnavailable"); return root; }
  // DOC/DOCX/XLS/XLSX/PPT/PPTX are parsed in Rust. ODF keeps its current reader temporarily.
  if (kind !== "odt" && kind !== "ods" && kind !== "odp") {
    try {
      const parsed = await ui.api.office(path);
      if (!isCurrent()) return root;
      const heading = el("h2", "office-title", parsed.title || parsed.format_name);
      const meta = el("p", "muted", [
        parsed.format_name,
        parsed.author ? " · " + parsed.author : "",
        " · " + parsed.sections + " section(s)",
      ].join(""));
      const content = parsed.markdown
        ? markdownView(parsed.markdown, ui, isCurrent)
        : el("article", "office-document", parsed.text || ui.tr("officeNoContent"));
      content.setAttribute("aria-label", parsed.format_name + " content");
      zoomLayer.replaceChildren(heading, meta, content);
      status.textContent = parsed.format.toUpperCase() + (parsed.resources ? " · " + parsed.resources + " embedded resource(s)" : "");
      if (parsed.resources) {
        zoomLayer.append(el("p", "muted", ui.tr("officeEmbedded")));
      }
    } catch (error) {
      if (!isCurrent()) return root;
      zoomLayer.replaceChildren(el("p", "office-error", toAppError(error).detail));
      status.textContent = ui.tr("officeCouldNotOpen");
    }
    return root;
  }
  try {
    const bytes = new Uint8Array(await ui.api.media(path));
    if (!isCurrent()) return root;
    const files = await unzip(bytes, isCurrent);
    if (!isCurrent()) return root;
    if (kind === "odt") {
      zoomLayer.append(odf(files, kind));
      status.textContent = ui.tr("officeOdt");
    } else if (kind === "ods") {
      zoomLayer.append(odf(files, kind));
      status.textContent = ui.tr("officeOds");
    } else {
      const slides = Array.from(odf(files, kind).children);
      if (!slides.length) throw new Error(ui.tr("officeNoSlides"));
      let active = 0;
      const render = (): void => {
        zoomLayer.replaceChildren(slides[active]!);
        status.textContent = tf(ui.lang, "officeSlideStatus", { current: active + 1, total: slides.length });
        toolbar.replaceChildren(
          button("←", () => { active = Math.max(0, active - 1); render(); }, ui.tr("officePreviousSlide")),
          button("→", () => { active = Math.min(slides.length - 1, active + 1); render(); }, ui.tr("officeNextSlide")),
          button(ui.tr("officeFullscreen"), () => { void stage.requestFullscreen?.(); }),
          zoomOut, zoomIn, zoomReset, zoomLabel,
        );
      };
      render();
    }
  } catch (error) {
    if (!isCurrent()) return root;
    zoomLayer.replaceChildren(el("p", "office-error", toAppError(error).detail));
    status.textContent = ui.tr("officeCouldNotOpen");
  }
  return root;
}
