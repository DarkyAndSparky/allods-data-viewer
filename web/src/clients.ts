import { h } from "./dom";
import { makeApi, sideInvoke, TAB_SIDES, toAppError, type Api, type Item, type Mark } from "./api";
import { load, markForCompare, showCompare, type Marked } from "./compare";
import type { Ui } from "./ctx";
import { PAGE_SIZE, pageRows } from "./paging";
import { JobQueue } from "./thumbs";
import { clientTools } from "./clients-tools";
import { tf, type Key } from "./i18n";
import { showNotice } from "./notice";
import { withBrowse } from "./pathpick";
import { baseName, joinPath } from "./paths";

/** The parent folder of a virtual path; "" for the root. */
export function parentOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}

type Side = "a" | "b";
type Where = { root: string; dir: string; chosen: string };
// Kept across rebuilds of the window (language change), so the tab comes back as it was.
const where: Record<Side, Where> = { a: { root: "", dir: "", chosen: "" }, b: { root: "", dir: "", chosen: "" } };
let sync = false;
let marking = true;
let tiles = false;
type Filter = "all" | "differs" | "here" | "other" | "same";
const FILTER_KEYS: Record<Filter, Key> = { all: "clientsFilterAll", differs: "clientsFilterDiffers", here: "clientsFilterHere", other: "clientsFilterOther", same: "clientsFilterSame" };
const filters: Record<Side, Filter> = { a: "all", b: "all" };
const lists: Record<Side, Item[]> = { a: [], b: [] };
let marks: Mark[] = [];
let markSeq = 0;
const redraw: Record<Side, () => void> = { a: () => undefined, b: () => undefined };

/** The text of a statistic line for the marks of one folder. */
export function summarize(m: Mark[]): { same: number; differs: number; onlyA: number; onlyB: number; added: number; removed: number; changed: number; filesA: number; filesB: number } {
  const n = { same: 0, differs: 0, onlyA: 0, onlyB: 0, added: 0, removed: 0, changed: 0, filesA: 0, filesB: 0 };
  for (const x of m) {
    if (x.status === "same") n.same++;
    else if (x.status === "differs") n.differs++;
    else if (x.status === "only_a") n.onlyA++;
    else n.onlyB++;
    n.added += x.added;
    n.removed += x.removed;
    n.changed += x.changed;
    n.filesA += x.files_a;
    n.filesB += x.files_b;
  }
  return n;
}

/** Whether a mark passes a column's filter; `here` is the side of the column. */
export function passes(m: Mark | undefined, f: Filter, here: Side): boolean {
  if (f === "all" || !m) return f === "all";
  const mine = here === "a" ? "only_a" : "only_b";
  const theirs = here === "a" ? "only_b" : "only_a";
  if (f === "differs") return m.status !== "same";
  if (f === "here") return m.status === mine;
  if (f === "other") return m.status === theirs;
  return m.status === "same";
}

interface Column {
  el: HTMLElement;
  /** Shows the folder of `path` and chooses the file; rejects when the path is not there. */
  goto(path: string, propagate: boolean): Promise<void>;
  /** Shows a folder (without choosing a file). */
  openDir(path: string): Promise<void>;
  api(): Api | null;
  root(): string;
}

/** The "Two clients" tab: two columns side by side, each browsing its own client; files of the two can be compared. */
export function clientsPane(ui: Ui): HTMLElement {
  // The tab has two sessions of its own: it works without anything opened in the viewer.
  const raw = ui.api?.raw;
  const apiA = raw ? makeApi(sideInvoke(raw, TAB_SIDES[0])) : null;
  const apiB = raw ? makeApi(sideInvoke(raw, TAB_SIDES[1])) : null;
  const fail = (e: unknown): void => showNotice(ui.notice, String(toAppError(e).detail), ui.tr("close"));
  const stats = h("div", { class: "muted clients-stats" });
  const showStats = (): void => {
    if (marks.length === 0) return void (stats.textContent = "");
    const n = summarize(marks);
    stats.textContent = tf(ui.lang, "clientsStats", { same: n.same, differs: n.differs, a: n.onlyA, b: n.onlyB, add: n.added, rem: n.removed, chg: n.changed, fa: n.filesA, fb: n.filesB });
  };
  const refreshMarks = async (): Promise<void> => {
    const seq = ++markSeq;
    marks = [];
    const ready = marking && apiA && where.a.root !== "" && where.b.root !== "" && where.a.dir === where.b.dir;
    if (!ready) {
      showStats();
      redraw.a();
      redraw.b();
      stats.textContent = marking && where.a.root !== "" && where.b.root !== "" ? ui.tr("clientsOtherFolder") : "";
      return;
    }
    stats.textContent = ui.tr("clientsCounting");
    try {
      const got = await apiA.compareDir(where.a.dir, ...TAB_SIDES);
      if (seq !== markSeq) return;
      marks = got;
    } catch (e) {
      if (seq === markSeq) stats.textContent = String(toAppError(e).detail);
      return;
    }
    showStats();
    redraw.a();
    redraw.b();
  };
  const other = (s: Side): Column | undefined => (s === "a" ? colB : colA);

  const column = (side: Side, api: Api | null): Column => {
    const st = where[side];
    const input = h("input", { class: "path", attrs: { type: "text", placeholder: ui.tr("paneBPath"), "aria-label": ui.tr("paneBPath"), spellcheck: "false" } }) as HTMLInputElement;
    const up = h("button", { class: "btn", text: ui.tr("paneBUp"), attrs: { type: "button" } }) as HTMLButtonElement;
    const title = h("div", { class: "clients-title", text: side === "a" ? ui.tr("clientsA") : ui.tr("clientsB") });
    const here = h("div", { class: "mono muted clients-where" });
    const list = h("div", { class: "paneb-list", attrs: { role: "list" } });
    const peek = h("div", { class: "paneb-peek", attrs: { "aria-label": ui.tr("paneBPreview") } });

    const label = (): string => (st.root === "" ? ui.tr("paneBNone") : `${st.root}${st.dir === "" ? "" : ` / ${st.dir}`}`);
    const sortItems = (v: Item[]): Item[] =>
      v.slice().sort((x, y) => Number(y.is_dir || y.is_pak) - Number(x.is_dir || x.is_pak) || x.name.localeCompare(y.name, undefined, { numeric: true, sensitivity: "base" }));
    const queue = new JobQueue(2);
    let observer: IntersectionObserver | null = null;
    const seen = (): IntersectionObserver =>
      (observer ??= new IntersectionObserver(
        (es) => {
          for (const e of es) {
            if (!e.isIntersecting) continue;
            observer?.unobserve(e.target);
            (e.target as HTMLElement & { load?: () => void }).load?.();
          }
        },
        { rootMargin: "150px" },
      ));
    /** Fills the tile with its picture when it scrolls into view (pictures only). */
    const watch = (tile: HTMLElement, box: HTMLElement, full: string, dir: string): void => {
      (tile as HTMLElement & { load?: () => void }).load = () => {
        void queue
          .add(async () => (st.dir === dir && api ? ui.blobUrl(await api.image(full), "image/png") : null))
          .then((url) => url && st.dir === dir && box.replaceChildren(h("img", { attrs: { src: url, alt: "", loading: "lazy" } })))
          .catch(() => (box.textContent = ui.tr("thumbNone")));
      };
      seen().observe(tile);
    };
    const draw = (): void => {
      observer?.disconnect();
      queue.clear();
      const mine = lists[side];
      const by = new Map(marks.flatMap((m) => m.parts.map((p): [string, Mark] => [p, m])));
      const active = marking && marks.length > 0 && where.a.dir === where.b.dir;
      const theirs = side === "a" ? "only_b" : "only_a";
      const ghosts = active ? lists[side === "a" ? "b" : "a"].filter((it) => by.get(it.name)?.status === theirs) : [];
      const shown = sortItems([...mine, ...ghosts]).filter((it) => !active || passes(by.get(it.name), filters[side], side));
      const build = (it: Item): HTMLElement => {
          const m = active ? by.get(it.name) : undefined;
          const ghost = m?.status === theirs;
          const full = joinPath(st.dir, it.name);
          const icon = it.is_dir ? "\uD83D\uDCC1 " : it.is_pak ? "\uD83D\uDCE6 " : "";
          const badge = !m || m.status === "same" ? "" : ghost ? ui.tr(side === "a" ? "clientsOnlyInB" : "clientsOnlyInA") : m.status === "differs" ? `\u2260 +${m.added} \u2212${m.removed} ~${m.changed}` : ui.tr("clientsOnlyHere");
          const cls = m ? ` mk-${ghost ? "ghost" : m.status}` : "";
          const row = tiles
            ? h("button", { class: `ctile${cls}`, attrs: { type: "button", role: "listitem", title: it.name } }, h("span", { class: "thumb", text: it.is_dir || it.is_pak ? icon : "" }), h("span", { class: "name", text: it.name }), h("span", { class: "meta", text: badge }))
            : h("button", { class: `paneb-row${cls}`, text: `${icon}${it.name}${badge === "" ? "" : `   ${badge}`}`, attrs: { type: "button", role: "listitem" } });
          if (tiles && !ghost && it.kind === "texture" && !it.is_dir) watch(row, row.firstElementChild as HTMLElement, full, st.dir);
          if (ghost) row.setAttribute("aria-disabled", "true");
          else row.addEventListener("click", () => void (it.is_dir || it.is_pak ? goDir(full, true) : choose(full, true)).catch(fail));
          return row;
      };
      list.classList.toggle("ctiles", tiles);
      list.replaceChildren();
      if (shown.length === 0) list.append(h("div", { class: "muted", text: ui.tr("paneBEmpty") }));
      else pageRows(list, shown, PAGE_SIZE, build, (n) => tf(ui.lang, "moreRows", { n }));
    };
    redraw[side] = draw;
    const showDir = async (path: string): Promise<void> => {
      if (!api) return;
      lists[side] = await api.listDir(path);
      st.dir = path;
      up.disabled = path === "";
      here.textContent = label();
      draw();
      void refreshMarks();
    };
    const goDir = async (path: string, propagate: boolean): Promise<void> => {
      await showDir(path);
      if (propagate && sync) void other(side)?.openDir(path).catch(() => undefined);
    };
    const choose = async (path: string, propagate: boolean): Promise<void> => {
      st.chosen = path;
      peek.replaceChildren(h("div", { class: "muted", text: baseName(path) }));
      if (propagate && sync) void other(side)?.goto(path, false).catch(() => undefined);
      const side2 = await load(api, path);
      if (st.chosen !== path) return;
      if (side2.kind === "text") peek.replaceChildren(h("pre", { class: "diff", text: side2.text.slice(0, 4000) }));
      else if (side2.kind === "image") peek.replaceChildren(h("img", { class: "cmp-img", attrs: { src: ui.blobUrl(side2.png, "image/png"), alt: baseName(path) } }));
      else peek.replaceChildren(h("div", { class: "muted", text: baseName(path) }));
    };
    const goto = async (path: string, propagate: boolean): Promise<void> => {
      await showDir(parentOf(path));
      await choose(path, propagate);
    };
    up.addEventListener("click", () => void goDir(parentOf(st.dir), true).catch(fail));
    here.textContent = label();
    up.disabled = st.dir === "";

    const openRoot = (): void => {
      const p = input.value.trim();
      if (p === "" || !api) return;
      api.openPath(p).then((r) => {
        Object.assign(st, { root: r, dir: "", chosen: "" });
        peek.replaceChildren();
        return showDir("");
      }, fail);
    };
    const parts: HTMLElement[] = [title];
    const open = h("button", { class: "btn", text: ui.tr("paneBOpen"), attrs: { type: "button" } });
    open.addEventListener("click", openRoot);
    input.addEventListener("keydown", (e) => e.key === "Enter" && openRoot());
    if (st.root !== "") input.value = st.root;
    parts.push(h("div", { class: "tool-row" }, withBrowse(input, "either", ui.dialogs, (k) => ui.tr(k)), open));
    const pick = h("select", { attrs: { "aria-label": ui.tr("clientsFilter") } }, ...(["all", "differs", "here", "other", "same"] as Filter[]).map((f) => h("option", { text: ui.tr(FILTER_KEYS[f]), attrs: { value: f } }))) as HTMLSelectElement;
    pick.value = filters[side];
    pick.addEventListener("change", () => {
      filters[side] = pick.value as Filter;
      draw();
    });
    const tilesBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
    tilesBox.checked = tiles;
    tilesBox.addEventListener("change", () => {
      tiles = tilesBox.checked;
      redraw.a();
      redraw.b();
    });
    parts.push(here, h("div", { class: "tool-row" }, up, pick, h("label", {}, tilesBox, ui.tr("viewThumbs"))), list, peek);
    if (st.root !== "" && api) showDir(st.dir).then(() => (st.chosen !== "" ? choose(st.chosen, false) : undefined)).catch(() => showDir("").catch(fail));
    return { el: h("section", { class: "clients-col" }, ...parts), goto, openDir: showDir, api: () => api, root: () => st.root };
  };

  const colA = column("a", apiA);
  const colB = column("b", apiB);
  const syncBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  syncBox.checked = sync;
  syncBox.addEventListener("change", () => (sync = syncBox.checked));
  const markBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  markBox.checked = marking;
  markBox.addEventListener("change", () => {
    marking = markBox.checked;
    void refreshMarks();
  });
  const same = (from: Side): HTMLButtonElement => {
    const b = h("button", { class: "btn", text: ui.tr(from === "a" ? "clientsAtoB" : "clientsBtoA"), attrs: { type: "button" } }) as HTMLButtonElement;
    b.addEventListener("click", () => {
      const path = where[from].chosen;
      if (path === "") return showNotice(ui.notice, ui.tr(from === "a" ? "paneBNoA" : "paneBNoB"), ui.tr("close"));
      (other(from) as Column).goto(path, false).catch(() => showNotice(ui.notice, ui.tr("paneBNotFound"), ui.tr("close")));
    });
    return b;
  };
  const cmp = h("button", { class: "btn", text: ui.tr("clientsCompare"), attrs: { type: "button" } });
  cmp.addEventListener("click", () => {
    const [pa, pb] = [where.a.chosen, where.b.chosen];
    if (pa === "") return showNotice(ui.notice, ui.tr("paneBNoA"), ui.tr("close"));
    if (pb === "" || !apiB) return showNotice(ui.notice, ui.tr("paneBNoB"), ui.tr("close"));
    load(apiA, pa).then((side) => {
      const m: Marked = { name: baseName(pa), source: where.a.root, side };
      markForCompare(m);
      return showCompare(ui, m, pb, { api: apiB, label: where.b.root });
    }, fail);
  });
  const bar = h("div", { class: "tool-row clients-bar" }, same("a"), same("b"), h("label", {}, syncBox, ui.tr("clientsSync")), h("label", {}, markBox, ui.tr("clientsMark")), cmp);
  const tools = clientTools(ui, apiA, apiB, {
    dir: () => (where.a.root !== "" && where.b.root !== "" && where.a.dir === where.b.dir ? where.a.dir : ""),
    marks: () => marks,
    go: (side, path, isFile) => void (isFile ? (side === "a" ? colA : colB).goto(path, false) : (side === "a" ? colA : colB).openDir(path)).catch(fail),
    goBoth: (path, isFile) => {
      for (const c of [colA, colB]) void (isFile ? c.goto(path, false) : c.openDir(path)).catch(() => undefined);
    },
  });
  return h("div", { class: "clients", attrs: { hidden: "" } }, bar, tools.bar, tools.panel, stats, h("div", { class: "clients-cols" }, colA.el, colB.el));
}
