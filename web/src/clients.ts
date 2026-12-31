import { h } from "./dom";
import { makeApi, sideInvoke, TAB_SIDES, toAppError, type Api, type Item, type Mark } from "./api";
import { load, markForCompare, showCompare, type Marked } from "./compare";
import type { Ui } from "./ctx";
import { PAGE_SIZE, paged, pageRows } from "./paging";
import { JobQueue, ModelSnapshot } from "./thumbs";
import { clientTools } from "./clients-tools";
import { peekFile } from "./clients-peek";
import { tf, type Key } from "./i18n";
import { showNotice } from "./notice";
import { entryMenu } from "./bookmarks";
import { saveRaw } from "./saveas";
import { withBrowse } from "./pathpick";
import { baseName, joinPath } from "./paths";
import { save, saved } from "./state";

/** The parent folder of a virtual path; "" for the root. */
export function parentOf(path: string): string {
  const i = path.lastIndexOf("/");
  return i < 0 ? "" : path.slice(0, i);
}

type Side = "a" | "b";
type Where = { root: string; dir: string; chosen: string };
// Kept across rebuilds of the window (language change), so the tab comes back as it was.
const where: Record<Side, Where> = { a: { root: "", dir: "", chosen: "" }, b: { root: "", dir: "", chosen: "" } };
/** Sides whose folder came from the last run: their client must be opened again before it can be listed. */
const reopen: Record<Side, boolean> = { a: false, b: false };
const flag = (key: string, fallback: boolean): boolean => (saved(key) ?? (fallback ? "1" : "0")) === "1";
const keep = (key: string, on: boolean): void => save(key, on ? "1" : "0");
// Remembered between runs: each column keeps its own thumbnails switch.
let sync = flag("clients.follow", false);
let marking = flag("clients.marks", true);
const tiles: Record<Side, boolean> = { a: flag("clients.tiles.a", false), b: flag("clients.tiles.b", false) };
/** What a column shows: its hierarchy (folders, the chosen file marked) or the chosen file. */
const views: Record<Side, "tree" | "file"> = { a: "tree", b: "tree" };
type Filter = "all" | "differs" | "here" | "other" | "same";
const FILTER_KEYS: Record<Filter, Key> = { all: "clientsFilterAll", differs: "clientsFilterDiffers", here: "clientsFilterHere", other: "clientsFilterOther", same: "clientsFilterSame" };
const filters: Record<Side, Filter> = { a: "all", b: "all" };
const lists: Record<Side, Item[]> = { a: [], b: [] };
const menuCloseListeners = new WeakMap<HTMLElement, (event: MouseEvent) => void>();

const STATE_KEY = "clients.state";
const text = (v: unknown): string => (typeof v === "string" ? v : "");
/** Puts back what the tab showed when the application was closed (roots, folders, files, filters, views). */
function restoreState(): void {
  try {
    const raw = JSON.parse(saved(STATE_KEY) ?? "null") as Record<string, Record<string, unknown>> | null;
    if (raw === null || typeof raw !== "object") return;
    for (const s of ["a", "b"] as Side[]) {
      const own = raw[s];
      if (typeof own !== "object" || own === null) continue;
      const f = own["filter"];
      if (typeof f === "string" && f in FILTER_KEYS) filters[s] = f as Filter;
      views[s] = own["view"] === "file" ? "file" : "tree";
      Object.assign(where[s], { root: text(own["root"]), dir: text(own["dir"]), chosen: text(own["chosen"]) });
      reopen[s] = where[s].root !== "";
      if (!reopen[s]) views[s] = "tree";
    }
  } catch {
    /* damaged storage: the tab starts empty */
  }
}
/** Remembers the state of both columns for the next run. */
function rememberState(): void {
  save(STATE_KEY, JSON.stringify({ a: { ...where.a, filter: filters.a, view: views.a }, b: { ...where.b, filter: filters.b, view: views.b } }));
}
restoreState();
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
    let navigationSeq = 0;
    let searchSeq = 0;
    let previewSeq = 0;
    let rootSeq = 0;
    let opening = false;
    const input = h("input", { class: "path", attrs: { type: "text", placeholder: ui.tr("paneBPath"), "aria-label": ui.tr("paneBPath"), spellcheck: "false" } }) as HTMLInputElement;
    const up = h("button", { class: "btn", text: ui.tr("paneBUp"), attrs: { type: "button" } }) as HTMLButtonElement;
    const title = h("span", { class: "clients-title", text: side === "a" ? ui.tr("clientsA") : ui.tr("clientsB") });
    const results = h("div", { class: "clients-results", attrs: { hidden: "" } });
    const body = h("div", { class: "col-body" });
    const here = h("span", { class: "clients-where-text" });
    const list = h("div", { class: "paneb-list", attrs: { role: "list" } });
    const peek = h("div", { class: "paneb-peek", attrs: { "aria-label": ui.tr("paneBPreview") } });

    // Up is possible from a subfolder, and from the file view of a file (back to its folder).
    const syncUp = (): void => void (up.disabled = st.dir === "" && !(views[side] === "file" && st.chosen !== ""));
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
    const watch = (tile: HTMLElement, box: HTMLElement, full: string, dir: string, model: boolean): void => {
      const root = st.root;
      (tile as HTMLElement & { load?: () => void }).load = () => {
        void queue
          .add(async () => {
            if (st.dir !== dir || st.root !== root || !api) return null;
            if (!model) {
              const bytes = await api.image(full);
              if (st.dir !== dir || st.root !== root) return null;
              return ui.blobUrl(bytes, "image/png");
            }
            ui.snapshot ??= new ModelSnapshot();
            const mesh = await api.mesh(full);
            if (st.dir !== dir || st.root !== root) return null;
            const blob = await ui.snapshot.render(mesh);
            if (!blob || st.dir !== dir || st.root !== root) return null;
            const u = URL.createObjectURL(blob);
            ui.urls.push(u);
            return u;
          })
          .then((url) => (url ? st.dir === dir && st.root === root && box.replaceChildren(h("img", { attrs: { src: url, alt: "", loading: "lazy" } })) : void (box.textContent = ui.tr("thumbNone"))))
          .catch(() => (box.textContent = ui.tr("thumbNone")));
      };
      if (typeof IntersectionObserver === "undefined") (tile as HTMLElement & { load?: () => void }).load?.();
      else seen().observe(tile);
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
          const row = tiles[side]
            ? h("button", { class: `ctile${cls}`, attrs: { type: "button", role: "listitem", title: it.name } }, h("span", { class: "thumb", text: it.is_dir || it.is_pak ? icon : "" }), h("span", { class: "name", text: it.name }), h("span", { class: "meta", text: badge }))
            : h("button", { class: `paneb-row${cls}`, text: `${icon}${it.name}${badge === "" ? "" : `   ${badge}`}`, attrs: { type: "button", role: "listitem" } });
          if (tiles[side] && !ghost && (it.kind === "texture" || it.kind === "model") && !it.is_dir) watch(row, row.firstElementChild as HTMLElement, full, st.dir, it.kind === "model");
          row.dataset.path = full;
          if (full === st.chosen) row.classList.add("selected");
          if (ghost) row.setAttribute("aria-disabled", "true");
          else {
            const peer = other(side);
            entryMenu(ui, row, full, it.is_dir || it.is_pak, () => row.click(), {
              bookmark: false,
              compare: false,
              saveAs: it.is_pak ? undefined : () => void saveRaw(ui, full, api),
              extras: peer ? [[ui.tr("ctxOtherClient"), () => void peer.goto(full, false).catch(() => showNotice(ui.notice, ui.tr("paneBNotFound"), ui.tr("close")))]] : [],
            });
            row.addEventListener("click", () => void (it.is_dir || it.is_pak ? goDir(full, true) : choose(full, true)).catch(fail));
            // A double click (or Enter on a file) switches to the file itself.
            if (!it.is_dir && !it.is_pak) row.addEventListener("dblclick", () => setView("file"));
          }
          return row;
      };
      list.classList.toggle("ctiles", tiles[side]);
      list.replaceChildren();
      if (shown.length === 0) list.append(h("div", { class: "muted", text: ui.tr("paneBEmpty") }));
      else pageRows(list, shown, PAGE_SIZE, build, (n) => tf(ui.lang, "moreRows", { n }));
    };
    redraw[side] = draw;
    const showDir = async (path: string): Promise<void> => {
      if (!api) return;
      const request = ++navigationSeq;
      const root = st.root;
      previewSeq++;
      searchSeq++;
      if (searching) {
        searching = false;
        results.hidden = true;
      }
      const items = await api.listDir(path);
      if (request !== navigationSeq || root !== st.root) return;
      lists[side] = items;
      st.dir = path;
      rememberState();
      syncUp();
      here.textContent = label();
      draw();
      void refreshMarks();
    };
    const goDir = async (path: string, propagate: boolean): Promise<void> => {
      const root = st.root;
      await showDir(path);
      if (root !== st.root || st.dir !== path) return;
      if (propagate && sync) void other(side)?.openDir(path).catch(() => undefined);
    };
    const markChosen = (): void => {
      for (const r of list.querySelectorAll<HTMLElement>("[data-path]")) {
        const on = r.dataset.path === st.chosen;
        r.classList.toggle("selected", on);
        if (on) r.scrollIntoView?.({ block: "nearest" });
      }
    };
    const choose = async (path: string, propagate: boolean): Promise<void> => {
      const request = ++previewSeq;
      const root = st.root;
      st.chosen = path;
      rememberState();
      markChosen();
      syncUp();
      peek.replaceChildren(h("div", { class: "muted", text: baseName(path) }));
      if (propagate && sync) void other(side)?.goto(path, false).catch(() => undefined);
      await peekFile(ui, api, path, peek, () => request === previewSeq && root === st.root && st.chosen === path);
    };
    const goto = async (path: string, propagate: boolean): Promise<void> => {
      const root = st.root;
      const parent = parentOf(path);
      await showDir(parent);
      if (root !== st.root || st.dir !== parent) return;
      await choose(path, propagate);
    };
    // Up from the file view goes to the hierarchy with the file marked; from a folder it marks the folder just left.
    up.addEventListener("click", () => {
      const left = views[side] === "file" && st.chosen !== "" ? st.chosen : st.dir;
      const target = views[side] === "file" && st.chosen !== "" ? st.dir : parentOf(st.dir);
      st.chosen = left;
      setView("tree");
      void goDir(target, true).then(markChosen, fail);
    });
    here.textContent = label();
    syncUp();

    const openRoot = (): void => {
      const p = input.value.trim();
      if (p === "" || !api || opening) return;
      opening = true;
      input.disabled = true;
      open.disabled = true;
      const request = ++rootSeq;
      navigationSeq++;
      searchSeq++;
      previewSeq++;
      markSeq++;
      void api.openPath(p)
        .then((r) => {
          if (request !== rootSeq) return;
          Object.assign(st, { root: r, dir: "", chosen: "" });
          reopen[side] = false;
          rememberState();
          peek.replaceChildren();
          q.value = "";
          stopSearch();
          return showDir("");
        })
        .catch((error: unknown) => {
          if (request === rootSeq) fail(error);
        })
        .finally(() => {
          if (request === rootSeq) {
            opening = false;
            input.disabled = false;
            open.disabled = false;
          }
        });
    };
    const open = h("button", { class: "btn", text: ui.tr("paneBOpen"), attrs: { type: "button" } });
    open.addEventListener("click", openRoot);
    input.addEventListener("keydown", (e) => e.key === "Enter" && openRoot());
    if (st.root !== "") input.value = st.root;
    const pathRow = h("div", { class: "tool-row clients-path" }, withBrowse(input, "either", ui.dialogs, (k) => ui.tr(k)), open);
    pathRow.hidden = st.root !== "";
    const change = h("button", { class: "btn icon", text: "\u270E", attrs: { type: "button", title: ui.tr("clientsChange"), "aria-label": ui.tr("clientsChange") } });
    change.addEventListener("click", () => (pathRow.hidden = !pathRow.hidden));
    const pick = h("select", { attrs: { "aria-label": ui.tr("clientsFilter"), title: ui.tr("clientsFilter") } }, ...(["all", "differs", "here", "other", "same"] as Filter[]).map((f) => h("option", { text: ui.tr(FILTER_KEYS[f]), attrs: { value: f } }))) as HTMLSelectElement;
    pick.value = filters[side];
    pick.addEventListener("change", () => {
      filters[side] = pick.value as Filter;
      rememberState();
      draw();
    });
    const tilesBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
    tilesBox.checked = tiles[side];
    tilesBox.addEventListener("change", () => {
      tiles[side] = tilesBox.checked;
      keep(`clients.tiles.${side}`, tilesBox.checked);
      redraw[side]();
    });

    // Mini tabs: the hierarchy (with the chosen file marked) or the file itself.
    const tabTree = h("button", { class: "btn seg", text: ui.tr("clientsTabTree"), attrs: { type: "button", role: "tab" } });
    const tabFile = h("button", { class: "btn seg", text: ui.tr("clientsTabFile"), attrs: { type: "button", role: "tab" } });
    const setView = (v: "tree" | "file"): void => {
      views[side] = v;
      rememberState();
      tabTree.classList.toggle("on", v === "tree");
      tabFile.classList.toggle("on", v === "file");
      tabTree.setAttribute("aria-selected", String(v === "tree"));
      tabFile.setAttribute("aria-selected", String(v === "file"));
      body.replaceChildren(v === "tree" ? (searching ? results : list) : peek);
      if (v === "tree") markChosen();
      syncUp();
    };
    tabTree.addEventListener("click", () => setView("tree"));
    tabFile.addEventListener("click", () => setView("file"));

    // The search of this client only (as on the Overview tab), optionally within the shown folder.
    let searching = false;
    const q = h("input", { class: "search", attrs: { type: "search", placeholder: ui.tr("clientsSearchOne"), "aria-label": ui.tr("clientsSearchOne") } }) as HTMLInputElement;
    const here2 = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
    const stopSearch = (): void => {
      searchSeq++;
      searching = false;
      results.hidden = true;
      setView(views[side]);
    };
    const runSearch = (limit = 300): void => {
      const text = q.value.trim();
      if (text === "") return stopSearch();
      if (!api) return;
      const request = ++searchSeq;
      const root = st.root;
      const scope = here2.checked && st.dir !== "" ? st.dir : undefined;
      api.search(text, scope, limit).then((hits) => {
        if (request !== searchSeq || root !== st.root || text !== q.value.trim() || (scope !== undefined && scope !== st.dir)) return;
        searching = true;
        const close = h("button", { class: "btn icon", text: "\u2715", attrs: { type: "button", title: ui.tr("clientsCloseSearch"), "aria-label": ui.tr("clientsCloseSearch") } });
        close.addEventListener("click", () => {
          q.value = "";
          stopSearch();
        });
        const deeper = hits.length >= limit && limit < 20_000 ? [h("button", { class: "btn", text: tf(ui.lang, "clientsSearchMore", { n: Math.min(limit * 4, 20_000) }), attrs: { type: "button" } })] : [];
        deeper[0]?.addEventListener("click", () => runSearch(Math.min(limit * 4, 20_000)));
        results.hidden = false;
        results.replaceChildren(
          h("div", { class: "tool-row" }, h("strong", { text: tf(ui.lang, "clientsResults", { n: hits.length }) }), close),
          ...deeper,
          paged(hits, PAGE_SIZE, (p) => {
            const dir = p.endsWith("/");
            const row = h("button", { class: "paneb-row", text: `${dir ? "\uD83D\uDCC1 " : ""}${p}`, attrs: { type: "button" } });
            row.addEventListener("click", () => {
              const target = dir ? p.slice(0, -1) : p;
              q.value = "";
              stopSearch();
              void (dir ? goDir(target, true) : goto(target, true)).catch(fail);
            });
            return row;
          }, (n) => tf(ui.lang, "moreRows", { n })),
        );
        setView("tree");
      }, (error) => {
        if (request === searchSeq) fail(error);
      });
    };
    q.addEventListener("keydown", (e) => e.key === "Enter" && runSearch());

    const head = h("div", { class: "col-head" }, title, change, h("span", { class: "clients-where mono muted" }, here));
    const bar2 = h("div", { class: "tool-row col-bar" }, tabTree, tabFile, up, pick, h("label", {}, tilesBox, ui.tr("viewThumbs")));
    const bar3 = h("div", { class: "tool-row col-bar" }, q, h("label", {}, here2, ui.tr("clientsScopeHere")));
    setView(views[side]);
    const parts: HTMLElement[] = [head, pathRow, bar2, bar3, body];
    if (st.root !== "" && api) {
      // Restore the saved client before allowing another open; stale restores must not win a race.
      const root = st.root;
      const dir = st.dir;
      const chosen = st.chosen;
      const request = ++rootSeq;
      const shouldReopen = reopen[side];
      reopen[side] = false;
      if (shouldReopen) {
        opening = true;
        input.disabled = true;
        open.disabled = true;
      }
      const ready = shouldReopen ? api.openPath(root).then(() => undefined) : Promise.resolve();
      void ready
        .then(() => {
          if (request !== rootSeq || st.root !== root) return;
          return showDir(dir).then(() => {
            if (request !== rootSeq || st.root !== root) return;
            return chosen !== "" ? choose(chosen, false) : undefined;
          });
        })
        .catch(() => {
          if (request !== rootSeq) return;
          return showDir("").catch(() => {
            if (request !== rootSeq) return;
            Object.assign(st, { root: "", dir: "", chosen: "" });
            input.value = "";
            pathRow.hidden = false;
            here.textContent = label();
          });
        })
        .finally(() => {
          if (request === rootSeq && shouldReopen) {
            opening = false;
            input.disabled = false;
            open.disabled = false;
          }
        });
    }
    return { el: h("section", { class: "clients-col" }, ...parts), goto, openDir: showDir, api: () => api, root: () => st.root };
  };

  const colA = column("a", apiA);
  const colB = column("b", apiB);
  const syncBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  syncBox.checked = sync;
  syncBox.addEventListener("change", () => {
    sync = syncBox.checked;
    keep("clients.follow", sync);
  });
  const markBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  markBox.checked = marking;
  markBox.addEventListener("change", () => {
    marking = markBox.checked;
    keep("clients.marks", marking);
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
    const [rootA, rootB] = [where.a.root, where.b.root];
    if (pa === "") return showNotice(ui.notice, ui.tr("paneBNoA"), ui.tr("close"));
    if (pb === "" || !apiB) return showNotice(ui.notice, ui.tr("paneBNoB"), ui.tr("close"));
    load(apiA, pa).then((side) => {
      if (where.a.root !== rootA || where.b.root !== rootB || where.a.chosen !== pa || where.b.chosen !== pb) return;
      const m: Marked = { name: baseName(pa), source: rootA, side, path: pa, api: apiA };
      markForCompare(m);
      return showCompare(ui, m, pb, { api: apiB, label: rootB, side: TAB_SIDES[1] });
    }, fail);
  });
  const tools = clientTools(ui, apiA, {
    dir: () => (where.a.root !== "" && where.b.root !== "" && where.a.dir === where.b.dir ? where.a.dir : ""),
    marks: () => marks,
    goBoth: (path, isFile) => {
      for (const c of [colA, colB]) void (isFile ? c.goto(path, false) : c.openDir(path)).catch(() => undefined);
    },
  });
  // A menu is a button that opens a small list; it closes after a choice or a click elsewhere.
  const menu = (label: string, ...items: HTMLElement[]): HTMLElement => {
    const d = h("details", { class: "menu" }, h("summary", { class: "btn", text: `${label} \u25BE` }), h("div", { class: "menu-pop" }, ...items));
    d.addEventListener("click", (e) => e.target instanceof HTMLButtonElement && d.removeAttribute("open"));
    return d;
  };
  const bar = h(
    "div",
    { class: "tool-row clients-bar" },
    cmp,
    menu(ui.tr("clientsActions"), same("a"), same("b"), ...tools.buttons),
    menu(ui.tr("clientsOptions"), h("label", {}, syncBox, ui.tr("clientsSync")), h("label", {}, markBox, ui.tr("clientsMark"))),
    stats,
  );
  let closeMenus = menuCloseListeners.get(ui.host);
  if (!closeMenus) {
    closeMenus = (event: MouseEvent): void => {
      const currentBar = ui.host.querySelector(".clients-bar");
      if (!currentBar) return;
      for (const d of currentBar.querySelectorAll("details[open]")) {
        if (!d.contains(event.target as Node)) d.removeAttribute("open");
      }
    };
    menuCloseListeners.set(ui.host, closeMenus);
    ui.host.addEventListener("click", closeMenus);
  }
  return h("div", { class: "clients", attrs: { hidden: "" } }, bar, tools.panel, h("div", { class: "clients-cols" }, colA.el, colB.el));
}
