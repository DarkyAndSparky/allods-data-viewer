import { toAppError } from "../api";
import { h } from "../dom";
import type { Ui } from "../ctx";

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
async function unzip(b: Uint8Array): Promise<Map<string, Uint8Array>> {
  if (b.length > MAX) throw new Error("Office file exceeds the 256 MiB preview limit.");
  const v = new DataView(b.buffer, b.byteOffset, b.byteLength), end = zipEnd(b);
  const count = v.getUint16(end + 10, true), centralSize = v.getUint32(end + 12, true);
  let at = v.getUint32(end + 16, true), total = 0;
  if (count > 4096 || at + centralSize > b.length) throw new Error("Invalid or excessive ZIP directory.");
  const out = new Map<string, Uint8Array>(), decoder = new TextDecoder();
  for (let i = 0; i < count; i++) {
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
    const data = method === 0 ? packed : await inflateBounded(packed, size);
    if (data.length !== size) throw new Error("ZIP entry size mismatch: " + name);
    out.set(name, data);
  }
  return out;
}
async function inflateBounded(packed: Uint8Array, expected: number): Promise<Uint8Array> {
  const owned = packed.buffer.slice(packed.byteOffset, packed.byteOffset + packed.byteLength) as ArrayBuffer;
  const stream = new Blob([owned]).stream().pipeThrough(new DecompressionStream("deflate-raw"));
  const reader = stream.getReader();
  const chunks: Uint8Array[] = [];
  let total = 0;
  try {
    while (true) {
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
function button(label: string, click: () => void): HTMLButtonElement {
  const b = el("button", "btn", label) as HTMLButtonElement; b.type = "button"; b.addEventListener("click", click); return b;
}
export async function officePane(ui: Ui, path: string, kind: OfficeKind): Promise<HTMLElement> {
  const root = el("div", "office-viewer"), toolbar = el("div", "toolbar office-toolbar"), status = el("span", "muted"), stage = el("div", "office-stage");
  root.append(toolbar, status, stage);
  if (kind === "legacy") { status.textContent = "Legacy binary Office files (.doc/.xls/.ppt) are not supported. Convert to DOCX, XLSX or PPTX."; return root; }
  if (!ui.api) { status.textContent = "Desktop file service is unavailable."; return root; }
  // DOC/DOCX/XLS/XLSX/PPT/PPTX are parsed in Rust. ODF keeps its current reader temporarily.
  if (kind !== "odt" && kind !== "ods" && kind !== "odp") {
    try {
      const parsed = await ui.api.office(path);
      const heading = el("h2", "office-title", parsed.title || parsed.format_name);
      const meta = el("p", "muted", [
        parsed.format_name,
        parsed.author ? " · " + parsed.author : "",
        " · " + parsed.sections + " section(s)",
      ].join(""));
      const content = el("pre", "office-markdown", parsed.markdown || parsed.text || "No readable content was found.");
      content.setAttribute("aria-label", parsed.format_name + " content");
      stage.replaceChildren(heading, meta, content);
      status.textContent = parsed.format.toUpperCase() + (parsed.resources ? " · " + parsed.resources + " embedded resource(s)" : "");
      if (parsed.resources) {
        stage.append(el("p", "muted", "Embedded resources were detected; inline rendering is a follow-up."));
      }
    } catch (error) {
      stage.replaceChildren(el("p", "office-error", toAppError(error).detail));
      status.textContent = "Could not open this Office document.";
    }
    return root;
  }
  try {
    const bytes = new Uint8Array(await ui.api.media(path));
    const files = await unzip(bytes);
    if (kind === "docx" || kind === "odt") { stage.append(kind === "docx" ? docx(files) : odf(files, kind)); status.textContent = kind.toUpperCase() + " document"; }
    else if (kind === "xlsx" || kind === "ods") {
      const list = kind === "xlsx" ? sheets(files) : [{ name: "Sheet 1", path: "content.xml" }];
      if (!list.length) throw new Error("No workbook sheets were found.");
      let active = 0;
      const render = (): void => {
        stage.replaceChildren(kind === "xlsx" ? xlsx(files, list[active]!) : odf(files, kind));
        status.textContent = list[active]!.name + " · " + (active + 1) + "/" + list.length;
        toolbar.replaceChildren(...list.map((s, i) => button(s.name, () => { active = i; render(); })));
      };
      render();
    } else {
      const slides = kind === "pptx" ? pptx(files) : Array.from(odf(files, kind).children);
      if (!slides.length) throw new Error("No presentation slides were found.");
      let active = 0;
      const render = (): void => {
        stage.replaceChildren(slides[active]!); status.textContent = "Slide " + (active + 1) + " / " + slides.length;
        toolbar.replaceChildren(button("←", () => { active = Math.max(0, active - 1); render(); }), button("→", () => { active = Math.min(slides.length - 1, active + 1); render(); }), button("Fullscreen", () => { void stage.requestFullscreen?.(); }));
      };
      render();
    }
  } catch (error) { stage.replaceChildren(el("p", "office-error", toAppError(error).detail)); status.textContent = "Could not open this office document."; }
  return root;
}
