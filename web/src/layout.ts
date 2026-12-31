import { contextButtons } from "./contextbtns";
import pkg from "../package.json";
import { recentPaths, showHelp } from "./shortcuts";
import { showSettings } from "./settings";
import { renderAbout } from "./about";
import thirdParty from "./third-party.json";
import type { Dialogs } from "./dialogs";
import { h } from "./dom";
import { commonPrefix, formatDuration } from "./paths";
import { t, type Key, type Lang } from "./i18n";
import type { Ui } from "./ctx";
import { save, saved } from "./state";

const REPO_URL = "https://github.com/DarkyAndSparky/allods-data-viewer";

/** The tabs of the main window. */
export type TabId = "view" | "clients" | "tools";

/** Parses the saved tab; anything unknown means the viewer. */
export function tabFromSaved(v: string | null): TabId {
  return v === "tools" || v === "clients" ? v : "view";
}

/** Shows the pane of the active tab and hides the others (the panes are found by their class). */
export function showPane(host: HTMLElement, tab: TabId): void {
  const panes: [string, TabId][] = [["main.split", "view"], [".clients", "clients"], [".tools", "tools"]];
  for (const [sel, id] of panes) host.querySelector(sel)?.toggleAttribute("hidden", id !== tab);
  // the path box opens data for the viewer; the other tabs have their own path boxes
  host.querySelector(".pathbox")?.toggleAttribute("hidden", tab !== "view");
}

/** What the top bar needs from the application. */
export interface TopbarUi {
  readonly host: HTMLElement;
  readonly api: Ui["api"];
  readonly dialogs: Dialogs | null;
  readonly lang: Lang;
  readonly notice: Ui["notice"];
  readonly base: string;
  tr(key: Key): string;
  open(path: string): Promise<void>;
  clearOpened(): void;
  /** Rebuilds the window after the language changes. */
  relanguage(lang: Lang): void;
}

/** The header: tabs, the path box with completion, the open buttons, language and About. */
export function buildTopbar(ui: TopbarUi, activeTab: TabId, setTab: (tab: TabId) => void): { top: HTMLElement; dialog: HTMLElement } {
  const lang = ui.lang;
  const input = h("input", {
    class: "path",
    attrs: {
      type: "text",
      id: "path",
      placeholder: ui.tr("pathPlaceholder"),
      "aria-label": ui.tr("pathLabel"),
      spellcheck: "false",
    },
  });
  input.value = saved("path") ?? "";
  const recent = h("datalist", { attrs: { id: "recent-paths" } }, ...recentPaths().map((p) => h("option", { attrs: { value: p } })));
  input.setAttribute("list", "recent-paths");
  input.title = ui.tr("recentPaths");
  const openBtn = iconBtn("↵", ui.tr("open"), "open");
  const go = () => void ui.open(input.value);
  openBtn.addEventListener("click", go);
  const suggest = h("div", { class: "suggest", attrs: { role: "listbox", hidden: "" } });
  const closeSuggest = (): void => {
    suggest.hidden = true;
    suggest.replaceChildren();
  };
  const complete = async (): Promise<void> => {
    if (!ui.api) return;
    let found: string[] = [];
    try {
      found = await ui.api.completePath(input.value);
    } catch {
      /* completion is a convenience; ignore failures */
    }
    if (found.length === 0) return closeSuggest();
    const common = commonPrefix(found);
    if (common.length > input.value.length) input.value = common;
    if (found.length === 1) return closeSuggest();
    suggest.replaceChildren(
      ...found.map((f) => {
        const item = h("button", { class: "suggest-item", text: f, attrs: { type: "button", role: "option" } });
        item.addEventListener("click", () => {
          input.value = f;
          closeSuggest();
          input.focus();
        });
        return item;
      }),
    );
    suggest.hidden = false;
  };
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") {
      closeSuggest();
      go();
    } else if (e.key === "Tab" && !e.shiftKey && input.value !== "") {
      e.preventDefault();
      void complete();
    } else if (e.key === "Escape") closeSuggest();
  });
  input.addEventListener("blur", () => setTimeout(closeSuggest, 150));
  const folderBtn = iconBtn("📁", ui.tr("openFolder"), "folder");
  folderBtn.disabled = !ui.api || !ui.dialogs;
  folderBtn.addEventListener("click", async () => {
    const dir = await ui.dialogs?.pickFolder();
    if (dir) {
      input.value = dir;
      void ui.open(dir);
    }
  });
  const fileBtn = iconBtn("📦", ui.tr("openFile"), "file");
  fileBtn.disabled = !ui.api || !ui.dialogs;
  fileBtn.addEventListener("click", async () => {
    const file = await ui.dialogs?.pickFile([
      { name: ui.tr("filterPak"), extensions: ["pak", "zip"] },
      { name: ui.tr("filterAll"), extensions: ["*"] },
    ]);
    if (file) {
      input.value = file;
      void ui.open(file);
    }
  });
  const clearBtn = iconBtn("✕", ui.tr("clearPathTip"), "clear");
  clearBtn.disabled = !ui.api;
  clearBtn.addEventListener("click", () => {
    input.value = "";
    ui.clearOpened();
  });
  const langSel = h("select", { class: "lang", attrs: { "aria-label": ui.tr("language") } });
  langSel.title = ui.tr("language");
  for (const [code, label, full] of [["en", "EN", "English"], ["ru", "RU", "Русский"]] as const) {
    const o = h("option", { text: label, attrs: { value: code, title: full } });
    o.selected = code === lang;
    langSel.append(o);
  }
  // The colour theme: the person's own choice wins over the system preference
  // (the same rule as the language).
  const themeSel = h("select", { class: "theme", attrs: { "aria-label": ui.tr("themeLabel") } });
  const theme = saved("theme") ?? "system";
  themeSel.title = ui.tr("themeLabel");
  for (const [code, key, glyph] of [["system", "themeSystem", "◐"], ["dark", "themeDark", "☾"], ["light", "themeLight", "☀"], ["contrast", "themeContrast", "◑"]] as const) {
    const o = h("option", { text: glyph, attrs: { value: code, title: t(lang, key) } });
    o.selected = code === theme;
    themeSel.append(o);
  }
  themeSel.addEventListener("change", () => {
    const v = themeSel.value;
    save("theme", v);
    if (v === "system") delete document.documentElement.dataset.theme;
    else document.documentElement.dataset.theme = v;
  });
  langSel.addEventListener("change", () => {
    ui.relanguage(langSel.value === "ru" ? "ru" : "en");
  });
  const hideBtn = iconBtn("\u2594", ui.tr("headerHide"), "header");
  hideBtn.addEventListener("click", () => setPanels(ui.host, (k) => ui.tr(k), { header: true }));
  const settingsBtn = iconBtn("⚙", ui.tr("settingsTitle"), "settings");
  settingsBtn.addEventListener("click", () => showSettings({ host: ui.host, tr: ui.tr, notice: ui.notice, lang: ui.lang, relanguage: (l) => ui.relanguage(l), dialogs: ui.dialogs }));
  const keysBtn = iconBtn("⌨", ui.tr("keysHint"), "keys");
  keysBtn.addEventListener("click", () => showHelp(ui));
  const aboutBtn = iconBtn("ℹ", ui.tr("about"), "about");
  const dialog = h("dialog", { attrs: { "aria-labelledby": "about-title" } });
  dialog.innerHTML = renderAbout({
    version: pkg.version,
    lang,
    repoUrl: REPO_URL,
    logoSrc: `${ui.base}logo.png`,
    components: thirdParty.components,
  });
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  aboutBtn.addEventListener("click", () => dialog.showModal());

  const tab = (id: TabId, key: Key): HTMLElement => {
    const b = h("button", {
      class: `tab${activeTab === id ? " active" : ""}`,
      text: t(lang, key),
      attrs: { type: "button", role: "tab", "data-tab": id, "aria-selected": String(activeTab === id) },
    });
    b.addEventListener("click", () => setTab(id));
    return b;
  };
  const top = h(
    "header",
    { class: "topbar" },
    h("div", { class: "tabs", attrs: { role: "tablist" } }, tab("view", "tabView"), tab("clients", "tabClients"), tab("tools", "tabTools")),
    contextButtons((k) => t(lang, k)),
    h("div", { class: "pathbox" }, input, suggest, recent),
    openBtn,
    folderBtn,
    fileBtn,
    clearBtn,
    h("span", { class: "spring" }),
    themeSel,
    langSel,
    hideBtn,
    settingsBtn,
    keysBtn,
    aboutBtn,
  );
  return { top, dialog };
}


/** A header button that shows a pictogram; the full wording is its tooltip and accessible name. */
export function iconBtn(glyph: string, label: string, act: string): HTMLButtonElement {
  return h("button", {
    class: "btn icon",
    text: glyph,
    attrs: { type: "button", title: label, "aria-label": label, "data-act": act },
  });
}

/** Which side panels are hidden; kept in localStorage so the window reopens the same way. */
export function panelState(): { side: boolean; info: boolean; header: boolean; zen: boolean } {
  return {
    zen: saved("adv.zen") === "1",
    side: saved("adv.sideCollapsed") === "1",
    info: saved(`adv.infoHidden.${panelKind}`) === "1",
    header: saved("adv.headerHidden") === "1",
  };
}

/** The kind of thing on show ("folder", "model", "texture", ...): the info panel is remembered per kind. */
let panelKind = "folder";
export function setPanelKind(kind: string): void {
  panelKind = kind;
}

/**
 * Applies the saved panel state to the window: the `collapsed` (file tree) and `info-hidden`
 * (object info) classes on `main.split`, the splitter's fold arrow and every toggle button, so the
 * several controls for the same state never disagree.
 */
export function syncPanels(host: HTMLElement, tr: (key: Key) => string): void {
  const { side, info, header, zen } = panelState();
  // The header can only be hidden while the button that brings it back is on screen.
  const topbar = host.querySelector<HTMLElement>("header.topbar");
  if (topbar) topbar.hidden = header && host.querySelector(".navcluster, .header-fab") !== null;
  const fab = host.querySelector<HTMLElement>(".header-fab");
  if (fab) fab.hidden = !header;
  const main = host.querySelector("main.split");
  main?.classList.toggle("collapsed", side);
  main?.classList.toggle("info-hidden", info);
  main?.classList.toggle("zen", zen);
  for (const hd of host.querySelectorAll(".info-handle")) hd.textContent = info ? "\u2039" : "\u203A";
  const arrow = host.querySelector<HTMLButtonElement>(".split-toggle");
  const sideLabel = tr(side ? "sideExpand" : "sideCollapse");
  if (arrow) {
    arrow.textContent = side ? "\u203A" : "\u2039";
    arrow.title = sideLabel;
    arrow.setAttribute("aria-label", sideLabel);
  }
  host.querySelector(".splitter")?.setAttribute("aria-expanded", String(!side));
  const set = (act: string, pressed: boolean, label: string): void => {
    for (const b of host.querySelectorAll<HTMLButtonElement>(`[data-act="${act}"]`)) {
      b.classList.toggle("active", pressed);
      b.setAttribute("aria-pressed", String(pressed));
      b.title = label;
      b.setAttribute("aria-label", label);
    }
  };
  set("side", !side, sideLabel);
  set("info", !info, tr(info ? "infoShow" : "infoHide"));
  set("header", !header, tr(header ? "headerShow" : "headerHide"));
  set("zen", zen, tr(zen ? "zenOff" : "zenOn"));
  set("focus", side && info, tr(side && info ? "focusOff" : "focusOn"));
}

/** Changes the hidden state of the side panels and refreshes every control of it. */
export function setPanels(host: HTMLElement, tr: (key: Key) => string, change: { side?: boolean; info?: boolean; header?: boolean; zen?: boolean }): void {
  if (change.side !== undefined) save("adv.sideCollapsed", change.side ? "1" : "0");
  if (change.info !== undefined) save(`adv.infoHidden.${panelKind}`, change.info ? "1" : "0");
  if (change.zen !== undefined) save("adv.zen", change.zen ? "1" : "0");
  if (change.header !== undefined) save("adv.headerHidden", change.header ? "1" : "0");
  syncPanels(host, tr);
}

/** True fullscreen on F11; the ⛶ button in the header only maximizes the view area (see `buildTopbar`). */
export async function toggleFullscreen(): Promise<void> {
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    const win = getCurrentWindow();
    await win.setFullscreen(!(await win.isFullscreen()));
  } catch (e) {
    // A missing window permission fails silently otherwise; the message names the cause.
    console.error("fullscreen toggle failed:", e);
  }
}

/** Global keys: F11 toggles the real fullscreen. */
export function wireFullscreenKeys(): void {
  document.addEventListener("keydown", (e) => {
    if (e.key === "F11") {
      e.preventDefault();
      void toggleFullscreen();
    }
  });
}

/**
 * Maximizes the window on the first run and restores the remembered size later; remembers the
 * size and position when the window closes. Runs inside the desktop app only.
 */
export function restoreWindow(): void {
  if (!("__TAURI_INTERNALS__" in window)) return;
  void (async () => {
    try {
      const { getCurrentWindow } = await import("@tauri-apps/api/window");
      const win = getCurrentWindow();
      const w = Number(saved("adv.win.w"));
      const hh = Number(saved("adv.win.h"));
      const maximized = saved("adv.win.max") === "1";
      if (Number.isFinite(w) && Number.isFinite(hh) && w >= 800 && hh >= 500 && !maximized) {
        await win.setSize(new (await import("@tauri-apps/api/dpi")).LogicalSize(w, hh));
      } else {
        await win.maximize();
      }
      const remember = async (): Promise<void> => {
        try {
          const dpi = await import("@tauri-apps/api/dpi");
          const size = await win.innerSize();
          const scale = await win.scaleFactor();
          save("adv.win.w", String(Math.round(size.width / scale)));
          save("adv.win.h", String(Math.round(size.height / scale)));
          save("adv.win.max", String(await win.isMaximized()));
          void dpi;
        } catch {
          /* remembering the window size is a convenience */
        }
      };
      window.addEventListener("beforeunload", () => void remember());
      // `onCloseRequested` closes the window itself (through `destroy()`, which needs the
      // `core:window:allow-destroy` capability) once the handler returns, so the handler must
      // never hang: remembering the size gets half a second at most.
      await win.onCloseRequested(async () => {
        await Promise.race([remember(), new Promise<void>((resolve) => setTimeout(resolve, 500))]);
      });
    } catch {
      /* the window api may be unavailable; the default size still works */
    }
  })();
}

/** Draggable divider between the file list and the viewer; a click folds the list away. */
export function makeSplitter(ui: Pick<Ui, "host" | "tr">): HTMLElement {
  const MIN = 224;
  const MAX = 900;
  const savedWidth = Number(saved("adv.sideWidth"));
  let width = Number.isFinite(savedWidth) && savedWidth >= MIN && savedWidth <= MAX ? savedWidth : 360;
  const main = (): HTMLElement | null => ui.host.querySelector("main.split");
  const apply = (): void => {
    const m = main();
    if (!m) return;
    m.style.setProperty("--side-w", `${width}px`);
    syncPanels(ui.host, (k) => ui.tr(k));
  };
  const toggle = h("button", { class: "btn icon split-toggle", attrs: { type: "button" } });
  const bar = h("div", {
    class: "splitter",
    attrs: { role: "separator", "aria-orientation": "vertical", tabindex: "0", title: ui.tr("sideResize") },
  }, toggle);
  const setWidth = (w: number): void => {
    width = Math.min(MAX, Math.max(MIN, Math.round(w)));
    save("adv.sideWidth", String(width));
    apply();
  };
  const fold = (): void => {
    setPanels(ui.host, (k) => ui.tr(k), { side: !panelState().side });
  };
  toggle.addEventListener("click", (e) => {
    e.stopPropagation();
    fold();
  });
  toggle.addEventListener("pointerdown", (e) => e.stopPropagation());
  bar.addEventListener("dblclick", fold);
  bar.addEventListener("pointerdown", (e) => {
    if (panelState().side) return;
    e.preventDefault();
    bar.setPointerCapture(e.pointerId);
    const left = main()?.getBoundingClientRect().left ?? 0;
    const move = (ev: PointerEvent): void => setWidth(ev.clientX - left);
    const up = (): void => {
      bar.removeEventListener("pointermove", move);
      bar.removeEventListener("pointerup", up);
      bar.removeEventListener("pointercancel", up);
    };
    bar.addEventListener("pointermove", move);
    bar.addEventListener("pointerup", up);
    bar.addEventListener("pointercancel", up);
  });
  bar.addEventListener("keydown", (e) => {
    if (e.key === "ArrowLeft") setWidth(width - 24);
    else if (e.key === "ArrowRight") setWidth(width + 24);
    else if (e.key === "Enter" || e.key === " ") fold();
    else return;
    e.preventDefault();
  });
  queueMicrotask(apply);
  return bar;
}

/**
 * Play/pause, position, seek bar and volume for the dock. The bar is drawn by the page, so at the
 * end of a sound the filled part always reaches the thumb (the built-in bar of the web view did not).
 */
function dockControls(ui: Ui, audio: HTMLAudioElement): HTMLElement {
  const toggle = h("button", { class: "btn dock-toggle", text: "\u25B6", attrs: { type: "button", title: ui.tr("play"), "aria-label": ui.tr("play") } });
  const time = h("span", { class: "dock-time", text: "0:00 / 0:00" });
  const seek = h("input", { class: "dock-seek", attrs: { type: "range", min: "0", max: "0", step: "any", value: "0", "aria-label": ui.tr("seekLabel") } }) as HTMLInputElement;
  const vol = h("input", { class: "dock-vol", attrs: { type: "range", min: "0", max: "1", step: "0.05", value: String(audio.volume), "aria-label": ui.tr("volumeLabel") } }) as HTMLInputElement;
  const total = (): number => (Number.isFinite(audio.duration) ? audio.duration : 0);
  let dragging = false;
  const sync = (): void => {
    const end = audio.ended && total() > 0 ? total() : audio.currentTime;
    seek.max = String(total());
    if (!dragging) seek.value = String(end);
    time.textContent = `${formatDuration(end)} / ${formatDuration(total())}`;
    toggle.textContent = audio.paused ? "\u25B6" : "\u23F8";
    toggle.title = toggle.ariaLabel = ui.tr(audio.paused ? "play" : "pause");
  };
  for (const ev of ["timeupdate", "ended", "play", "pause", "loadedmetadata", "durationchange", "emptied"]) audio.addEventListener(ev, sync);
  toggle.addEventListener("click", () => void (audio.paused ? audio.play().catch(() => undefined) : audio.pause()));
  seek.addEventListener("input", () => {
    dragging = true;
    audio.currentTime = Number(seek.value);
  });
  seek.addEventListener("change", () => {
    dragging = false;
    sync();
  });
  vol.addEventListener("input", () => void (audio.volume = Number(vol.value)));
  audio.addEventListener("volumechange", () => void (vol.value = String(audio.muted ? 0 : audio.volume)));
  return h("div", { class: "dock-controls" }, toggle, time, seek, vol);
}

/** The sound player pinned to the bottom of the window, shared by every sound bank. */
export function makeDock(ui: Ui): { dock: HTMLDivElement; audio: HTMLAudioElement; title: HTMLElement; spinner: HTMLElement } {
  const audio = h("audio") as HTMLAudioElement;
  const title = h("span", { class: "dock-title" });
  const spinner = h("span", { class: "spinner small", attrs: { role: "status", hidden: "" } });
  const dock = h("div", { class: "dock", attrs: { hidden: "" } });
  const loopBox = h("input", { attrs: { type: "checkbox" } }) as HTMLInputElement;
  const loopText = h("span");
  const loop = h("label", { class: "loop" }, loopBox, loopText);
  const close = h("button", { class: "btn", text: "×", attrs: { type: "button" } });
  close.addEventListener("click", () => {
    audio.pause();
    dock.setAttribute("hidden", "");
  });
  audio.loop = false;
  loopBox.addEventListener("change", () => {
    audio.loop = loopBox.checked;
  });
  loopText.textContent = ui.tr("loop");
  close.setAttribute("title", ui.tr("closePlayer"));
  close.setAttribute("aria-label", ui.tr("closePlayer"));
  spinner.setAttribute("aria-label", ui.tr("audioLoading"));
  dock.replaceChildren(title, spinner, audio, dockControls(ui, audio), loop, close);
  return { dock, audio, title, spinner };
}

/** A small button in the top-right corner that brings the hidden header back; it works on every tab. */
export function headerFab(host: HTMLElement, tr: (key: Key) => string): HTMLButtonElement {
  const b = iconBtn("\u25BE", tr("headerShow"), "header");
  b.classList.add("header-fab");
  b.addEventListener("click", () => setPanels(host, tr, { header: false }));
  return b;
}
