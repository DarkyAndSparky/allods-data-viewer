import { showPropSearch } from "./propsearch";
import { showProcPanel } from "./procpanel";
import { showShips, type ShipsUi } from "./shipspanel";
import { showPalette } from "./palette";
import { showNotice } from "./notice";
import { showSettings } from "./settings";
import { SEEK_SECONDS, seekMedia, toggleMute, togglePlay, wireMediaSession } from "./mediakeys";
import { stepFile } from "./stepping";
import { showQuickOpen } from "./quick-open";
import { rememberVolume } from "./media";
import { installDisclosure } from "./disclosure";
import { h } from "./dom";
import type { Key } from "./i18n";
import { panelState, setPanels } from "./layout";
import { save, saved } from "./state";
import type { Ui } from "./ctx";
import { actionFor, ACTIONS, bindings, comboOf, showCombo, worksWhileTyping, type ActionId } from "./keymap";

/** What the keyboard help and the shortcuts need from the window. */
export type ShortcutUi = Pick<Ui, "host" | "tr" | "notice" | "player" | "dockAudio" | "api" | "selected" | "select" | "showFolder" | "play" | "searchScope"> & { open(path: string): Promise<void>; lang?: Ui["lang"]; dialogs?: Ui["dialogs"]; relanguage?(lang: Ui["lang"]): void };

/** Keys that cannot be changed: the keys and the i18n key of what they do. */
export const FIXED_SHORTCUTS: [string, Key][] = [
  ["← → ↑ ↓", "keyArrows"],
  ["Alt+← / Alt+→", "keyBackForward"],
  ["Alt+↑  Backspace", "keyUp"],
  ["← / →  (video),  Shift+← / Shift+→", "keySeek"],
  ["⏯  ⏹  ⏮  ⏭", "keyMediaKeys"],
  ["Esc", "keyEsc"],
  ["F11", "keyFullscreen"],
];

/** The rows of the keyboard help: the actions with their keys as they are now, then the fixed keys. */
export function helpRows(): [string, Key][] {
  const now = bindings();
  const own = ACTIONS.map((a): [string, Key] => [now[a.id].length === 0 ? "—" : now[a.id].map(showCombo).join("  "), a.label]);
  return [...own, ...FIXED_SHORTCUTS];
}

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
  // dialogs are sized in viewport units, which the zoom would multiply: they divide by this
  document.documentElement.style.setProperty("--zoom", String(z));
}

/** Remembers and applies one zoom value (clamped to the supported range). */
export function setZoom(z: number): void {
  const next = Math.min(ZOOM_MAX, Math.max(ZOOM_MIN, Math.round(z * 100) / 100));
  save("adv.zoom", String(next));
  applyZoom(next);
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
  const rows = helpRows().map(([keys, what]) => h("tr", {}, h("th", { text: keys }), h("td", { text: ui.tr(what) })));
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
  installDisclosure((k) => ui.tr(k));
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
    const focus = (selector: string): void => {
      const box = ui.host.querySelector<HTMLInputElement>(selector);
      box?.focus();
      box?.select();
    };
    const id = e.defaultPrevented ? null : actionFor(e);
    if (id !== null) {
      const combo = comboOf(e) ?? "";
      const asked = !typing || worksWhileTyping(combo);
      const plainButton = combo === "Space" && (t instanceof HTMLButtonElement || t instanceof HTMLAnchorElement);
      if (asked && !plainButton && runAction(id, ui, focus, e)) return;
    }
    if (typing || e.altKey || e.metaKey || e.ctrlKey) return;
    if (e.shiftKey && (e.key === "ArrowLeft" || e.key === "ArrowRight")) {
      if (seekMedia(ui, (e.key === "ArrowLeft" ? -1 : 1) * SEEK_SECONDS)) e.preventDefault();
      return;
    }
    if (e.key === "Escape") {
      const s = panelState();
      if (s.side || s.info || s.header || s.zen) setPanels(ui.host, (k) => ui.tr(k), { side: false, info: false, header: false, zen: false });
    }
  });
}

/** Does what a bound key asks for; `false` when it had nothing to do (so the key keeps its usual job). */
function runAction(id: ActionId, ui: ShortcutUi, focus: (selector: string) => void, e: KeyboardEvent): boolean {
  const done = (): true => (e.preventDefault(), true);
  switch (id) {
    case "help": return done(), showHelp(ui), true;
    case "propSearch": return done(), showPropSearch(ui), true;
    case "proc": return done(), showProcPanel(ui), true;
    case "ships": return done(), (("view" in ui) ? showShips(ui as unknown as ShipsUi) : undefined), true;
    case "palette": return done(), showPalette(ui, (a) => void runAction(a, ui, focus, new KeyboardEvent("keydown"))), true;
    case "settings": {
      if (!ui.relanguage || !ui.lang) return false;
      return done(), showSettings({ host: ui.host, tr: ui.tr, notice: ui.notice, lang: ui.lang, relanguage: ui.relanguage.bind(ui), dialogs: ui.dialogs }), true;
    }
    case "search": {
      // Ctrl+F searches inside the text on screen; any other key bound to search (`/`) keeps its job
      const inText = e.ctrlKey ? [...ui.host.querySelectorAll<HTMLInputElement>(".textfind-input")].find((i) => !i.closest("[hidden]")) : undefined;
      if (inText) {
        inText.focus();
        inText.select();
        return done();
      }
      return done(), focus("input.search"), true;
    }
    case "path":
      // the path box is on the viewer tab only: Ctrl+L brings the person there
      if (ui.host.querySelector(".pathbox")?.hasAttribute("hidden")) ui.host.querySelector<HTMLButtonElement>('.tab[data-tab="view"]')?.click();
      return done(), focus("#path"), true;
    case "paneB": return done(), ui.host.querySelector<HTMLButtonElement>('.tab[data-tab="clients"]')?.click(), true;
    case "quickOpen": return done(), showQuickOpen(ui), true;
    case "openFolder": return done(), ui.host.querySelector<HTMLButtonElement>('header [data-act="folder"]')?.click(), true;
    case "zoomIn": return done(), stepZoom(1), true;
    case "zoomOut": return done(), stepZoom(-1), true;
    case "zoomReset": return done(), stepZoom(0), true;
    case "hex": {
      const toggle = document.querySelector<HTMLButtonElement>(".preview-hex-toggle");
      if (!toggle) return false;
      toggle.click();
      return done();
    }
    case "play": return togglePlay(ui) ? done() : false;
    case "mute": return toggleMute(ui) ? done() : false;
    case "prevFile":
    case "nextFile": return done(), void stepFile(ui, id === "prevFile" ? -1 : 1), true;
    case "reload": {
      const p = saved("path");
      if (p) void ui.open(p);
      return done();
    }
  }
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
