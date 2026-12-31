import { toAppError, type Item } from "./api";
import { formatDuration } from "./paths";
import { h } from "./dom";
import { PAGE_SIZE, pageRows } from "./paging";
import { formatBytes } from "./format";
import { tf, type Key } from "./i18n";
import { isJunkName, joinPath } from "./paths";
import { filterItems, sortItems, withKinds } from "./view";
import type { Ui } from "./ctx";
import { KIND_KEYS, learnKinds } from "./search";
import { entryMenu } from "./bookmarks";
import { saveRaw } from "./saveas";
import { openFolders, rememberFolder } from "./tree-open";

/** Rebuilds the tree from the root. */
export async function loadRoot(ui: Ui): Promise<void> {
  ui.tree.replaceChildren(h("div", { class: "root", text: `${ui.tr("opened")}: ${ui.rootLabel}` }));
  const list = h("ul", { attrs: { role: "group" } });
  ui.tree.append(list);
  await fill(ui, list, "");
}

async function fill(ui: Ui, list: HTMLElement, path: string): Promise<void> {
  if (!ui.api) return;
  list.replaceChildren(h("li", { class: "muted", text: ui.tr("loading") }));
  try {
    let items = await ui.api.listDir(path);
    const unknown = items
      .filter((i) => !i.is_dir && i.kind === "other")
      .map((i) => joinPath(path, i.name))
      .filter((p) => !ui.kinds.has(p));
    if (ui.show !== "all" || ui.sort === "kind") await learnKinds(ui, unknown);
    if (ui.hideJunk) items = items.filter((i) => !(i.is_dir && isJunkName(i.name)));
    items = sortItems(filterItems(withKinds(items, ui.kinds, path), ui.show), ui.sort);
    list.replaceChildren();
    if (items.length === 0) list.append(h("li", { class: "muted", text: ui.tr(ui.show === "all" ? "emptyFolder" : "emptyFiltered") }));
    pageRows(list, items, PAGE_SIZE, (item) => row(ui, item, joinPath(path, item.name)), (n) => tf(ui.lang, "moreRows", { n }));
  } catch (e) {
    list.replaceChildren();
    ui.showError(toAppError(e));
  }
}

const isBev = (i: Item): boolean => !i.is_dir && !i.is_pak && /\.bev$/i.test(i.name);
const isBank = (i: Item): boolean => !i.is_dir && !i.is_pak && (i.kind === "audio" || /\.(fsb|bsb)$/i.test(i.name));
const banks = new WeakMap<HTMLElement, () => void>();

/** A sound bank opens like a folder: its streams are the children, a click on one plays it. */
function bankStreams(ui: Ui, label: HTMLElement, li: HTMLElement, path: string, bev = false): void {
  const sub = h("ul", { attrs: { role: "group", hidden: "" } });
  li.append(sub);
  let loaded = false;
  label.setAttribute("aria-expanded", "false");
  const twisty = label.querySelector<HTMLElement>(".twisty");
  const toggle = (): void => {
    const open = sub.hidden;
    sub.hidden = !open;
    label.setAttribute("aria-expanded", String(open));
    if (twisty) twisty.textContent = open ? "▾" : "▸";
    if (!open || loaded) return;
    loaded = true;
    sub.replaceChildren(h("li", { class: "muted", text: ui.tr("loading") }));
    void (async () => {
      try {
        const p = await ui.api?.preview(path);
        sub.replaceChildren();
        if (p?.kind === "bev" && bev) {
          // an event bank: its parts as read-only lists (the file itself opens on a click on its name)
          const parts: [Key, string[]][] = [["bevBanks", p.banks], ["bevCategories", p.categories], ["bevWaves", p.waves], ["bevNames", p.names]];
          for (const [key, list] of parts.filter(([, l]) => l.length > 0)) {
            const inner = h("ul", { attrs: { role: "group" } });
            pageRows(inner, list, PAGE_SIZE, (name) => h("li", { class: "muted bev-part", text: name, attrs: { role: "treeitem" } }), (n) => tf(ui.lang, "moreRows", { n }));
            sub.append(h("li", { attrs: { role: "treeitem" } }, h("span", { class: "bev-head", text: `${ui.tr(key)} (${list.length})` }), inner));
          }
          return;
        }
        if (p?.kind !== "audio") return;
        const streams = p.streams.map((st, i) => ({ st, i }));
        pageRows(sub, streams, PAGE_SIZE, ({ st, i }) => {
          const name = st.name || tf(ui.lang, "unnamedStream", { n: i + 1 });
          const info = [st.seconds !== null ? formatDuration(st.seconds) : "", st.frequency !== null ? `${st.frequency} ${ui.tr("hertz")}` : ""].filter((x) => x !== "").join(", ");
          const b = h("button", { class: "node file stream-node", attrs: { type: "button", title: name } }, h("span", { class: "twisty", text: "♪" }), h("span", { class: "name", text: name }), h("span", { class: "meta", text: info }));
          b.addEventListener("click", () => void ui.play(path, i, name));
          return h("li", { attrs: { role: "treeitem" } }, b);
        }, (n) => tf(ui.lang, "moreRows", { n }));
      } catch (e) {
        sub.replaceChildren();
        ui.showError(toAppError(e));
      }
    })();
  };
  banks.set(label, toggle);
  twisty?.addEventListener("click", (e) => {
    e.stopPropagation();
    toggle();
  });
}

/** Arrow keys in the tree: Up/Down move, Right opens or enters a folder, Left closes it or goes to its parent. */
export function onTreeKey(ui: Ui, e: KeyboardEvent): void {
  const cur = e.target;
  if (!(cur instanceof HTMLElement) || !cur.classList.contains("node")) return;
  if (e.ctrlKey || e.altKey || e.metaKey) return;
  const nodes = [...ui.tree.querySelectorAll<HTMLElement>(".node")].filter((n) => n.closest("ul[hidden]") === null);
  const i = nodes.indexOf(cur);
  const bank = banks.get(cur);
  const isDir = cur.classList.contains("dir");
  const expanded = cur.getAttribute("aria-expanded") === "true";
  let next: HTMLElement | undefined;
  switch (e.key) {
    case "ArrowDown": next = nodes[i + 1]; break;
    case "ArrowUp": next = nodes[i - 1]; break;
    case "Escape":
      e.preventDefault();
      ui.deselect();
      return;
    case "Home": next = nodes[0]; break;
    case "End": next = nodes[nodes.length - 1]; break;
    case "ArrowRight":
      if (bank && !expanded) bank();
      else if (bank) next = nodes[i + 1];
      else if (isDir && !expanded) cur.click();
      else if (isDir) next = nodes[i + 1];
      break;
    case "ArrowLeft":
      if (bank && expanded) bank();
      else if (isDir && expanded) cur.click();
      else next = cur.closest("ul")?.parentElement?.querySelector<HTMLElement>(":scope > .node") ?? undefined;
      break;
    default: return;
  }
  e.preventDefault();
  next?.focus();
  next?.scrollIntoView?.({ block: "nearest" });
}

function row(ui: Ui, item: Item, path: string): HTMLElement {
  const li = h("li", { attrs: { role: "treeitem" } });
  const kindKey = KIND_KEYS[item.kind];
  const meta =
    item.is_pak ? ui.tr("archive")
    : item.is_dir ? (item.files !== null ? tf(ui.lang, "files", { count: item.files }) : "")
    : [kindKey ? ui.tr(kindKey) : "", item.size !== null ? formatBytes(item.size, ui.lang) : ""]
        .filter((s) => s !== "")
        .join(", ");
  const label = h(
    "button",
    { class: `node ${item.is_dir ? "dir" : "file"}`, attrs: { type: "button", title: item.name } },
    h("span", { class: "twisty", text: item.is_dir || isBank(item) || isBev(item) ? "▸" : "·" }),
    h("span", { class: "name", text: item.name }),
    h("span", { class: "meta", text: meta }),
  );
  li.append(label);
  entryMenu(ui, label, path, item.is_dir, () => label.click(), { saveAs: item.is_pak ? undefined : () => void saveRaw(ui, path) });
  if (item.is_dir) {
    const sub = h("ul", { attrs: { role: "group", hidden: "" } });
    li.append(sub);
    let loaded = false;
    label.setAttribute("aria-expanded", "false");
    const toggle = (byPerson: boolean): void => {
      const open = Boolean(sub.hidden);
      sub.hidden = !open;
      label.setAttribute("aria-expanded", String(open));
      if (byPerson) {
        ui.setScope(path);
        rememberFolder(ui.rootLabel, path, open);
      }
      const twisty = label.querySelector(".twisty");
      if (twisty) twisty.textContent = open ? "▾" : "▸";
      if (open && !loaded) {
        loaded = true;
        void fill(ui, sub, path);
      }
    };
    label.addEventListener("click", () => toggle(true));
    // a folder that was open last time opens again, without moving the search scope
    if (openFolders(ui.rootLabel).has(path)) queueMicrotask(() => toggle(false));
    label.addEventListener("dblclick", () => void ui.showFolder(path));
  } else {
    label.addEventListener("click", () => {
      ui.tree.querySelector(".node.selected")?.classList.remove("selected");
      label.classList.add("selected");
      void ui.select(path);
    });
    if (isBank(item)) bankStreams(ui, label, li, path);
    else if (isBev(item)) bankStreams(ui, label, li, path, true);
  }
  return li;
}
