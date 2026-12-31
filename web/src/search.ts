import { refreshContext } from "./contextbtns";
import { highlight, rememberSearch } from "./search-history";
import { toAppError } from "./api";
import { h } from "./dom";
import { formatBytes } from "./format";
import { gameStatusKey, tf, type Key } from "./i18n";
import { PAGE_SIZE, paged } from "./paging";
import { baseName, isJunkPath } from "./paths";
import pkg from "../package.json";
import type { Ui } from "./ctx";
import { save, saved } from "./state";

/** The most name matches asked for; they are shown 200 to a page. */
const SEARCH_LIMIT = 5000;
const KIND_LIMIT = 200_000;
/** Files shown per page in a result list. */
const HITS_PAGE = 200;
export const KIND_KEYS: Record<string, Key | undefined> = {
  text: "kindText",
  texture: "kindTexture",
  model: "kindModel",
  animation: "kindAnimation",
  audio: "kindAudio",
  video: "kindVideo",
  database: "kindDatabase",
};

/** Looks into files whose real kind the name cannot tell (a `.bin` is a texture or a model). */
export async function learnKinds(ui: Ui, paths: string[]): Promise<void> {
  if (!ui.api) return;
  const todo = paths.filter((p) => p.toLowerCase().endsWith(".bin") || !p.includes("."));
  for (let i = 0; i < todo.length; i += 400) {
    for (const [p, k] of await ui.api.fileKinds(todo.slice(i, i + 400))) ui.kinds.set(p, k);
  }
  for (const p of paths) if (!ui.kinds.has(p)) ui.kinds.set(p, "other");
}

/** Runs (or clears) the search for `query`. The caller debounces. */
export async function runSearch(ui: Ui, query: string): Promise<void> {
  if (!ui.api) return;
  const q = query.trim();
  const seq = ++ui.searchSeq;
  ui.query = q;
  if (q !== "" && ui.kindView !== null) {
    ui.kindView = null;
    ui.renderStats();
  }
  if (q === "" && ui.kindView !== null) return;
  ui.tree.hidden = q !== "";
  ui.results.hidden = q === "";
  if (q === "") return;
  ui.clearError();
  ui.results.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
  try {
    let hits = await ui.api.search(q, ui.searchScope(), SEARCH_LIMIT);
    if (seq !== ui.searchSeq) return;
    if (ui.hideJunk) hits = hits.filter((p) => !isJunkPath(p));
    const dirs = ui.show === "all" ? hits.filter(isDirHit) : [];
    hits = hits.filter((p) => !isDirHit(p));
    if (ui.results.hidden) return;
    if (ui.show !== "all" || ui.sort === "kind") {
      await learnKinds(ui, hits.filter((p) => !ui.kinds.has(p)));
      if (seq !== ui.searchSeq || ui.results.hidden) return;
    }
    if (ui.show !== "all") hits = hits.filter((p) => ui.kinds.get(p) === ui.show);
    if (ui.sort === "kind") {
      hits = [...hits].sort(
        (a, b) => (ui.kinds.get(a) ?? "").localeCompare(ui.kinds.get(b) ?? "") || a.localeCompare(b),
      );
    }
    if (hits.length > 0) rememberSearch(q);
    showHits(ui, [...dirs, ...hits], SEARCH_LIMIT, "resultsLimit", q);
    if (ui.inTexts) await showTextHits(ui, q);
  } catch (e) {
    if (seq !== ui.searchSeq) return;
    ui.results.replaceChildren();
    ui.showError(toAppError(e));
  }
}

/** A search hit that ends with a slash is a folder or a pack, not a file. */
export const isDirHit = (p: string): boolean => p.endsWith("/");

/** Lists file paths as buttons in the results pane, one page at a time. */
function showHits(ui: Ui, hits: string[], limit: number, limitKey: Key, q = ""): void {
  ui.results.replaceChildren();
  if (hits.length === 0) ui.results.append(h("p", { class: "muted", text: ui.tr("noResults") }));
  if (hits.length > 0) {
    ui.results.append(h("p", { class: "muted", text: tf(ui.lang, "foundCount", { count: hits.length }) }));
  }
  if (hits.length >= limit) {
    ui.results.append(h("p", { class: "muted", text: tf(ui.lang, limitKey, { count: limit }) }));
  }
  const pages = Math.max(1, Math.ceil(hits.length / HITS_PAGE));
  let page = 0;
  const list = h("div", { class: "hit-list" });
  const info = h("span", { class: "muted" });
  const prev = h("button", { attrs: { type: "button" }, text: ui.tr("locPrev") });
  const next = h("button", { attrs: { type: "button" }, text: ui.tr("locNext") });
  const bar = h("div", { class: "toolbar" }, prev, next, info);
  const render = (): void => {
    list.replaceChildren();
    const from = page * HITS_PAGE;
    for (const path of hits.slice(from, from + HITS_PAGE)) {
      const dir = isDirHit(path);
      const clean = dir ? path.slice(0, -1) : path;
      const btn = h(
        "button",
        { class: dir ? "node dir" : "node file", attrs: { type: "button", title: clean } },
        h("span", { class: "name" }, ...highlight(baseName(clean), q)),
        h("span", { class: "meta", text: clean.slice(0, Math.max(0, clean.length - baseName(clean).length - 1)) }),
      );
      btn.addEventListener("click", () => {
        ui.results.querySelector(".node.selected")?.classList.remove("selected");
        btn.classList.add("selected");
        if (dir) void ui.showFolder(clean);
        else void ui.select(path);
      });
      list.append(btn);
    }
    info.textContent = tf(ui.lang, "pageOf", {
      from: hits.length === 0 ? 0 : from + 1,
      to: Math.min(hits.length, from + HITS_PAGE),
      total: hits.length,
      page: page + 1,
      pages,
    });
    prev.disabled = page === 0;
    next.disabled = page + 1 >= pages;
    ui.results.scrollTop = 0;
  };
  prev.addEventListener("click", () => {
    page = Math.max(0, page - 1);
    render();
  });
  next.addEventListener("click", () => {
    page = Math.min(pages - 1, page + 1);
    render();
  });
  if (pages > 1) ui.results.append(bar);
  ui.results.append(list);
  render();
}

/** Fewest characters of a query that is searched inside texts (a letter or two matches almost everything). */
const TEXT_MIN_CHARS = 3;
/** Hits asked for at first, and the most the "search deeper" button asks for. */
const TEXT_START = 300;
const TEXT_MAX = 20_000;

/** Appends the matches found inside texts below the name matches. */
async function showTextHits(ui: Ui, q: string, limit = TEXT_START, section?: HTMLElement): Promise<void> {
  if (!ui.api) return;
  const box = section ?? h("div", { class: "text-hits" });
  if (!section) ui.results.append(box);
  if ([...q].length < TEXT_MIN_CHARS) {
    box.replaceChildren(h("h3", { class: "group", text: ui.tr("textHitsTitle") }), h("p", { class: "muted", text: tf(ui.lang, "textHitsShort", { min: TEXT_MIN_CHARS }) }));
    return;
  }
  box.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
  let hits = await ui.api.searchText(q, ui.searchScope(), limit);
  if (ui.hideJunk) hits = hits.filter((hit) => !isJunkPath(hit.path));
  if (ui.results.hidden || ui.query !== q) return;
  const parts: HTMLElement[] = [h("h3", { class: "group", text: ui.tr("textHitsTitle") }), h("p", { class: "muted", text: ui.tr("textHitsNote") })];
  if (hits.length === 0) parts.push(h("p", { class: "muted", text: ui.tr("noResults") }));
  else parts.push(h("p", { class: "muted", text: tf(ui.lang, "foundCount", { count: hits.length }) }));
  if (hits.length >= limit && limit < TEXT_MAX) {
    const next = Math.min(limit * 4, TEXT_MAX);
    const deeper = h("button", { class: "btn", text: tf(ui.lang, "textHitsDeeper", { count: limit, next }), attrs: { type: "button" } });
    deeper.addEventListener("click", () => void showTextHits(ui, q, next, box).catch((e) => ui.showError(toAppError(e))));
    parts.push(deeper);
  } else if (hits.length >= limit) {
    parts.push(h("p", { class: "muted", text: tf(ui.lang, "textHitsLimit", { count: limit }) }));
  }
  const row = (hit: (typeof hits)[number]): HTMLElement => {
    const btn = h(
      "button",
      { class: "node file", attrs: { type: "button", title: hit.path } },
      h("span", { class: "name", text: baseName(hit.path) }),
      h("span", { class: "meta", text: hit.path }),
      h("span", { class: "snippet", text: hit.snippet }),
    );
    btn.addEventListener("click", () => {
      ui.results.querySelector(".node.selected")?.classList.remove("selected");
      btn.classList.add("selected");
      void ui.select(hit.path, undefined, hit.id ?? undefined);
    });
    return btn;
  };
  box.replaceChildren(...parts, paged(hits, PAGE_SIZE, row, (n) => tf(ui.lang, "moreRows", { n })));
}

/** Shows every file of one kind from the whole data; the same kind again goes back to the tree. */
export async function toggleKind(ui: Ui, kind: string): Promise<void> {
  if (!ui.api) return;
  if (ui.kindView === kind) {
    ui.kindView = null;
    ui.renderStats();
    ui.results.hidden = true;
    ui.tree.hidden = ui.query !== "" ? true : false;
    if (ui.query !== "") void runSearch(ui, ui.query);
    return;
  }
  ui.kindView = kind;
  ui.query = "";
  for (const el of ui.host.querySelectorAll<HTMLInputElement>(".search")) el.value = "";
  ui.renderStats();
  ui.clearError();
  ui.tree.hidden = true;
  ui.results.hidden = false;
  ui.results.replaceChildren(h("p", { class: "muted", text: ui.tr("loading") }));
  try {
    let hits = await ui.api.findKind(kind);
    if (ui.hideJunk) hits = hits.filter((p) => !isJunkPath(p));
    if (ui.kindView !== kind) return;
    showHits(ui, hits, KIND_LIMIT, "kindListLimit");
  } catch (e) {
    ui.results.replaceChildren();
    ui.showError(toAppError(e));
  }
}

/** Reads the game version and the census in the background, updating the status bar. */
export async function loadCensus(ui: Ui): Promise<void> {
  if (!ui.api) return;
  void refreshContext(ui);
  const gen = ui.sessionGen;
  ui.census = null;
  ui.gameVer = null;
  ui.kindView = null;
  ui.renderStats();
  try {
    const v = await ui.api.gameVersion();
    if (gen !== ui.sessionGen) return;
    ui.gameVer = v;
  } catch {
    if (gen !== ui.sessionGen) return;
    ui.gameVer = null;
  }
  ui.renderStats();
  try {
    const c = await ui.api.census();
    if (gen !== ui.sessionGen) return;
    ui.census = c;
  } catch {
    if (gen !== ui.sessionGen) return;
    ui.census = null;
  }
  ui.renderStats();
}

/** The bottom bar: build, totals and per-type counters that open the list of such files. */
export function renderStats(ui: Ui): void {
  const nf = new Intl.NumberFormat(ui.lang);
  const bar = ui.stats;
  const folded = saved("statsFolded") === "1";
  const fold = h("button", {
    class: "chip fold",
    text: folded ? "▴" : "▾",
    attrs: { type: "button", title: ui.tr(folded ? "statusUnfold" : "statusFold"), "aria-expanded": String(!folded), "aria-label": ui.tr(folded ? "statusUnfold" : "statusFold") },
  });
  fold.addEventListener("click", () => {
    save("statsFolded", folded ? "0" : "1");
    ui.renderStats();
  });
  bar.replaceChildren(fold, h("span", { class: "stat", text: tf(ui.lang, "statusVersion", { version: pkg.version }) }));
  if (folded || !ui.api || !ui.rootLabel) return;
  bar.append(
    h("span", {
      class: "stat",
      text: ui.gameVer
        ? tf(ui.lang, gameStatusKey(ui.gameVer), {
            version: ui.gameVer.version,
            revision: ui.gameVer.revision,
            date: ui.gameVer.date,
          })
        : ui.tr("statusGameUnknown"),
      attrs: ui.gameVer ? { title: ui.gameVer.head } : {},
    }),
  );
  const c = ui.census;
  if (!c) {
    bar.append(h("span", { class: "stat muted", text: ui.tr("statusCounting") }));
    return;
  }
  bar.append(
    h("span", {
      class: "stat",
      text: tf(ui.lang, "statusTotals", {
        files: nf.format(c.files),
        paks: nf.format(c.paks),
        size: formatBytes(c.bytes, ui.lang),
      }),
    }),
  );
  const chips = h("span", { class: "chips", attrs: { role: "group", "aria-label": ui.tr("statusKindHint") } });
  for (const k of c.kinds) {
    const key = k.kind === "other" ? "kindOther" : KIND_KEYS[k.kind];
    const chip = h("button", {
      class: `chip${ui.kindView === k.kind ? " active" : ""}`,
      text: `${key ? ui.tr(key) : k.kind}: ${nf.format(k.count)}`,
      attrs: {
        type: "button",
        "aria-pressed": String(ui.kindView === k.kind),
        title: `${formatBytes(k.bytes, ui.lang)}${k.kind === "other" ? `. ${ui.tr("kindOtherTip")}` : ""}`,
      },
    });
    chip.addEventListener("click", () => void toggleKind(ui, k.kind));
    chips.append(chip);
  }
  bar.append(chips);
}
