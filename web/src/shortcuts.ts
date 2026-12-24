import { showNotice } from "./notice";
import { SEEK_SECONDS, seekMedia, toggleMute, togglePlay, wireMediaSession } from "./mediakeys";
import { stepFile } from "./stepping";
import { showQuickOpen } from "./quick-open";
import { rememberVolume } from "./media";
import { h } from "./dom";
import type { Key } from "./i18n";
import { panelState, setPanels } from "./layout";
import { save, saved } from "./state";
import type { Ui } from "./ctx";

/** What the keyboard help and the shortcuts need from the window. */
export type ShortcutUi = Pick<Ui, "host" | "tr" | "notice" | "player" | "dockAudio" | "api" | "selected" | "select" | "showFolder" | "play"> & { open(path: string): Promise<void> };

/** What the keyboard help lists: the keys and the i18n key of what they do. */
export const SHORTCUTS: [string, Key][] = [
  ["Ctrl+F  /", "keySearch"],
  ["Ctrl+L", "keyPath"],
  ["Ctrl+O", "keyOpenFolder"],
  ["Ctrl+P", "keyQuickOpen"],
  ["Ctrl+B", "keyPaneB"],
  ["[  ]", "keyNeighbours"],
  ["F5", "keyReload"],
  ["← → ↑ ↓", "keyArrows"],
  ["Alt+← / Alt+→", "keyBackForward"],
  ["Alt+↑  Backspace", "keyUp"],
  ["Space", "keyPlay"],
  ["M", "keyMute"],
  ["← / →  (video),  Shift+← / Shift+→", "keySeek"],
  ["⏯  ⏹  ⏮  ⏭", "keyMediaKeys"],
  ["Esc", "keyEsc"],
  ["F11", "keyFullscreen"],
  ["Ctrl +  /  Ctrl −  /  Ctrl 0", "keyZoom"],
  ["F1  ?", "keyHelp"],
];

/** The interface sizes the settings offer; 1 is the normal size. */
export const ZOOMS = [0.5, 0.6, 0.7, 0.8, 0.9, 1, 1.1, 1.25, 1.5, 1.75, 2, 2.5, 3] as const;
const ZOOM_MIN = ZOOMS[0];
const ZOOM_MAX = ZOOMS[ZOOMS.length - 1] ?? 3;

/** The remembered interface zoom, clamped; 1 when nothing sensible is stored. */
export function storedZoom(): number {
  const z = Number(saved("adv.zoom"));
  return Number.isFinite(z) && z >= ZOOM_MIN && z <= ZOOM_MAX ? z : 1;
}

/** Applies the interface zoom to the whole page. */
export function applyZoom(z: number = storedZoom()): void {
  document.documentElement.style.setProperty("zoom", z === 1 ? "" : String(z));
}

/** Remembers and applies one zoom value (clamped to the supported range). */
export function setZoom(z: number): void {
  const next = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));
  save("adv.zoom", String(next));
  applyZoom(next);
}

/**
 * The size that suits a large or distant screen (4K monitor, projector): the width of the screen in
 * CSS pixels against a 1920 wide one, in steps of a quarter. An OS scale already shrinks that width, so it is not counted twice.
 */
export function hiDpiZoom(screenWidth: number = globalThis.screen?.width ?? 1920): number {
  return Math.min(3, Math.max(1, Math.round((screenWidth / 1920) * 4) / 4));
}

/** Makes the interface bigger (+1), smaller (-1) or normal (0): the next size of [`ZOOMS`]. */
export function stepZoom(dir: -1 | 0 | 1): void {
  const now = storedZoom();
  const next = dir === 0 ? 1 : dir > 0 ? (ZOOMS.find((z) => z > now + 1e-9) ?? ZOOM_MAX) : ([...ZOOMS].reverse().find((z) => z < now - 1e-9) ?? ZOOM_MIN);
  setZoom(next);
}

/** The folders and archives opened last, newest first (at most 10). */
export function recentPaths(): string[] {
  try {
    const raw: unknown = JSON.parse(saved("adv.recent") ?? "[]");
    return Array.isArray(raw) ? raw.filter((x): x is string => typeof x === "string").slice(0, 10) : [];
  } catch {
    return [];
  }
}

/** Puts a path at the top of the recent list. */
export function rememberPath(path: string): void {
  const p = path.trim();
  if (p === "") return;
  save("adv.recent", JSON.stringify([p, ...recentPaths().filter((x) => x !== p)].slice(0, 10)));
}

/** Copies text to the clipboard; `false` when the browser refuses. */
export async function copyText(text: string): Promise<boolean> {
  try {
    await navigator.clipboard.writeText(text);
    return true;
  } catch {
    const box = h("textarea", { attrs: { readonly: "" } });
    box.value = text;
    box.style.position = "fixed";
    box.style.opacity = "0";
    document.body.append(box);
    box.select();
    let ok = false;
    try {
      ok = document.execCommand("copy");
    } catch {
      ok = false;
    }
    box.remove();
    return ok;
  }
}

/** Copies a path of the opened data and says so in the notice line. */
export async function copyPath(ui: Pick<Ui, "tr" | "notice">, path: string): Promise<void> {
  const ok = await copyText(path === "" ? "/" : path);
  showNotice(ui.notice, ok ? `${ui.tr("copied")}: ${path === "" ? "/" : path}` : ui.tr("copyFailed"), ui.tr("close"));
}

let help: HTMLDialogElement | null = null;

/** The window with the keys. Settings and the full reset are in the settings window (⚙). */
export function showHelp(ui: Pick<Ui, "host" | "tr">): void {
  help?.remove();
  const rows = SHORTCUTS.map(([keys, what]) => h("tr", {}, h("th", { text: keys }), h("td", { text: ui.tr(what) })));
  const close = h("button", { class: "btn", text: ui.tr("close"), attrs: { type: "button" } });
  const dialog = h(
    "dialog",
    { class: "help", attrs: { "aria-labelledby": "help-title" } },
    h("h2", { text: ui.tr("keysTitle"), attrs: { id: "help-title" } }),
    h("table", { class: "help-keys" }, h("tbody", {}, ...rows)),
    h("div", { class: "toolbar" }, close),
  );
  close.addEventListener("click", () => dialog.close());
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  ui.host.append(dialog);
  help = dialog;
  dialog.showModal();
}

/** Global keys of the window; `F11` is handled by the desktop shell code in layout. */
export function wireShortcuts(ui: ShortcutUi): void {
  rememberVolume(ui.dockAudio);
  wireMediaSession(ui);
  // While a video is on show, the plain arrows seek it, unless the focus is in a text field or on the file tree (there they move in the tree).
  document.addEventListener(
    "keydown",
    (e) => {
      if ((e.key !== "ArrowLeft" && e.key !== "ArrowRight") || e.ctrlKey || e.altKey || e.metaKey || e.shiftKey || !ui.player) return;
      const t = e.target;
      const own =
        t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement ||
        (t instanceof HTMLElement && (t.isContentEditable || t.closest("dialog") !== null || t.closest(".node, .tile") !== null));
      if (own) return;
      e.preventDefault();
      e.stopPropagation();
      seekMedia(ui, (e.key === "ArrowLeft" ? -1 : 1) * SEEK_SECONDS);
    },
    true,
  );
  document.addEventListener("keydown", (e) => {
    const t = e.target;
    const typing =
      t instanceof HTMLInputElement || t instanceof HTMLSelectElement || t instanceof HTMLTextAreaElement ||
      (t instanceof HTMLElement && t.isContentEditable);
    const focusSearch = (): void => {
      const box = ui.host.querySelector<HTMLInputElement>("input.search");
      box?.focus();
      box?.select();
    };
    if (e.key === "F1" || (e.key === "?" && !typing)) {
      e.preventDefault();
      return showHelp(ui);
    }
    if (e.ctrlKey && !e.altKey && !e.metaKey) {
      const k = e.key.toLowerCase();
      if (k === "f") {
        e.preventDefault();
        return focusSearch();
      }
      if (k === "l") {
        e.preventDefault();
        const box = ui.host.querySelector<HTMLInputElement>("#path");
        box?.focus();
        box?.select();
        return;
      }
      if (k === "b") {
        e.preventDefault();
        return ui.host.querySelector<HTMLButtonElement>('.tab[data-tab="clients"]')?.click();
      }
      if (k === "p") {
        e.preventDefault();
        return showQuickOpen(ui);
      }
      if (k === "o") {
        e.preventDefault();
        return ui.host.querySelector<HTMLButtonElement>('header [data-act="folder"]')?.click();
      }
      if (k === "=" || k === "+") return void (e.preventDefault(), stepZoom(1));
      if (k === "-") return void (e.preventDefault(), stepZoom(-1));
      if (k === "0") return void (e.preventDefault(), stepZoom(0));
      return;
    }
    if (typing || e.altKey || e.metaKey) return;
    if (e.key === " " && !(t instanceof HTMLButtonElement) && !(t instanceof HTMLAnchorElement)) {
      if (!togglePlay(ui)) return;
      e.preventDefault();
      return;
    }
    if (e.key.toLowerCase() === "m" && !e.shiftKey) {
      if (toggleMute(ui)) e.preventDefault();
      return;
    }
    if (e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      if (seekMedia(ui, (e.key === "ArrowLeft" ? -1 : 1) * SEEK_SECONDS)) e.preventDefault();
      return;
    }
    if (e.key === "[" || e.key === "]") {
      e.preventDefault();
      return void stepFile(ui, e.key === "[" ? -1 : 1);
    }
    if (e.key === "/") {
      e.preventDefault();
      return focusSearch();
    }
    if (e.key === "F5") {
      e.preventDefault();
      const p = saved("path");
      if (p) void ui.open(p);
      return;
    }
    if (e.key === "Escape") {
      const s = panelState();
      if (s.side || s.info || s.header || s.zen) setPanels(ui.host, (k) => ui.tr(k), { side: false, info: false, header: false, zen: false });
    }
  });
}

/** Opens the data opened last time and goes back to the folder or file that was shown. */
export async function reopenLast(
  app: ShortcutUi & { readonly rootLabel: string; select(path: string): Promise<void> },
  showFolder: (path: string) => Promise<void>,
): Promise<void> {
  const path = saved("path");
  if (!path) return;
  await app.open(path);
  if (app.rootLabel === "") return;
  try {
    const raw: unknown = JSON.parse(saved("adv.place") ?? "null");
    const place = (typeof raw === "object" && raw !== null ? raw : {}) as { file?: unknown; folder?: unknown };
    if (typeof place.file === "string" && place.file !== "") await app.select(place.file);
    else if (typeof place.folder === "string" && place.folder !== "") await showFolder(place.folder);
  } catch {
    /* the place is a convenience; the opened data is already shown */
  }
}
