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
}

const MAX_BOOKMARKS = 50;
const KEY = "adv.bookmarks";

/** The remembered places; damaged storage gives an empty list. */
export function bookmarks(): Bookmark[] {
  try {
    const raw: unknown = JSON.parse(saved(KEY) ?? "[]");
    if (!Array.isArray(raw)) return [];
    return raw
      .filter((x): x is Bookmark => typeof x === "object" && x !== null && typeof (x as Bookmark).path === "string" && typeof (x as Bookmark).dir === "boolean")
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

/** Goes to a bookmark: a folder opens in the main area, a file is selected. */
export function goBookmark(ui: Ui, b: Bookmark, showFolder: (ui: Ui, p: string) => Promise<void>): void {
  void (b.dir ? showFolder(ui, b.path) : ui.select(b.path));
}

let menu: HTMLElement | null = null;

function closeMenu(): void {
  menu?.remove();
  menu = null;
}

/** A right-click menu for one entry: open, copy path, bookmark. */
export function entryMenu(ui: Ui, el: HTMLElement, path: string, dir: boolean, open: () => void): void {
  el.addEventListener("contextmenu", (e: MouseEvent) => {
    e.preventDefault();
    closeMenu();
    const item = (label: string, run: () => void): HTMLElement => {
      const b = h("button", { class: "ctx-item", text: label, attrs: { type: "button", role: "menuitem" } });
      b.addEventListener("click", () => {
        closeMenu();
        run();
      });
      return b;
    };
    menu = h(
      "div",
      { class: "ctxmenu", attrs: { role: "menu" } },
      item(ui.tr("ctxOpen"), open),
      item(ui.tr("copyPath"), () => void copyPath(ui, path)),
      item(ui.tr(isBookmarked(path) ? "bookmarkRemove" : "bookmarkAdd"), () => {
        toggleBookmark(path, dir);
        ui.host.dispatchEvent(new Event("bookmarks"));
      }),
    );
    if (!dir) {
      const left = markedForCompare();
      menu.append(item(ui.tr("compareMark"), () => {
        void captureMark(ui, path).then((m) =>
          showNotice(ui.notice, m ? tf(ui.lang, "compareMarked", { name: m.name }) : ui.tr("compareUnsupported"), ui.tr("close")),
        ).catch(() => showNotice(ui.notice, ui.tr("compareUnsupported"), ui.tr("close")));
      }));
      if (left !== null) menu.append(item(tf(ui.lang, "compareWith", { name: left.name }), () => void showCompare(ui, left, path)));
    }
    menu.style.left = `${Math.min(e.clientX, window.innerWidth - 200)}px`;
    menu.style.top = `${Math.min(e.clientY, window.innerHeight - 120)}px`;
    document.body.append(menu);
    menu.querySelector<HTMLElement>(".ctx-item")?.focus();
    const away = (ev: Event): void => {
      if (ev instanceof KeyboardEvent && ev.key !== "Escape") return;
      closeMenu();
      document.removeEventListener("click", away, true);
      document.removeEventListener("keydown", away, true);
    };
    document.addEventListener("click", away, true);
    document.addEventListener("keydown", away, true);
  });
}
