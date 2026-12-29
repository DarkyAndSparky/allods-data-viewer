import { h } from "./dom";
import { save, saved } from "./state";
import { copyPath } from "./shortcuts";
import type { Ui } from "./ctx";
import { captureMark, markedForCompare, showCompare } from "./compare";
import { showNotice } from "./notice";
import { tf } from "./i18n";
import { baseName } from "./paths";

/** A remembered place: a folder or a file inside the opened data. */
export interface Bookmark {
  path: string;
  dir: boolean;
  /** A short note of the owner (at most 200 characters). */
  note?: string;
}

const MAX_BOOKMARKS = 50;
const MAX_NOTE = 200;
const KEY = "adv.bookmarks";

/** The remembered places; damaged storage gives an empty list. */
export function bookmarks(): Bookmark[] {
  try {
    const raw: unknown = JSON.parse(saved(KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw
      .filter((x): x is Bookmark => typeof x === "object" && x !== null && typeof (x as Bookmark).path === "string" && typeof (x as Bookmark).dir === "boolean")
      .map((b) => (typeof b.note === "string" && b.note !== "" ? { ...b, note: b.note.slice(0, MAX_NOTE) } : { path: b.path, dir: b.dir }))
      .slice(0, MAX_BOOKMARKS);
  } catch {
    return [];
  }
}

export function isBookmarked(path: string): boolean {
  return bookmarks().some((b) => b.path === path);
}

/** Adds the place, or removes it when it is there. Returns whether it is bookmarked now. */
export function toggleBookmark(path: string, dir: boolean): boolean {
  const list = bookmarks();
  const at = list.findIndex((b) => b.path === path);
  if (at >= 0) list.splice(at, 1);
  else list.unshift({ path, dir });
  save(KEY, JSON.stringify(list.slice(0, MAX_BOOKMARKS)));
  return at < 0;
}

/** Sets (or, with an empty text, clears) the note of a bookmarked place; false when it is not bookmarked. */
export function setBookmarkNote(path: string, note: string): boolean {
  const list = bookmarks();
  const b = list.find((x) => x.path === path);
  if (!b) return false;
  const text = note.trim().slice(0, MAX_NOTE);
  if (text === "") delete b.note;
  else b.note = text;
  save(KEY, JSON.stringify(list));
  return true;
}

/** The label of a bookmark in lists: the place and, after a dash, its note. */
export function bookmarkLabel(b: Bookmark): string {
  return `${b.dir ? "📁" : "·"} ${b.path === "" ? "/" : b.path}${b.note ? ` — ${b.note}` : ""}`;
}

/** A small window to write the note of a bookmark. */
function editNote(ui: Ui, path: string): void {
  const current = bookmarks().find((b) => b.path === path)?.note ?? "";
  const input = h("input", { attrs: { type: "text", maxlength: String(MAX_NOTE), value: current, "aria-label": ui.tr("bookmarkNote") } });
  const ok = h("button", { class: "btn", text: ui.tr("noteSave"), attrs: { type: "submit" } });
  const cancel = h("button", { class: "btn", text: ui.tr("close"), attrs: { type: "button" } });
  const form = h("form", { attrs: { method: "dialog" } }, h("h2", { text: ui.tr("bookmarkNote") }), h("p", { class: "muted", text: path === "" ? "/" : path }), input, h("div", { class: "toolbar" }, ok, cancel));
  const dlg = h("dialog", { class: "quick" }, form);
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    setBookmarkNote(path, input.value);
    dlg.close();
    ui.host.dispatchEvent(new Event("bookmarks"));
  });
  cancel.addEventListener("click", () => dlg.close());
  dlg.addEventListener("close", () => dlg.remove());
  ui.host.append(dlg);
  dlg.showModal();
  input.focus();
}

/** Goes to a bookmark: a folder opens in the main area, a file is selected. */
export function goBookmark(ui: Ui, b: Bookmark, showFolder: (ui: Ui, p: string) => Promise<void>): void {
  void (b.dir ? showFolder(ui, b.path) : ui.select(b.path));
}

let menu: HTMLElement | null = null;

function closeMenu(): void {
  menu?.remove();
  menu = null;
}

/** What a menu offers beyond open and copy path; the defaults suit the opened data of the main window. */
export interface MenuOptions {
  /** Bookmarks belong to the opened data only; the clients tab turns them off. */
  bookmark?: boolean;
  /** Compare marks use the opened data too. */
  compare?: boolean;
  /** Saves the file; absent means "Save as…" is not offered. */
  saveAs?: () => void;
  /** More items: label and action. */
  extras?: [string, () => void][];
}

/** A right-click menu for one entry (also the Menu key and Shift+F10): open, copy path, save, bookmark, compare. */
export function entryMenu(ui: Ui, el: HTMLElement, path: string, dir: boolean, open: () => void, opts: MenuOptions = {}): void {
  const show = (x: number, y: number): void => {
    closeMenu();
    const item = (label: string, run: () => void): HTMLElement => {
      const b = h("button", { class: "ctx-item", text: label, attrs: { type: "button", role: "menuitem" } });
      b.addEventListener("click", () => {
        closeMenu();
        run();
      });
      return b;
    };
    menu = h("div", { class: "ctxmenu", attrs: { role: "menu" } }, item(ui.tr("ctxOpen"), open), item(ui.tr("copyPath"), () => void copyPath(ui, path)));
    if (!dir && opts.saveAs) menu.append(item(ui.tr("ctxSaveAs"), opts.saveAs));
    for (const [label, run] of opts.extras ?? []) menu.append(item(label, run));
    if (opts.bookmark !== false) {
      menu.append(item(ui.tr(isBookmarked(path) ? "bookmarkRemove" : "bookmarkAdd"), () => {
        toggleBookmark(path, dir);
        ui.host.dispatchEvent(new Event("bookmarks"));
      }));
      if (isBookmarked(path)) menu.append(item(ui.tr("bookmarkNote"), () => editNote(ui, path)));
    }
    if (!dir && opts.compare !== false) {
      const left = markedForCompare();
      menu.append(item(ui.tr("compareMark"), () => {
        void captureMark(ui, path).then((m) =>
          showNotice(ui.notice, m ? tf(ui.lang, "compareMarked", { name: m.name }) : ui.tr("compareUnsupported"), ui.tr("close")),
        ).catch(() => showNotice(ui.notice, ui.tr("compareUnsupported"), ui.tr("close")));
      }));
      if (left !== null) menu.append(item(tf(ui.lang, "compareWith", { name: left.name }), () => void showCompare(ui, left, path)));
    }
    menu.style.left = `${Math.max(0, Math.min(x, window.innerWidth - 220))}px`;
    menu.style.top = `${Math.max(0, Math.min(y, window.innerHeight - 40 * menu.children.length - 16))}px`;
    document.body.append(menu);
    const items = [...menu.querySelectorAll<HTMLElement>(".ctx-item")];
    items[0]?.focus();
    const away = (ev: Event): void => {
      if (ev instanceof KeyboardEvent) {
        if (ev.key === "ArrowDown" || ev.key === "ArrowUp") {
          ev.preventDefault();
          ev.stopPropagation();
          const at = items.indexOf(document.activeElement as HTMLElement);
          items[(at + (ev.key === "ArrowDown" ? 1 : -1) + items.length) % items.length]?.focus();
          return;
        }
        if (ev.key !== "Escape") return;
        ev.stopPropagation();
        el.focus();
      }
      closeMenu();
      document.removeEventListener("click", away, true);
      document.removeEventListener("keydown", away, true);
    };
    document.addEventListener("click", away, true);
    document.addEventListener("keydown", away, true);
  };
  el.addEventListener("contextmenu", (e: MouseEvent) => {
    e.preventDefault();
    show(e.clientX, e.clientY);
  });
  el.addEventListener("keydown", (e: KeyboardEvent) => {
    if (e.key !== "ContextMenu" && !(e.shiftKey && e.key === "F10")) return;
    e.preventDefault();
    const r = el.getBoundingClientRect();
    show(r.left + 16, r.bottom);
  });
}
