import { h } from "./dom";
import type { Api } from "./api";
import { PAGE_SIZE, pageRows } from "./paging";
import type { Ui } from "./ctx";

/** What the comparison window needs from the application. */
export type CmpUi = Pick<Ui, "host" | "tr" | "lang" | "rootLabel" | "blobUrl" | "api">;
import { tf } from "./i18n";
import { baseName } from "./paths";
import { renderHexDiffPanel, type BinarySide } from "./hex-diff";
import { hexComparePanel } from "./previews/hex-compare";
import { sumsBar } from "./compare-sums";

/** The file marked as the left side: its content is kept, so it survives opening another client folder. */
export interface Marked {
  /** The file name and where it came from, for the window title. */
  name: string;
  source: string;
  side: Side;
  /** Where the file was read from, for its checksums. */
  path?: string;
  api?: Api | null;
}
let marked: Marked | null = null;
export const markedForCompare = (): Marked | null => marked;
export function markForCompare(m: Marked | null): void {
  marked = m;
}

/** Reads the file now and keeps it as the left side; returns the mark, or null when it cannot be compared. */
export async function captureMark(ui: CmpUi, path: string): Promise<Marked | null> {
  const side = await load(ui.api, path);
  if (side.kind === "none") return null;
  marked = { name: baseName(path), source: ui.rootLabel, side, path, api: ui.api };
  return marked;
}

export interface DiffLine {
  op: "same" | "add" | "del";
  text: string;
}

/**
 * Work the line diff may spend: about `(lines of both sides) x (edits)` steps. Files that differ
 * more than this allows are still compared, but as one block (see [`diffLines`]).
 */
const DIFF_WORK = 200_000_000;
/** The most edits the line diff looks for; its memory grows with the square of this. */
const DIFF_MAX_EDITS = 3000;

/** The result of a line diff: `coarse` tells that the changed block was not compared line by line. */
export interface LineDiff {
  lines: DiffLine[];
  coarse: boolean;
}

/** The shortest edit script of `a` into `b` (Myers, O(ND)); `null` when it needs more than `maxEdits` edits. */
function myers(a: string[], b: string[], maxEdits: number): DiffLine[] | null {
  const n = a.length;
  const m = b.length;
  const max = Math.min(n + m, maxEdits);
  const off = max + 1;
  const v = new Int32Array(2 * max + 3);
  const trace: Int32Array[] = [];
  for (let d = 0; d <= max; d++) {
    trace.push(v.slice(off - d, off + d + 1));
    for (let k = -d; k <= d; k += 2) {
      let x = k === -d || (k !== d && (v[off + k - 1] ?? 0) < (v[off + k + 1] ?? 0)) ? (v[off + k + 1] ?? 0) : (v[off + k - 1] ?? 0) + 1;
      let y = x - k;
      while (x < n && y < m && a[x] === b[y]) {
        x++;
        y++;
      }
      v[off + k] = x;
      if (x >= n && y >= m) return backtrack(a, b, trace, d);
    }
  }
  return null;
}

function backtrack(a: string[], b: string[], trace: Int32Array[], last: number): DiffLine[] {
  const out: DiffLine[] = [];
  let x = a.length;
  let y = b.length;
  for (let d = last; d > 0; d--) {
    const prev = trace[d] as Int32Array; // v before round d, index k + d
    const at = (k: number): number => prev[k + d] ?? 0;
    const k = x - y;
    const pk = k === -d || (k !== d && at(k - 1) < at(k + 1)) ? k + 1 : k - 1;
    const px = at(pk);
    const py = px - pk;
    while (x > px && y > py) {
      out.push({ op: "same", text: a[x - 1] ?? "" });
      x--;
      y--;
    }
    if (x === px) out.push({ op: "add", text: b[py] ?? "" });
    else out.push({ op: "del", text: a[px] ?? "" });
    x = px;
    y = py;
  }
  while (x > 0 && y > 0) {
    out.push({ op: "same", text: a[x - 1] ?? "" });
    x--;
    y--;
  }
  return out.reverse();
}

/**
 * A line diff of any two texts. The common beginning and end are cut off first, so two big files
 * with few edits are cheap. When the middle needs too many edits, it is given as all removed lines
 * and then all added lines (`coarse`): correct, but not minimal.
 */
export function diffLines(a: string[], b: string[]): LineDiff {
  let lo = 0;
  while (lo < a.length && lo < b.length && a[lo] === b[lo]) lo++;
  let ea = a.length;
  let eb = b.length;
  while (ea > lo && eb > lo && a[ea - 1] === b[eb - 1]) {
    ea--;
    eb--;
  }
  const ma = a.slice(lo, ea);
  const mb = b.slice(lo, eb);
  const budget = Math.max(50, Math.min(DIFF_MAX_EDITS, Math.floor(DIFF_WORK / Math.max(1, ma.length + mb.length))));
  const mid = ma.length === 0 || mb.length === 0 ? [...ma.map((t): DiffLine => ({ op: "del", text: t })), ...mb.map((t): DiffLine => ({ op: "add", text: t }))] : myers(ma, mb, budget);
  const coarse = mid === null;
  const body = mid ?? [...ma.map((t): DiffLine => ({ op: "del", text: t })), ...mb.map((t): DiffLine => ({ op: "add", text: t }))];
  return {
    lines: [...a.slice(0, lo).map((t): DiffLine => ({ op: "same", text: t })), ...body, ...a.slice(ea).map((t): DiffLine => ({ op: "same", text: t }))],
    coarse,
  };
}

/** A line diff of two texts (see [`diffLines`]). */
export function lineDiff(a: string[], b: string[]): DiffLine[] {
  return diffLines(a, b).lines;
}

/** A row of the diff view: a line, or a run of `count` unchanged lines folded away. */
export type DiffRow = DiffLine | { op: "fold"; count: number };

/** Folds the runs of unchanged lines longer than twice `context`, keeping `context` lines next to each change. */
export function foldContext(lines: DiffLine[], context: number): DiffRow[] {
  const out: DiffRow[] = [];
  let i = 0;
  while (i < lines.length) {
    if ((lines[i] as DiffLine).op !== "same") {
      out.push(lines[i] as DiffLine);
      i++;
      continue;
    }
    let j = i;
    while (j < lines.length && (lines[j] as DiffLine).op === "same") j++;
    const first = i === 0;
    const last = j === lines.length;
    const head = first ? 0 : context;
    const tail = last ? 0 : context;
    if (j - i <= head + tail + 1) out.push(...lines.slice(i, j));
    else {
      out.push(...lines.slice(i, i + head), { op: "fold", count: j - i - head - tail }, ...lines.slice(j - tail, j));
    }
    i = j;
  }
  return out;
}

export type Side =
  | { kind: "text"; text: string; cut: boolean }
  | { kind: "image"; png: ArrayBuffer }
  | ({ kind: "binary" } & BinarySide)
  | { kind: "none" };

export async function load(api: Api | null, path: string): Promise<Side> {
  if (!api) return { kind: "none" };
  const p = await api.preview(path);
  if (p.kind === "text") return { kind: "text", text: p.text, cut: p.truncated };
  if (p.kind === "image") return { kind: "image", png: await api.image(path, p.index) };
  // Capture a bounded raw window for binary files and formats without a dedicated visual diff.
  const window = await api.readBinaryWindow(path, 0, 4096);
  return { kind: "binary", bytes: window.bytes, size: window.total_size };
}

let box: HTMLDialogElement | null = null;

/** Compares text by lines, pictures visually, and other resource kinds by a bounded raw byte window. */
export async function showCompare(ui: CmpUi, left: Marked, b: string, right?: { api: Api; label: string; side?: string }): Promise<void> {
  const a = left.name;
  box?.remove();
  const body = h("div", { class: "compare-body" }, h("p", { class: "muted", text: ui.tr("loading") }));
  const close = h("button", { class: "btn", text: "\u2715", attrs: { type: "button", title: ui.tr("close"), "aria-label": ui.tr("close") } });
  const who = (key: "compareSideA" | "compareSideB", name: string, source: string): HTMLElement => h("div", { class: "cmp-who", text: tf(ui.lang, key, { n: name, s: source }), attrs: { title: `${name} (${source})` } });
  const head = h("div", { class: "cmp-head" }, h("div", { class: "cmp-names" }, h("strong", { text: ui.tr("compareHead") }), who("compareSideA", left.name, left.source), who("compareSideB", baseName(b), right?.label ?? ui.rootLabel)), close);
  const rightApi = right?.api ?? ui.api;
  const sums = sumsBar(
    (k) => ui.tr(k),
    left.api && left.path ? { api: left.api, path: left.path, name: left.name } : null,
    rightApi ? { api: rightApi, path: b, name: baseName(b) } : null,
  );
  const dialog = h("dialog", { class: "compare" }, head, sums, body);
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => dialog.remove());
  dialog.addEventListener("keydown", (e) => {
    if (e.key !== "F3") return;
    e.preventDefault();
    dialog.querySelector(".toolbar.compact")?.dispatchEvent(new CustomEvent("diffkey", { detail: e.shiftKey ? -1 : 1 }));
  });
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  try {
    const x = left.side;
    const y = await load(right?.api ?? ui.api, b);
    if (x.kind === "text" && y.kind === "text") body.replaceChildren(...textView(ui, x.text, y.text, x.cut || y.cut));
    else if (x.kind === "image" && y.kind === "image") body.replaceChildren(...imageView(ui, x.png, y.png));
    else if (x.kind === "binary" && y.kind === "binary") {
      const diff = h("div", { class: "cmp-hex-diff" });
      renderHexDiffPanel(diff, x, y, (key, values) => tf(ui.lang, key, values));
      body.replaceChildren(diff);
      // the whole resource side by side, compared in Rust, when both clients are known
      // (the "Two clients" tab, or two files of the folder that is open now: bookmarks and the tree menu)
      const sameFolder = right === undefined && left.source === ui.rootLabel && ui.api;
      const rightApi = right?.api ?? ui.api;
      if (left.api && left.path && rightApi && (right?.side || sameFolder)) {
        diff.append(hexComparePanel({ left: { api: left.api, path: left.path }, right: { api: rightApi, path: b, side: right?.side }, tr: (k) => ui.tr(k) }));
      }
    } else body.replaceChildren(h("p", { text: ui.tr("compareUnsupported") }));
  } catch (e) {
    body.replaceChildren(h("p", { class: "muted", text: String((e as { detail?: unknown }).detail ?? e) }));
  }
}

/** The number of separate changed blocks (hunks) in a diff. */
export function countHunks(lines: DiffLine[]): number {
  let n = 0;
  lines.forEach((d, i) => {
    if (d.op !== "same" && (i === 0 || (lines[i - 1] as DiffLine).op === "same")) n++;
  });
  return n;
}

/** The first row of every changed block among the rows drawn in `view` (unified or side by side). */
export function hunkStarts(view: HTMLElement): HTMLElement[] {
  const changed = (el: Element | null): boolean => el !== null && (el.matches(".diff-add, .diff-del") || el.querySelector(".sbs-cell.diff-add, .sbs-cell.diff-del") !== null);
  return [...view.children].filter((el): el is HTMLElement => el instanceof HTMLElement && changed(el) && !changed(el.previousElementSibling));
}

/** A row of the side-by-side view: the left and right line (either may be missing), or a fold. */
export type SideRow = { l: string | null; r: string | null; kind: "same" | "change" } | { fold: number };

/** Pairs the removed and added lines of every changed block, so a changed line sits on one row. */
export function sideRows(rows: DiffRow[]): SideRow[] {
  const out: SideRow[] = [];
  let dels: string[] = [];
  let adds: string[] = [];
  const flush = (): void => {
    const n = Math.max(dels.length, adds.length);
    for (let i = 0; i < n; i++) out.push({ l: dels[i] ?? null, r: adds[i] ?? null, kind: "change" });
    dels = [];
    adds = [];
  };
  for (const r of rows) {
    if (r.op === "del") dels.push(r.text);
    else if (r.op === "add") adds.push(r.text);
    else {
      flush();
      out.push(r.op === "fold" ? { fold: r.count } : { l: r.text, r: r.text, kind: "same" });
    }
  }
  flush();
  return out;
}

function textView(ui: CmpUi, a: string, b: string, cut: boolean): HTMLElement[] {
  const { lines, coarse } = diffLines(a.split("\n"), b.split("\n"));
  const add = lines.filter((d) => d.op === "add").length;
  const del = lines.filter((d) => d.op === "del").length;
  const notes = [...(cut ? [h("p", { class: "muted", text: ui.tr("compareCut") })] : []), ...(coarse ? [h("p", { class: "muted", text: ui.tr("compareCoarse") })] : [])];
  if (add === 0 && del === 0) return [...notes, h("p", { text: ui.tr("compareSame") })];
  const mark = { same: "  ", add: "+ ", del: "- " };
  const all = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const mode = h("select", { attrs: { "aria-label": ui.tr("compareMode") } }, h("option", { text: ui.tr("compareSideBySide"), attrs: { value: "side" } }), h("option", { text: ui.tr("compareUnified"), attrs: { value: "unified" } })) as HTMLSelectElement;
  const view = h("div", { class: "diff" });
  const more = (n: number): string => tf(ui.lang, "moreRows", { n });
  const fold = (n: number): HTMLElement => h("div", { class: "diff-fold muted", text: tf(ui.lang, "compareFold", { n }) });
  const draw = (): void => {
    view.replaceChildren();
    const rows = all.checked ? lines : foldContext(lines, 3);
    if (mode.value === "unified") {
      pageRows(view, rows, PAGE_SIZE, (d) => (d.op === "fold" ? fold(d.count) : h("div", { class: `diff-${d.op}`, text: mark[d.op] + d.text })), more);
      return;
    }
    const cell = (text: string | null, cls: string): HTMLElement => h("div", { class: `sbs-cell ${text === null ? "diff-empty" : cls}`, text: text ?? "" });
    pageRows(view, sideRows(rows), PAGE_SIZE, (r) => ("fold" in r ? fold(r.fold) : h("div", { class: "sbs" }, cell(r.l, r.kind === "same" ? "" : "diff-del"), cell(r.r, r.kind === "same" ? "" : "diff-add"))), more);
  };
  const total = countHunks(lines);
  const where = h("span", { class: "muted diff-where", attrs: { "aria-live": "polite" } });
  let at = -1;
  /** Goes to the next (+1) or previous (-1) changed block; the next page of rows is loaded when the block is further on. */
  const jump = (dir: 1 | -1): void => {
    let starts = hunkStarts(view);
    if (dir > 0 && at + 1 >= starts.length) {
      view.querySelector<HTMLButtonElement>(".more-all:not([hidden])")?.click();
      if (hunkStarts(view).length <= starts.length) view.querySelector<HTMLButtonElement>(".more-rows:not([hidden])")?.click();
      starts = hunkStarts(view);
    }
    if (starts.length === 0) return;
    at = (at + dir + starts.length) % starts.length;
    for (const el of view.querySelectorAll(".diff-current")) el.classList.remove("diff-current");
    const el = starts[at] as HTMLElement;
    el.classList.add("diff-current");
    el.scrollIntoView?.({ block: "center" });
    where.textContent = tf(ui.lang, "diffPosition", { n: at + 1, total });
  };
  const nav = (label: "diffPrev" | "diffNext", glyph: string, dir: 1 | -1): HTMLElement => {
    const b = h("button", { class: "btn icon", text: glyph, attrs: { type: "button", title: ui.tr(label), "aria-label": ui.tr(label) } });
    b.addEventListener("click", () => jump(dir));
    return b;
  };
  const wrap = h("div", { class: "toolbar compact" }, mode, h("label", {}, all, ui.tr("compareAll")), nav("diffPrev", "\u25B2", -1), nav("diffNext", "\u25BC", 1), where, h("span", { class: "muted", text: tf(ui.lang, "compareCounts", { add, del }) }));
  // F3 / Shift+F3 step through the differences while the window is open
  wrap.addEventListener("diffkey", (e) => jump((e as CustomEvent<1 | -1>).detail));
  all.addEventListener("change", () => ((at = -1), draw()));
  mode.addEventListener("change", () => ((at = -1), draw()));
  draw();
  return [...notes, wrap, view];
}

function imageView(ui: CmpUi, a: ArrayBuffer, b: ArrayBuffer): HTMLElement[] {
  const mk = (data: ArrayBuffer): HTMLImageElement => h("img", { class: "cmp-img", attrs: { src: ui.blobUrl(data, "image/png"), alt: "" } }) as HTMLImageElement;
  const under = mk(a);
  const over = mk(b);
  over.classList.add("over");
  const mode = h("select", { attrs: { "aria-label": ui.tr("compareMode") } }, h("option", { text: ui.tr("compareSideBySide"), attrs: { value: "side" } }), h("option", { text: ui.tr("compareOverlay"), attrs: { value: "overlay" } })) as HTMLSelectElement;
  const mixed = h("input", { attrs: { type: "range", min: "0", max: "100", value: "50", "aria-label": ui.tr("compareMix") } }) as HTMLInputElement;
  const diff = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const stage = h("div", { class: "cmp-stage" }, under, over);
  const zoom = h("input", { attrs: { type: "range", min: "25", max: "400", step: "5", value: "100", "aria-label": ui.tr("zoomLabel") } }) as HTMLInputElement;
  const left = h("div", { class: "cmp-pane" }, mk(a));
  const right = h("div", { class: "cmp-pane" }, mk(b));
  const pair = h("div", { class: "cmp-pair" }, left, right);
  let syncing = false;
  const follow = (from: HTMLElement, to: HTMLElement): void =>
    from.addEventListener("scroll", () => {
      if (syncing) return;
      syncing = true;
      to.scrollLeft = from.scrollLeft;
      to.scrollTop = from.scrollTop;
      syncing = false;
    });
  follow(left, right);
  follow(right, left);
  const view = (): void => {
    const side = mode.value === "side";
    stage.hidden = side;
    pair.hidden = !side;
    mixed.disabled = diff.disabled = side;
    zoom.disabled = !side;
    for (const img of pair.querySelectorAll("img")) img.style.width = `${zoom.value}%`;
  };
  mode.addEventListener("change", view);
  zoom.addEventListener("input", view);
  const apply = (): void => {
    over.style.opacity = diff.checked ? "1" : String(Number(mixed.value) / 100);
    over.style.mixBlendMode = diff.checked ? "difference" : "normal";
  };
  mixed.addEventListener("input", apply);
  diff.addEventListener("change", apply);
  apply();
  view();
  return [h("div", { class: "toolbar compact" }, mode, h("label", {}, ui.tr("compareMix") + " ", mixed), h("label", {}, diff, ui.tr("compareDiff")), h("label", {}, ui.tr("zoomLabel") + " ", zoom)), stage, pair];
}
