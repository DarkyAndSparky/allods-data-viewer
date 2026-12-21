import { h } from "./dom";
import type { Api } from "./api";
import type { Ui } from "./ctx";

/** What the comparison window needs from the application. */
export type CmpUi = Pick<Ui, "host" | "tr" | "lang" | "rootLabel" | "blobUrl" | "api">;
import { tf } from "./i18n";
import { baseName } from "./paths";

/** The file marked as the left side: its content is kept, so it survives opening another client folder. */
export interface Marked {
  /** The file name and where it came from, for the window title. */
  name: string;
  source: string;
  side: Side;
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
  marked = { name: baseName(path), source: ui.rootLabel, side };
  return marked;
}

export interface DiffLine {
  op: "same" | "add" | "del";
  text: string;
}

/** Longest line count compared on one side; longer texts are not compared (the table would be huge). */
export const DIFF_MAX_LINES = 2000;

/** A line diff by the longest common subsequence; `null` when a side has more than `DIFF_MAX_LINES` lines. */
export function lineDiff(a: string[], b: string[]): DiffLine[] | null {
  if (a.length > DIFF_MAX_LINES || b.length > DIFF_MAX_LINES) return null;
  const w = b.length + 1;
  const t = new Uint16Array((a.length + 1) * w);
  for (let i = a.length - 1; i >= 0; i--) {
    for (let j = b.length - 1; j >= 0; j--) {
      t[i * w + j] = a[i] === b[j] ? (t[(i + 1) * w + j + 1] ?? 0) + 1 : Math.max(t[(i + 1) * w + j] ?? 0, t[i * w + j + 1] ?? 0);
    }
  }
  const out: DiffLine[] = [];
  let i = 0;
  let j = 0;
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) {
      out.push({ op: "same", text: a[i] ?? "" });
      i++;
      j++;
    }
    else if ((t[(i + 1) * w + j] ?? 0) >= (t[i * w + j + 1] ?? 0)) out.push({ op: "del", text: a[i++] ?? "" });
    else out.push({ op: "add", text: b[j++] ?? "" });
  }
  while (i < a.length) out.push({ op: "del", text: a[i++] ?? "" });
  while (j < b.length) out.push({ op: "add", text: b[j++] ?? "" });
  return out;
}

export type Side = { kind: "text"; text: string } | { kind: "image"; png: ArrayBuffer } | { kind: "none" };

export async function load(api: Api | null, path: string): Promise<Side> {
  if (!api) return { kind: "none" };
  const p = await api.preview(path);
  if (p.kind === "text") return { kind: "text", text: p.text };
  if (p.kind === "binary") return { kind: "text", text: p.hex };
  if (p.kind === "image") return { kind: "image", png: await api.image(path, p.index) };
  return { kind: "none" };
}

let box: HTMLDialogElement | null = null;

/** Compares two files in a window: a line diff for text and binary dumps, an overlay for pictures. */
export async function showCompare(ui: CmpUi, left: Marked, b: string, right?: { api: Api; label: string }): Promise<void> {
  const a = left.name;
  box?.remove();
  const body = h("div", { class: "compare-body" }, h("p", { class: "muted", text: ui.tr("loading") }));
  const close = h("button", { class: "btn", text: ui.tr("close"), attrs: { type: "button" } });
  const dialog = h("dialog", { class: "compare" }, h("h2", { text: tf(ui.lang, "compareTitle", { a: `${left.name} (${left.source})`, b: `${baseName(b)} (${right?.label ?? ui.rootLabel})` }) }), body, h("div", { class: "toolbar" }, close));
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  try {
    const x = left.side;
    const y = await load(right?.api ?? ui.api, b);
    if (x.kind === "text" && y.kind === "text") body.replaceChildren(...textView(ui, x.text, y.text));
    else if (x.kind === "image" && y.kind === "image") body.replaceChildren(...imageView(ui, x.png, y.png));
    else body.replaceChildren(h("p", { text: ui.tr("compareUnsupported") }));
  } catch (e) {
    body.replaceChildren(h("p", { class: "muted", text: String((e as { detail?: unknown }).detail ?? e) }));
  }
}

function textView(ui: CmpUi, a: string, b: string): HTMLElement[] {
  const diff = lineDiff(a.split("\n"), b.split("\n"));
  if (diff === null) return [h("p", { text: tf(ui.lang, "compareTooBig", { max: DIFF_MAX_LINES }) })];
  const add = diff.filter((d) => d.op === "add").length;
  const del = diff.filter((d) => d.op === "del").length;
  if (add === 0 && del === 0) return [h("p", { text: ui.tr("compareSame") })];
  const mark = { same: "  ", add: "+ ", del: "- " };
  const pre = h("pre", { class: "diff" }, ...diff.map((d) => h("div", { class: `diff-${d.op}`, text: mark[d.op] + d.text })));
  return [h("p", { text: tf(ui.lang, "compareCounts", { add, del }) }), pre];
}

function imageView(ui: CmpUi, a: ArrayBuffer, b: ArrayBuffer): HTMLElement[] {
  const mk = (data: ArrayBuffer): HTMLImageElement => h("img", { class: "cmp-img", attrs: { src: ui.blobUrl(data, "image/png"), alt: "" } }) as HTMLImageElement;
  const under = mk(a);
  const over = mk(b);
  over.classList.add("over");
  const mode = h("select", { attrs: { "aria-label": ui.tr("compareMode") } }, h("option", { text: ui.tr("compareOverlay"), attrs: { value: "overlay" } }), h("option", { text: ui.tr("compareSideBySide"), attrs: { value: "side" } })) as HTMLSelectElement;
  const mixed = h("input", { attrs: { type: "range", min: "0", max: "100", value: "50", "aria-label": ui.tr("compareMix") } }) as HTMLInputElement;
  const diff = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const stage = h("div", { class: "cmp-stage" }, under, over);
  const zoom = h("input", { attrs: { type: "range", min: "50", max: "400", step: "10", value: "100", "aria-label": ui.tr("zoomLabel") } }) as HTMLInputElement;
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
