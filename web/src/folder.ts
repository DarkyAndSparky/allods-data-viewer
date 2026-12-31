import { copyText } from "./shortcuts";
import { showNotice } from "./notice";
import { rememberFolder } from "./relang";
import { batchExportButton } from "./batch-export";
import { exportFolderButton } from "./saveas";
import { saveRaw } from "./saveas";
import { bookmarkLabel, bookmarks, entryMenu, goBookmark, isBookmarked, toggleBookmark } from "./bookmarks";
import { toAppError, type Item, type Kind } from "./api";
import { h } from "./dom";
import { formatBytes } from "./format";
import { tf, type Key } from "./i18n";
import { isJunkName, joinPath } from "./paths";
import { PAGE_SIZE, pageRows } from "./paging";
import { cachedThumb, rememberThumb } from "./thumbcache";
import { ModelSnapshot } from "./thumbs";
import { filterItems, sortItems, withKinds } from "./view";
import type { Ui } from "./ctx";
import { copyPath } from "./shortcuts";
import { iconBtn, panelState, setPanelKind, setPanels, syncPanels } from "./layout";
import { KIND_KEYS } from "./search";
import { save } from "./state";
import { disposePreviewResources } from "./previews/lifecycle";

/** Clickable path: the data root and every folder of `path` (`withLast` includes the last part). */
export function crumbs(ui: Ui, path: string, withLast: boolean): HTMLElement {
  const nav = h("nav", { class: "crumbs", attrs: { "aria-label": ui.tr("crumbsLabel") } }, navCluster(ui, path, withLast));
  const parts = path === "" ? [] : path.split("/");
  const shown = withLast ? parts.length : Math.max(parts.length - 1, 0);
  const add = (text: string, target: string, current: boolean): void => {
    const b = h("button", { class: "crumb", text, attrs: { type: "button", title: target || text } });
    if (current) b.setAttribute("aria-current", "page");
    b.addEventListener("click", (e) => {
      if (!e.shiftKey) return void ui.showFolder(target);
      void copyText(target === "" ? "/" : target).then((ok) => showNotice(ui.notice, ui.tr(ok ? "copied" : "copyFailed"), ui.tr("close")));
    });
    nav.append(b);
  };
  add(ui.tr("crumbRoot"), "", shown === 0 && path === "");
  for (let i = 0; i < shown; i++) {
    nav.append(h("span", { class: "sep", text: "/" }));
    add(parts[i] ?? "", parts.slice(0, i + 1).join("/"), withLast && i === shown - 1);
  }
  return nav;
}

/**
 * The start of the path row: back, forward, up (like Explorer), then the panel toggles — file
 * tree, object info (file view only) and focus (hides both).
 */
function navCluster(ui: Ui, path: string, folderView: boolean): HTMLElement {
  const box = h("span", { class: "navcluster" });
  const step = (delta: number, glyph: string, label: string, act: string): void => {
    const target = ui.folderHistory[ui.folderPos + delta];
    const b = iconBtn(glyph, label, act);
    if (target === undefined) b.disabled = true;
    b.addEventListener("click", () => goHistory(ui, delta));
    box.append(b);
  };
  step(-1, "←", ui.tr("folderBack"), "back");
  step(1, "→", ui.tr("folderForward"), "forward");
  const up = iconBtn("↑", ui.tr("folderUp"), "up");
  if (path === "") up.disabled = true;
  up.addEventListener("click", () => goUp(ui, path));
  const copy = iconBtn("⧉", ui.tr("copyPath"), "copy");
  copy.addEventListener("click", () => void copyPath(ui, path));
  const star = iconBtn(isBookmarked(path) ? "★" : "☆", ui.tr("bookmarkToggle"), "bookmark");
  star.addEventListener("click", () => {
    star.textContent = toggleBookmark(path, folderView) ? "★" : "☆";
  });
  const marks = bookmarks();
  const jump = h("select", { class: "bookmarks", attrs: { "aria-label": ui.tr("bookmarksLabel"), title: ui.tr("bookmarksLabel") } });
  jump.append(h("option", { text: `${ui.tr("bookmarksLabel")} (${marks.length})`, attrs: { value: "" } }));
  marks.forEach((m, i) => jump.append(h("option", { text: bookmarkLabel(m), attrs: { value: String(i), title: m.note ?? "" } })));
  jump.addEventListener("change", () => {
    const m = marks[Number(jump.value)];
    if (m) goBookmark(ui, m, showFolder);
  });
  box.append(up, copy, star, jump, h("span", { class: "navsep" }));
  const toggle = (glyph: string, act: string, apply: () => void): void => {
    const b = iconBtn(glyph, "", act);
    b.addEventListener("click", apply);
    box.append(b);
  };
  toggle("◧", "side", () => setPanels(ui.host, (k) => ui.tr(k), { side: !panelState().side }));
  if (!folderView) toggle("◨", "info", () => setPanels(ui.host, (k) => ui.tr(k), { info: !panelState().info }));
  if (!folderView) toggle("▣", "zen", () => setPanels(ui.host, (k) => ui.tr(k), { zen: !panelState().zen }));
  toggle("▔", "header", () => setPanels(ui.host, (k) => ui.tr(k), { header: !panelState().header }));
  toggle("⛶", "focus", () => {
    const both = panelState().side && panelState().info;
    setPanels(ui.host, (k) => ui.tr(k), { side: !both, info: !both });
  });
  queueMicrotask(() => syncPanels(ui.host, (k) => ui.tr(k)));
  return box;
}

/** Explorer-like view of one folder in the main area: crumbs, "up" and the folder's contents. */
export async function showFolder(ui: Ui, path: string, record = true, focus = ""): Promise<void> {
  rememberFolder(path);
  if (!ui.api) return;
  setPanelKind("folder");
  save("adv.place", JSON.stringify({ folder: path }));
  if (record && ui.folderHistory[ui.folderPos] !== path) {
    ui.folderHistory = ui.folderHistory.slice(0, ui.folderPos + 1);
    ui.folderHistory.push(path);
    if (ui.folderHistory.length > 100) ui.folderHistory.shift();
    ui.folderPos = ui.folderHistory.length - 1;
  }
  ui.folderView = path;
  ui.selected = "";
  ui.previewSeq++;
  ui.clearError();
  disposePreviewResources(ui.view);
  ui.stopAudio();
  ui.closeViewer();
  ui.revoke();
  ui.setScope(path);
  ui.view.replaceChildren(h("div", { class: "view-body" }, h("p", { class: "muted", text: ui.tr("loading") })));
  try {
    let items = await ui.api.listDir(path);
    if (ui.folderView !== path) return;
    if (ui.hideJunk) items = items.filter((i) => !(i.is_dir && isJunkName(i.name)));
    items = sortItems(filterItems(withKinds(items, ui.kinds, path), ui.show), ui.sort);
    const head = h("div", { class: "toolbar" });
    const mode = (m: "list" | "thumbs", key: Key): void => {
      const b = h("button", {
        class: `chip${ui.folderMode === m ? " active" : ""}`,
        text: ui.tr(key),
        attrs: { type: "button", "aria-pressed": String(ui.folderMode === m) },
      });
      b.addEventListener("click", () => {
        if (ui.folderMode === m) return;
        ui.folderMode = m;
        save("folderMode", m);
        void showFolder(ui, path, false);
      });
      head.append(b);
    };
    mode("list", "viewList");
    mode("thumbs", "viewThumbs");
    head.append(batchExportButton(ui, path, items.filter((i) => !i.is_dir).map((i) => i.name)), exportFolderButton(ui, path, "raw"), exportFolderButton(ui, path, "png"), exportFolderButton(ui, path, "dds"), exportFolderButton(ui, path, "glb"), exportFolderButton(ui, path, "obj"), exportFolderButton(ui, path, "video"), exportFolderButton(ui, path, "avi"));
    const tiles = ui.folderMode === "thumbs";
    const pending: (() => void)[] = [];
    const list = h("ul", { class: tiles ? "folder-grid" : "folder-list" });
    if (items.length === 0) list.append(h("li", { class: "muted", text: ui.tr(ui.show === "all" ? "emptyFolder" : "emptyFiltered") }));
    const build = (item: Item): HTMLElement => {
      const full = joinPath(path, item.name);
      const kindKey = KIND_KEYS[item.kind];
      const meta =
        item.is_pak ? ui.tr("archive")
        : item.is_dir ? (item.files !== null ? tf(ui.lang, "files", { count: item.files }) : "")
        : [kindKey ? ui.tr(kindKey) : "", item.size !== null ? formatBytes(item.size, ui.lang) : ""]
            .filter((x) => x !== "")
            .join(", ");
      if (tiles) {
        const box = h("span", { class: "thumb", text: item.is_dir ? "📁" : "" });
        const tile = h(
          "button",
          { class: `tile ${item.is_dir ? "dir" : "file"}`, attrs: { type: "button", title: item.name } },
          box,
          h("span", { class: "name", text: item.name }),
          h("span", { class: "meta", text: meta }),
        );
        tile.dataset.path = full;
        tile.addEventListener("click", () => void (item.is_dir ? showFolder(ui, full) : ui.select(full)));
        entryMenu(ui, tile, full, item.is_dir, () => tile.click(), { saveAs: item.is_pak ? undefined : () => void saveRaw(ui, full) });
        const li = h("li", {}, tile);
        if (!item.is_dir && (item.kind === "texture" || item.kind === "model")) {
          box.append(h("span", { class: "spinner small", attrs: { role: "status" } }));
          pending.push(() => watchTile(ui, tile, box, full, item.kind, path));
        }
        return li;
      }
      const b = h(
        "button",
        { class: `node ${item.is_dir ? "dir" : "file"}`, attrs: { type: "button", title: item.name } },
        h("span", { class: "twisty", text: item.is_dir ? "▸" : "·" }),
        h("span", { class: "name", text: item.name }),
        h("span", { class: "meta", text: meta }),
      );
      b.dataset.path = full;
      b.addEventListener("click", () => void (item.is_dir ? showFolder(ui, full) : ui.select(full)));
      entryMenu(ui, b, full, item.is_dir, () => b.click(), { saveAs: item.is_pak ? undefined : () => void saveRaw(ui, full) });
      return h("li", {}, b);
    };
    // A folder can hold thousands of entries: they come a page at a time (the thumbnails of a later page start when it is added).
    const flush = (): void => {
      for (const watch of pending.splice(0)) watch();
    };
    pageRows(list, items, PAGE_SIZE, build, (n) => tf(ui.lang, "moreRows", { n }), flush);
    ui.view.replaceChildren(h("div", { class: "view-body" }, crumbs(ui, path, true), head, list));
    flush();
    // Focus the first entry so the arrow keys work, but never take it from a field being typed in.
    const active = document.activeElement;
    const typing = active instanceof HTMLInputElement || active instanceof HTMLSelectElement || active instanceof HTMLTextAreaElement;
    // Coming "up" from a folder or a file puts the focus on the entry just left.
    const left = focus === "" ? undefined : [...ui.view.querySelectorAll<HTMLElement>("[data-path]")].find((e) => e.dataset.path === focus);
    if (left) {
      left.focus({ preventScroll: true });
      left.scrollIntoView?.({ block: "center" });
    } else if (!typing) ui.view.querySelector<HTMLElement>(".node, .tile")?.focus({ preventScroll: true });
  } catch (e) {
    if (ui.folderView === path) {
      ui.view.replaceChildren();
      ui.showError(toAppError(e));
    }
  }
}

/** Frees every blob url and the thumbnail bookkeeping. */
export function revoke(ui: Ui): void {
  ui.thumbObserver?.disconnect();
  ui.thumbObserver = null;
  ui.thumbQueue.clear();
  for (const u of ui.urls) URL.revokeObjectURL(u);
  ui.urls.length = 0;
}

/** Small picture of a texture or a model for the tile view; `null` when there is none. */
export async function thumbnail(ui: Ui, full: string, kind: Kind): Promise<string | null> {
  if (!ui.api) return null;
  const key = `${ui.rootLabel}\u0000${full}`;
  const seen = cachedThumb(key);
  if (seen) return ui.blobUrl(seen.data, seen.mime);
  if (kind === "texture") {
    const png = await ui.api.image(full);
    rememberThumb(key, png, "image/png");
    return ui.blobUrl(png, "image/png");
  }
  if (kind === "model") {
    ui.snapshot ??= new ModelSnapshot();
    const blob = await ui.snapshot.render(await ui.api.mesh(full));
    if (!blob) return null;
    rememberThumb(key, await blob.arrayBuffer(), "image/png");
    const u = URL.createObjectURL(blob);
    ui.urls.push(u);
    return u;
  }
  return null;
}

/** Fills the tile with its picture when the tile scrolls into view. */
function watchTile(ui: Ui, tile: HTMLElement, box: HTMLElement, full: string, kind: Kind, path: string): void {
  ui.thumbObserver ??= new IntersectionObserver(
    (entries) => {
      for (const e of entries) {
        if (!e.isIntersecting) continue;
        ui.thumbObserver?.unobserve(e.target);
        (e.target as HTMLElement & { load?: () => void }).load?.();
      }
    },
    { rootMargin: "200px" },
  );
  (tile as HTMLElement & { load?: () => void }).load = () => {
    void ui.thumbQueue
      .add(async () => {
        if (ui.folderView !== path) return null;
        return thumbnail(ui, full, kind);
      })
      .then((url) => {
        if (ui.folderView !== path) return;
        if (url) box.replaceChildren(h("img", { attrs: { src: url, alt: "", loading: "lazy" } }));
        else box.textContent = ui.tr("thumbNone");
      })
      .catch(() => {
        if (ui.folderView === path) box.textContent = ui.tr("thumbNone");
      });
  };
  ui.thumbObserver.observe(tile);
}

/** Back (-1) or forward (+1) in the folder history. */
function goHistory(ui: Ui, delta: number): void {
  const target = ui.folderHistory[ui.folderPos + delta];
  if (target === undefined) return;
  ui.folderPos += delta;
  void showFolder(ui, target, false);
}

/** One level up from a folder or a file. */
function goUp(ui: Ui, path: string): void {
  if (path === "") return;
  void showFolder(ui, path.split("/").slice(0, -1).join("/"), true, path);
}

/**
 * Keys in the preview pane, like in the file tree: Alt+Left / Alt+Right go back and forward, Alt+Up or
 * Backspace go up; in a folder the arrow keys move between the entries (Right enters a folder, Left goes up).
 */
export function onViewKey(ui: Ui, e: KeyboardEvent): void {
  const t = e.target;
  if (t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement) return;
  const here = ui.folderView ?? (ui.selected || null);
  if (here === null) return;
  if (e.altKey && e.key === "ArrowLeft") return void (e.preventDefault(), goHistory(ui, -1));
  if (e.altKey && e.key === "ArrowRight") return void (e.preventDefault(), goHistory(ui, 1));
  if ((e.altKey && e.key === "ArrowUp") || (e.key === "Backspace" && !e.ctrlKey)) {
    e.preventDefault();
    return goUp(ui, here);
  }
  if (e.ctrlKey || e.altKey || e.metaKey || ui.folderView === null) return;
  const items = [...ui.view.querySelectorAll<HTMLElement>(".view-body .node, .view-body .tile")];
  if (items.length === 0) return;
  const i = t instanceof HTMLElement ? items.indexOf(t) : -1;
  const grid = items[0]?.classList.contains("tile") === true;
  // In the tile grid Up/Down jump to the tile in the same column of the previous or next row.
  const row = (dir: number): HTMLElement | undefined => {
    const from = items[i];
    if (!from) return undefined;
    const rect = from.getBoundingClientRect();
    const rest = dir > 0 ? items.slice(i + 1) : items.slice(0, i).reverse();
    const other = rest.find((n) => Math.abs(n.getBoundingClientRect().top - rect.top) > 4);
    if (!other) return undefined;
    const top = other.getBoundingClientRect().top;
    return rest.filter((n) => Math.abs(n.getBoundingClientRect().top - top) <= 4)
      .reduce((best, n) => (Math.abs(n.getBoundingClientRect().left - rect.left) < Math.abs(best.getBoundingClientRect().left - rect.left) ? n : best));
  };
  let next: HTMLElement | undefined;
  switch (e.key) {
    case "ArrowDown": next = i < 0 ? items[0] : grid ? row(1) : items[i + 1]; break;
    case "ArrowUp": next = i < 0 ? items[0] : grid ? row(-1) : items[i - 1]; break;
    case "ArrowRight": next = grid ? items[i + 1] : items[i]?.classList.contains("dir") ? (items[i]?.click(), undefined) : undefined; break;
    case "ArrowLeft": if (grid) next = items[i - 1]; else goUp(ui, here); break;
    case "Home": next = items[0]; break;
    case "End": next = items[items.length - 1]; break;
    default: return;
  }
  e.preventDefault();
  next?.focus();
}
