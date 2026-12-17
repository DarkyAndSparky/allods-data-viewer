import { toAppError, type Kind } from "./api";
import { h } from "./dom";
import { formatBytes } from "./format";
import { tf, type Key } from "./i18n";
import { isJunkName, joinPath } from "./paths";
import { ModelSnapshot } from "./thumbs";
import { filterItems, sortItems, withKinds } from "./view";
import type { Ui } from "./ctx";
import { iconBtn, panelState, setPanels, syncPanels } from "./layout";
import { KIND_KEYS } from "./search";
import { save } from "./state";

/** Clickable path: the data root and every folder of `path` (`withLast` includes the last part). */
export function crumbs(ui: Ui, path: string, withLast: boolean): HTMLElement {
  const nav = h("nav", { class: "crumbs", attrs: { "aria-label": ui.tr("crumbsLabel") } }, navCluster(ui, path, withLast));
  const parts = path === "" ? [] : path.split("/");
  const shown = withLast ? parts.length : Math.max(parts.length - 1, 0);
  const add = (text: string, target: string, current: boolean): void => {
    const b = h("button", { class: "crumb", text, attrs: { type: "button", title: target || text } });
    if (current) b.setAttribute("aria-current", "page");
    b.addEventListener("click", () => void ui.showFolder(target));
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
    b.addEventListener("click", () => {
      ui.folderPos += delta;
      void showFolder(ui, target ?? "", false);
    });
    box.append(b);
  };
  step(-1, "←", ui.tr("folderBack"), "back");
  step(1, "→", ui.tr("folderForward"), "forward");
  const up = iconBtn("↑", ui.tr("folderUp"), "up");
  const parent = path.split("/").slice(0, -1).join("/");
  if (path === "") up.disabled = true;
  up.addEventListener("click", () => void showFolder(ui, parent));
  box.append(up, h("span", { class: "navsep" }));
  const toggle = (glyph: string, act: string, apply: () => void): void => {
    const b = iconBtn(glyph, "", act);
    b.addEventListener("click", apply);
    box.append(b);
  };
  toggle("◧", "side", () => setPanels(ui.host, (k) => ui.tr(k), { side: !panelState().side }));
  if (!folderView) toggle("◨", "info", () => setPanels(ui.host, (k) => ui.tr(k), { info: !panelState().info }));
  toggle("⛶", "focus", () => {
    const both = panelState().side && panelState().info;
    setPanels(ui.host, (k) => ui.tr(k), { side: !both, info: !both });
  });
  queueMicrotask(() => syncPanels(ui.host, (k) => ui.tr(k)));
  return box;
}

/** Explorer-like view of one folder in the main area: crumbs, "up" and the folder's contents. */
export async function showFolder(ui: Ui, path: string, record = true): Promise<void> {
  if (!ui.api) return;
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
    const tiles = ui.folderMode === "thumbs";
    const pending: (() => void)[] = [];
    const list = h("ul", { class: tiles ? "folder-grid" : "folder-list" });
    if (items.length === 0) list.append(h("li", { class: "muted", text: ui.tr("emptyFolder") }));
    for (const item of items) {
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
        tile.addEventListener("click", () => void (item.is_dir ? showFolder(ui, full) : ui.select(full)));
        list.append(h("li", {}, tile));
        if (!item.is_dir && (item.kind === "texture" || item.kind === "model")) {
          box.append(h("span", { class: "spinner small", attrs: { role: "status" } }));
          pending.push(() => watchTile(ui, tile, box, full, item.kind, path));
        }
        continue;
      }
      const b = h(
        "button",
        { class: `node ${item.is_dir ? "dir" : "file"}`, attrs: { type: "button", title: item.name } },
        h("span", { class: "twisty", text: item.is_dir ? "▸" : "·" }),
        h("span", { class: "name", text: item.name }),
        h("span", { class: "meta", text: meta }),
      );
      b.addEventListener("click", () => void (item.is_dir ? showFolder(ui, full) : ui.select(full)));
      list.append(h("li", {}, b));
    }
    ui.view.replaceChildren(h("div", { class: "view-body" }, crumbs(ui, path, true), head, list));
    for (const watch of pending) watch();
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
  if (kind === "texture") return ui.blobUrl(await ui.api.image(full), "image/png");
  if (kind === "model") {
    ui.snapshot ??= new ModelSnapshot();
    const blob = await ui.snapshot.render(await ui.api.mesh(full));
    if (!blob) return null;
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
