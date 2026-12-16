import pkg from "../package.json";
import { renderAbout } from "./about";
import thirdParty from "./third-party.json";
import type { Dialogs } from "./dialogs";
import { h } from "./dom";
import { commonPrefix } from "./paths";
import { t, type Key, type Lang } from "./i18n";
import type { Ui } from "./ctx";
import { save, saved } from "./state";

const REPO_URL = "https://github.com/DarkyAndSparky/allods-data-viewer";

/** What the top bar needs from the application. */
export interface TopbarUi {
  readonly host: HTMLElement;
  readonly api: Ui["api"];
  readonly dialogs: Dialogs | null;
  readonly lang: Lang;
  readonly base: string;
  tr(key: Key): string;
  open(path: string): Promise<void>;
  clearOpened(): void;
  /** Rebuilds the window after the language changes. */
  relanguage(lang: Lang): void;
}

/** The header: tabs, the path box with completion, the open buttons, language and About. */
export function buildTopbar(ui: TopbarUi, activeTab: "view" | "tools", setTab: (tab: "view" | "tools") => void): { top: HTMLElement; dialog: HTMLElement } {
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
  const openBtn = h("button", { class: "btn", text: ui.tr("open"), attrs: { type: "button" } });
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
  const folderBtn = h("button", { class: "btn", text: ui.tr("openFolder"), attrs: { type: "button" } });
  folderBtn.disabled = !ui.api || !ui.dialogs;
  folderBtn.addEventListener("click", async () => {
    const dir = await ui.dialogs?.pickFolder();
    if (dir) {
      input.value = dir;
      void ui.open(dir);
    }
  });
  const fileBtn = h("button", { class: "btn", text: ui.tr("openFile"), attrs: { type: "button" } });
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
  const clearBtn = h("button", {
    class: "btn",
    text: ui.tr("clearPath"),
    attrs: { type: "button", title: ui.tr("clearPathTip") },
  });
  clearBtn.disabled = !ui.api;
  clearBtn.addEventListener("click", () => {
    input.value = "";
    ui.clearOpened();
  });
  const langSel = h("select", { class: "lang", attrs: { "aria-label": ui.tr("language") } });
  for (const [code, label] of [["en", "English"], ["ru", "Русский"]] as const) {
    const o = h("option", { text: label, attrs: { value: code } });
    o.selected = code === lang;
    langSel.append(o);
  }
  // The colour theme: the person's own choice wins over the system preference
  // (the same rule as the language).
  const themeSel = h("select", { class: "theme", attrs: { "aria-label": ui.tr("themeLabel") } });
  const theme = saved("theme") ?? "system";
  for (const [code, key] of [["system", "themeSystem"], ["dark", "themeDark"], ["light", "themeLight"], ["contrast", "themeContrast"]] as const) {
    const o = h("option", { text: t(lang, key), attrs: { value: code } });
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
  const aboutBtn = h("button", { class: "btn", text: ui.tr("about"), attrs: { type: "button" } });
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

  const tab = (id: "view" | "tools", key: Key): HTMLElement => {
    const b = h("button", {
      class: `tab${activeTab === id ? " active" : ""}`,
      text: t(lang, key),
      attrs: { type: "button", role: "tab", "aria-selected": String(activeTab === id) },
    });
    b.addEventListener("click", () => setTab(id));
    return b;
  };
  // Maximizes the view area by folding the file tree away — the same state the splitter's own
  // fold arrow drives (`makeSplitter`), kept in sync here since the two controls share it.
  // This is a page-only "theater mode", not OS-level fullscreen: real window fullscreen (F11)
  // leaves this header exactly where it is, so a button right next to the tabs that instead made
  // the whole window fullscreen (and on some platforms along with it, the window's own
  // decorations) read to users as "the header disappeared" for no visible gain in viewing area.
  const fullBtn = h("button", {
    class: "btn",
    text: "⛶",
    attrs: { type: "button", title: t(lang, "fullscreenTip"), "aria-label": t(lang, "fullscreenTip") },
  });
  fullBtn.addEventListener("click", () => {
    const main = ui.host.querySelector("main.split");
    if (!main) return;
    const collapsed = !main.classList.contains("collapsed");
    main.classList.toggle("collapsed", collapsed);
    save("adv.sideCollapsed", collapsed ? "1" : "0");
    const splitToggle = ui.host.querySelector<HTMLButtonElement>(".split-toggle");
    const bar = ui.host.querySelector(".splitter");
    if (splitToggle) {
      splitToggle.textContent = collapsed ? "›" : "‹";
      const label = ui.tr(collapsed ? "sideExpand" : "sideCollapse");
      splitToggle.title = label;
      splitToggle.setAttribute("aria-label", label);
    }
    bar?.setAttribute("aria-expanded", String(!collapsed));
  });

  const top = h(
    "header",
    { class: "topbar" },
    h("div", { class: "tabs", attrs: { role: "tablist" } }, tab("view", "tabView"), tab("tools", "tabTools"), fullBtn),
    h("img", { attrs: { src: `${ui.base}icon.png`, alt: "" } }),
    h("span", { class: "title", text: "Allods Data Viewer" }),
    h("div", { class: "pathbox" }, input, suggest),
    openBtn,
    folderBtn,
    fileBtn,
    clearBtn,
    h("span", { class: "spring" }),
    themeSel,
    langSel,
    aboutBtn,
  );
  return { top, dialog };
}

/** True fullscreen on F11 (and the ⛶ button); `Esc` leaves it. */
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
      await win.onCloseRequested(() => remember());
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
  let collapsed = saved("adv.sideCollapsed") === "1";
  const main = (): HTMLElement | null => ui.host.querySelector("main.split");
  const apply = (): void => {
    const m = main();
    if (!m) return;
    m.style.setProperty("--side-w", `${width}px`);
    m.classList.toggle("collapsed", collapsed);
    toggle.textContent = collapsed ? "\u203A" : "\u2039";
    const label = ui.tr(collapsed ? "sideExpand" : "sideCollapse");
    toggle.title = label;
    toggle.setAttribute("aria-label", label);
    bar.setAttribute("aria-expanded", String(!collapsed));
  };
  const toggle = h("button", { class: "split-toggle", attrs: { type: "button" } });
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
    collapsed = !collapsed;
    save("adv.sideCollapsed", collapsed ? "1" : "0");
    apply();
  };
  toggle.addEventListener("click", (e) => {
    e.stopPropagation();
    fold();
  });
  toggle.addEventListener("pointerdown", (e) => e.stopPropagation());
  bar.addEventListener("dblclick", fold);
  bar.addEventListener("pointerdown", (e) => {
    if (collapsed) return;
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

/** The sound player pinned to the bottom of the window, shared by every sound bank. */
export function makeDock(ui: Ui): { dock: HTMLDivElement; audio: HTMLAudioElement; title: HTMLElement; spinner: HTMLElement } {
  const audio = h("audio", { attrs: { controls: "" } }) as HTMLAudioElement;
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
  dock.replaceChildren(title, spinner, audio, loop, close);
  return { dock, audio, title, spinner };
}
