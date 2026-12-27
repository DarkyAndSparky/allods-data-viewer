import { toAppError, type Api, type BinaryWindow } from "../api";
import { h } from "../dom";
import type { Key } from "../i18n";
import { save, saved } from "../state";
import { assemble } from "./hex-pieces";
import { analysisPanel, inspectorPanel, searchPanel } from "./hex-panels";
import { mapPanel } from "./hex-map";
import { marksPanel } from "./hex-marks";
import { bitmapPanel } from "./hex-bitmap";
import { editPanel } from "./hex-edit";
import { sumsPanel } from "./hex-sums";
import { copyText, formatOffset, parseHexOffset, type CopyFormat } from "./hex-core";
import { makeGrid, type HexRange, type Range } from "./hex-grid";

const PAGE_SIZES = [4096, 16384, 65536];
const WIDTHS = [8, 16, 24, 32];
const TABS = ["inspector", "search", "analysis", "sums", "marks", "map", "bitmap", "edit"] as const;
type Tab = (typeof TABS)[number];

const pick = <T extends number>(raw: string | null, allowed: readonly T[], fallback: T): T => {
  const n = Number(raw);
  return (allowed as readonly number[]).includes(n) ? (n as T) : fallback;
};

/**
 * The read-only Hex workspace of one resource: a compact toolbar, the selectable byte grid and a
 * side panel (inspector, search, analysis). Reads are bounded pages; nothing scans the whole file
 * in the browser. A failed read is shown in the workspace itself, with a retry.
 */
export function mountHexViewer(container: HTMLElement, path: string, api: Api, tr: (key: Key) => string, opts: { saveTo?: (defaultName: string) => Promise<string | null> } = {}): void {
  let page: BinaryWindow = { offset: 0, total_size: 0, bytes: [] };
  let raw: Uint8Array = new Uint8Array();
  let bytes: Uint8Array = new Uint8Array();
  let pageSize = pick(saved("hex.page"), PAGE_SIZES, 16384);
  let ticket = 0;
  let originalSize = 0;
  let wanted: { select: number; length: number } | null = null;

  const grid = makeGrid(tr("hexTitle"));
  const btn = (text: string, title: string, on: () => void): HTMLButtonElement => {
    const b = h("button", { class: "btn hx-btn", text, attrs: { type: "button", title, "aria-label": title } });
    b.addEventListener("click", on);
    return b;
  };
  const field = (label: string, control: HTMLElement): HTMLLabelElement => h("label", { class: "hx-field" }, h("span", { class: "muted", text: label }), control);
  const select = (label: string, options: [string, string][], value: string): HTMLSelectElement => {
    const s = h("select", { attrs: { "aria-label": label } });
    for (const [v, t] of options) {
      const o = h("option", { text: t });
      o.value = v;
      s.append(o);
    }
    s.value = value;
    return s;
  };

  const status = h("p", { class: "hx-status", attrs: { role: "status", "aria-live": "polite" } });
  const selInfo = h("span", { class: "hx-selinfo muted" });
  const error = h("div", { class: "hx-error", attrs: { role: "alert" } });
  error.hidden = true;
  const retry = btn(tr("hexRetry"), tr("hexRetry"), () => void load(page.offset));

  const pageInput = h("input", { class: "hx-num", attrs: { type: "number", min: "1", step: "1", "aria-label": tr("hexPage") } });
  pageInput.value = "1";
  const pageCount = h("span", { class: "muted hx-pages" });
  const offsetInput = h("input", { class: "hx-offset", attrs: { type: "text", placeholder: "0x00000000", "aria-label": tr("hexOffset") } });
  const sizeSel = select(tr("hexPageSize"), PAGE_SIZES.map((s) => [String(s), `${s / 1024} KiB`]), String(pageSize));
  const widthSel = select(tr("hexRowsWidth"), WIDTHS.map((w) => [String(w), String(w)]), String(pick(saved("hex.width"), WIDTHS, 16)));
  const colours = h("input", { attrs: { type: "checkbox", "aria-label": tr("hexColours") } });
  colours.checked = saved("hex.colours") !== "0";
  const copySel = select(tr("hexCopy"), [["", tr("hexCopy")], ["hex", tr("hexCopyHex")], ["text", tr("hexCopyText")], ["c", tr("hexCopyC")], ["dump", tr("hexCopyDump")]], "");

  const pages = (): number => Math.max(1, Math.ceil(page.total_size / pageSize));
  const current = (): number => Math.floor(page.offset / pageSize) + 1;
  const goPage = (n: number): void => void load((Math.min(Math.max(1, n), pages()) - 1) * pageSize);

  const nav = [
    btn("\u21E4", tr("hexStart"), () => goPage(1)),
    btn("\u2190", tr("hexPrevious"), () => goPage(current() - 1)),
    btn("\u2192", tr("hexNext"), () => goPage(current() + 1)),
    btn("\u21E5", tr("hexEnd"), () => goPage(pages())),
  ];
  const toolbar = h("div", { class: "hx-toolbar" },
    h("div", { class: "hx-group" }, ...nav, pageInput, pageCount, field(tr("hexPageSize"), sizeSel)),
    h("div", { class: "hx-group" }, field(tr("hexOffset"), offsetInput), btn(tr("hexGo"), tr("hexGo"), () => goOffset())),
    h("div", { class: "hx-group" }, field(tr("hexRowsWidth"), widthSel), h("label", { class: "hx-field" }, colours, h("span", { text: tr("hexColours") })), copySel, btn("\u21BB", tr("hexRefresh"), () => void load(page.offset))),
  );

  function goOffset(): void {
    const off = parseHexOffset(offsetInput.value);
    if (off === null) {
      status.textContent = tr("hexInvalidOffset");
      offsetInput.focus();
      return;
    }
    jump(off, 0);
  }

  /** Shows the page that holds `offset` and selects `length` bytes there (one byte when 0). */
  function jump(offset: number, length: number): void {
    // an offset beyond the end shows the last real byte instead of an empty page
    const at = page.total_size > 0 ? Math.min(offset, page.total_size - 1) : offset;
    wanted = { select: at, length };
    void load(Math.floor(at / pageSize) * pageSize);
  }

  const doCopy = async (format: CopyFormat): Promise<void> => {
    const r = grid.selection();
    if (!r) return void (status.textContent = tr("hexSelectionNone"));
    const text = copyText(bytes.subarray(r.from, r.to + 1), format, page.offset + r.from, Number(widthSel.value));
    try {
      await navigator.clipboard.writeText(text);
      status.textContent = `${tr("hexCopied")} (${r.to - r.from + 1} B)`;
    } catch {
      status.textContent = tr("hexCopyFailed");
    }
  };
  copySel.addEventListener("change", () => {
    const f = copySel.value as CopyFormat | "";
    copySel.value = "";
    if (f) void doCopy(f);
  });

  const inspector = inspectorPanel(tr);
  const search = searchPanel({ path, api, tr, jump });
  const analysis = analysisPanel({ path, api, tr, jump, saveTo: opts.saveTo });
  const absSelection = (): { offset: number; length: number } | null => {
    const r = grid.selection();
    return r ? { offset: page.offset + r.from, length: r.to - r.from + 1 } : null;
  };
  const sums = sumsPanel({ path, api, tr, selection: absSelection, page: () => ({ offset: page.offset, length: bytes.length }) });
  let markRanges: HexRange[] = [];
  let mapRanges: HexRange[] = [];
  let editRanges: HexRange[] = [];
  const redraw = (): void => grid.setRanges([...markRanges, ...mapRanges, ...editRanges]);
  const editor = editPanel({
    path,
    api,
    tr,
    selection: absSelection,
    originalSize: () => originalSize,
    saveTo: opts.saveTo,
    changed: () => {
      // the page is built again from the original and the new bytes; the selection stays
      const sel = absSelection();
      if (sel) wanted = { select: sel.offset, length: sel.length };
      void load(Math.min(page.offset, Math.floor(Math.max(0, editor.table().size - 1) / pageSize) * pageSize));
    },
  });
  const marks = marksPanel({
    path,
    tr,
    selection: absSelection,
    size: () => page.total_size,
    jump,
    changed: (list) => {
      markRanges = list.map((m) => ({ offset: m.offset, length: m.length, colour: m.colour }));
      redraw();
    },
  });
  const dataMap = mapPanel({
    path,
    api,
    tr,
    jump,
    changed: (ranges) => {
      mapRanges = ranges;
      redraw();
    },
  });
  const bitmap = bitmapPanel({ tr, host: document.body });
  const panes: Record<Tab, HTMLElement> = { inspector: inspector.el, search, analysis: analysis.el, sums, marks: marks.el, map: dataMap, bitmap: bitmap.el, edit: editor.el };
  const labels: Record<Tab, Key> = { inspector: "hexTabInspector", search: "hexTabSearch", analysis: "hexTabAnalysis", sums: "hexTabSums", marks: "hexTabMarks", map: "hexTabMap", bitmap: "hexTabBitmap", edit: "hexTabEdit" };
  const tabs = h("div", { class: "hx-tabs", attrs: { role: "tablist" } });
  const tabButtons = new Map<Tab, HTMLButtonElement>();
  const showTab = (tab: Tab): void => {
    for (const t of TABS) {
      panes[t].hidden = t !== tab;
      tabButtons.get(t)?.setAttribute("aria-selected", String(t === tab));
    }
    save("hex.tab", tab);
    if (tab === "analysis") analysis.load();
    if (tab === "bitmap") bitmap.update(bytes);
  };
  for (const t of TABS) {
    const b = h("button", { class: "btn hx-tab", text: tr(labels[t]), attrs: { type: "button", role: "tab", title: tr(labels[t]) } });
    b.addEventListener("click", () => showTab(t));
    tabButtons.set(t, b);
    tabs.append(b);
  }
  const side = h("aside", { class: "hx-side" }, tabs, h("div", { class: "hx-pane" }, inspector.el, search, analysis.el, sums, marks.el, dataMap, bitmap.el, editor.el));

  const onSelect = (r: Range | null): void => {
    selInfo.textContent = r ? `0x${formatOffset(page.offset + r.from)} – 0x${formatOffset(page.offset + r.to)} · ${r.to - r.from + 1} B` : "";
    inspector.update(bytes, page.offset, r);
  };
  grid.onSelect(onSelect);
  grid.onCopy(() => void doCopy("hex"));
  grid.onPage((step) => goPage(current() + step));

  /** A page of the edited file: pieces of the original (read in windows) and the new bytes. */
  async function editedWindow(offset: number): Promise<BinaryWindow> {
    const table = editor.table();
    const start = Math.min(offset, Math.max(0, table.size - 1));
    const part = await assemble(table, start, pageSize, async (from, len) => {
      const out = new Uint8Array(len);
      for (let done = 0; done < len; ) {
        const w = await api.readBinaryWindow(path, from + done, len - done);
        if (w.bytes.length === 0) break;
        out.set(w.bytes, done);
        done += w.bytes.length;
      }
      return out;
    });
    return { offset: start, total_size: table.size, bytes: Array.from(part) };
  }

  async function load(offset: number): Promise<void> {
    const mine = ++ticket;
    error.hidden = true;
    status.textContent = tr("hexLoading");
    try {
      const r = editor.edited() ? await editedWindow(offset) : await api.readBinaryWindow(path, offset, pageSize);
      if (mine !== ticket) return;
      if (!editor.edited()) originalSize = r.total_size;
      page = r;
      raw = Uint8Array.from(r.bytes);
      marks.reload();
      bytes = raw;
      editRanges = editor.ranges().map((x) => ({ ...x, colour: 8 }));
      redraw();
      grid.show(r.offset, bytes);
      bitmap.update(bytes);
      pageInput.value = String(current());
      pageInput.max = String(pages());
      pageCount.textContent = `/ ${pages()}`;
      offsetInput.value = `0x${formatOffset(r.offset)}`;
      status.textContent = bytes.length === 0 ? tr("hexEmpty") : `${tr("hexSize")}: ${r.total_size.toLocaleString()} B · ${tr("hexWindow")}: 0x${formatOffset(r.offset)} – 0x${formatOffset(r.offset + bytes.length - 1)}`;
      const want = wanted;
      wanted = null;
      if (want && bytes.length) {
        const from = Math.min(Math.max(0, want.select - r.offset), bytes.length - 1);
        grid.select(from, Math.min(bytes.length - 1, from + Math.max(0, want.length - 1)));
        grid.mark(want.length);
      }
    } catch (e) {
      if (mine !== ticket) return;
      wanted = null;
      status.textContent = "";
      error.replaceChildren(h("p", { text: `${tr("hexReadFailed")}: ${toAppError(e).detail}` }), retry);
      error.hidden = false;
    }
  }

  pageInput.addEventListener("keydown", (e) => {
    if (e.key !== "Enter") return;
    const n = Number(pageInput.value);
    if (Number.isSafeInteger(n) && n >= 1 && n <= pages()) goPage(n);
    else status.textContent = tr("hexInvalidPage");
  });
  offsetInput.addEventListener("keydown", (e) => {
    if (e.key === "Enter") goOffset();
  });
  sizeSel.addEventListener("change", () => {
    const first = page.offset;
    pageSize = Number(sizeSel.value);
    save("hex.page", sizeSel.value);
    void load(Math.floor(first / pageSize) * pageSize);
  });
  widthSel.addEventListener("change", () => {
    grid.setWidth(Number(widthSel.value));
    save("hex.width", widthSel.value);
  });
  colours.addEventListener("change", () => {
    grid.setColours(colours.checked);
    save("hex.colours", colours.checked ? "1" : "0");
  });

  grid.setWidth(Number(widthSel.value));
  grid.setColours(colours.checked);
  const savedTab = saved("hex.tab");
  showTab(TABS.find((t) => t === savedTab) ?? "inspector");
  container.replaceChildren(h("div", { class: "hx" }, toolbar, h("div", { class: "hx-meta" }, status, selInfo), error, h("div", { class: "hx-body" }, grid.el, side)));
  void load(0);
}
