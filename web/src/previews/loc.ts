import { toAppError, type Api, type LocFolder, type LocPage } from "../api";
import { save, saved } from "../state";
import { h } from "../dom";
import { tf, type Key, type Lang } from "../i18n";

/** What the `.loc` viewer needs from the application. */
export interface LocUi {
  readonly api: Api | null;
  readonly lang: Lang;
  tr(key: Key): string;
  showError(e: ReturnType<typeof toAppError>): void;
}

/** A paginated, filterable table of a `.loc` file; `focusId` scrolls to one item. */
export function locViewer(ui: LocUi, path: string, count: number, keys: boolean, focusId?: number): HTMLElement {
  const PAGE = 100;
  const box = h("div", { class: "loc" });
  const filter = h("input", { class: "loc-filter", attrs: { type: "search", placeholder: ui.tr("locFilter") } });
  const info = h("span", { class: "muted" });
  const prev = h("button", { attrs: { type: "button" }, text: ui.tr("locPrev") });
  const next = h("button", { attrs: { type: "button" }, text: ui.tr("locNext") });
  const body = h("tbody");
  // Keys are paths ("Characters/Gibberling/..."): they can also be browsed like folders.
  const tableBtn = h("button", { class: "btn", text: ui.tr("locTable"), attrs: { type: "button" } });
  const foldersBtn = h("button", { class: "btn", text: ui.tr("locFolders"), attrs: { type: "button" } });
  const treeBox = h("div", { class: "loc-folders" });
  let folderMode = keys && focusId === undefined && saved("adv.locMode") === "folders";
  let prefix = "";
  const head = h("tr", {}, h("th", { text: ui.tr("locId") }));
  if (keys) head.append(h("th", { text: ui.tr("locKey") }));
  head.append(h("th", { text: ui.tr("locText") }));
  const table = h("table", { class: "loc-table" }, h("thead", {}, head), body);
  let offset = focusId === undefined ? 0 : Math.max(0, focusId - 5);
  let token = 0;
  const load = async (): Promise<void> => {
    const mine = ++token;
    let page: LocPage;
    try {
      page = await ui.api!.locPage(path, filter.value.trim(), offset, PAGE);
    } catch (e) {
      ui.showError(toAppError(e));
      return;
    }
    if (mine !== token) return;
    offset = page.offset;
    body.replaceChildren();
    let focus: HTMLElement | null = null;
    for (const it of page.items) {
      const tr = h("tr", {}, h("td", { text: String(it.id) }));
      if (keys) tr.append(h("td", { text: it.key ?? "" }));
      tr.append(h("td", { class: "loc-text", text: it.text }));
      if (it.id === focusId && !filter.value.trim()) {
        tr.classList.add("focus");
        focus = tr;
      }
      body.append(tr);
    }
    const end = page.offset + page.items.length;
    info.textContent = tf(ui.lang, "locRange", {
      from: page.items.length ? page.offset + 1 : 0,
      to: end,
      matched: page.matched,
      total: page.total,
    });
    prev.disabled = page.offset === 0;
    next.disabled = end >= page.matched;
    (focus as HTMLElement | null)?.scrollIntoView({ block: "center" });
  };
  const showFolder = async (): Promise<void> => {
    const mine = ++token;
    let f: LocFolder;
    try {
      f = await ui.api!.locFolder(path, prefix, filter.value.trim(), PAGE * 5);
    } catch (e) {
      ui.showError(toAppError(e));
      return;
    }
    if (mine !== token) return;
    const crumbs = h("nav", { class: "crumbs" });
    const parts = prefix.split("/").filter((x) => x !== "");
    const go = (n: number): void => {
      prefix = parts.slice(0, n).map((x) => `${x}/`).join("");
      void showFolder();
    };
    crumbs.append(h("button", { class: "crumb", text: ui.tr("locRoot"), attrs: { type: "button" } }));
    crumbs.lastElementChild?.addEventListener("click", () => go(0));
    parts.forEach((part, i) => {
      crumbs.append(h("span", { class: "sep", text: "/" }), h("button", { class: "crumb", text: part, attrs: { type: "button" } }));
      crumbs.lastElementChild?.addEventListener("click", () => go(i + 1));
    });
    const list = h("ul", { class: "folder-list" });
    for (const [name, n] of f.folders) {
      const b = h(
        "button",
        { class: "node dir", attrs: { type: "button", title: name } },
        h("span", { class: "twisty", text: "▸" }),
        h("span", { class: "name", text: name }),
        h("span", { class: "meta", text: String(n) }),
      );
      b.addEventListener("click", () => {
        prefix = `${prefix}${name}/`;
        void showFolder();
      });
      list.append(h("li", {}, b));
    }
    const rows = h("tbody");
    for (const it of f.items) {
      rows.append(
        h(
          "tr",
          {},
          h("td", { text: String(it.id) }),
          h("td", { text: (it.key ?? "").slice(prefix.length) }),
          h("td", { class: "loc-text", text: it.text }),
        ),
      );
    }
    const head2 = h("tr", {}, h("th", { text: ui.tr("locId") }), h("th", { text: ui.tr("locKey") }), h("th", { text: ui.tr("locText") }));
    treeBox.replaceChildren(
      crumbs,
      list,
      ...(f.items.length > 0 ? [h("table", { class: "loc-table" }, h("thead", {}, head2), rows)] : []),
    );
    info.textContent = tf(ui.lang, "locHere", { here: f.here, folders: f.folders.length });
  };
  const apply = (): void => {
    tableBtn.classList.toggle("active", !folderMode);
    foldersBtn.classList.toggle("active", folderMode);
    table.hidden = folderMode;
    treeBox.hidden = !folderMode;
    prev.hidden = next.hidden = folderMode;
    if (folderMode) void showFolder();
    else void load();
  };
  tableBtn.addEventListener("click", () => {
    folderMode = false;
    save("adv.locMode", "table");
    apply();
  });
  foldersBtn.addEventListener("click", () => {
    folderMode = true;
    save("adv.locMode", "folders");
    apply();
  });
  filter.addEventListener("input", () => {
    offset = 0;
    if (folderMode) void showFolder();
    else void load();
  });
  prev.addEventListener("click", () => {
    offset = Math.max(0, offset - PAGE);
    void load();
  });
  next.addEventListener("click", () => {
    offset += PAGE;
    void load();
  });
  box.append(h("div", { class: "toolbar" }, ...(keys ? [tableBtn, foldersBtn] : []), filter, prev, next, info), table, treeBox);
  info.textContent = tf(ui.lang, "locRange", { from: 0, to: 0, matched: count, total: count });
  apply();
  return box;
}
