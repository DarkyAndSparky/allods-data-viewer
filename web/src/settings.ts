import { showNotice } from "./notice";
import { h } from "./dom";
import type { Key } from "./i18n";
import { hiDpiZoom, setZoom, storedZoom, ZOOMS } from "./shortcuts";
import { PAGE_SIZE, PAGE_SIZES, setPageSize } from "./paging";
import { save, saved } from "./state";
import type { Ui } from "./ctx";

/** What can be cleared: the label key and the localStorage key it forgets. */
export const FORGETTABLE: [Key, string, Key][] = [
  ["forgetRecent", "adv.recent", "clearedRecent"],
  ["forgetSearches", "adv.searchHistory", "clearedSearches"],
  ["forgetBookmarks", "adv.bookmarks", "clearedBookmarks"],
  ["forgetConsole", "tool.history", "clearedConsole"],
];

/** Removes one remembered list; storage may be unavailable, then there is nothing to remove. */
export function forget(key: string): void {
  try {
    localStorage.removeItem(key);
  } catch {
    /* nothing stored */
  }
}

/** The window of the settings: interface (language, theme, size), lists, remembered data and the full reset. */
export function showSettings(ui: Pick<Ui, "host" | "tr" | "notice" | "lang"> & { relanguage(lang: Ui["lang"]): void }): void {
  ui.host.querySelector("dialog.settings")?.remove();
  const note = (text: string): void => showNotice(ui.notice, text, ui.tr("close"));
  const btn = (text: string, run: () => void): HTMLElement => {
    const b = h("button", { class: "btn", text, attrs: { type: "button" } });
    b.addEventListener("click", run);
    return b;
  };
  const row = (label: string, ...kids: HTMLElement[]): HTMLElement => h("div", { class: "tool-row" }, h("span", { text: label }), ...kids);
  const select = (label: string, options: [string, string][], value: string, onChange: (v: string) => void): HTMLElement => {
    const sel = h("select", { attrs: { "aria-label": label } }, ...options.map(([v, text]) => h("option", { text, attrs: { value: v } }))) as HTMLSelectElement;
    sel.value = value;
    sel.addEventListener("change", () => onChange(sel.value));
    return sel;
  };
  const zoomSel = h("select", { attrs: { "aria-label": ui.tr("settingsZoom") } }) as HTMLSelectElement;
  const zoomPick = (label: string): HTMLElement => {
    const now = storedZoom();
    const sizes = [...new Set([...ZOOMS, now])].sort((x, y) => x - y);
    zoomSel.setAttribute("aria-label", label);
    zoomSel.replaceChildren(...sizes.map((z) => h("option", { text: `${Math.round(z * 100)}%`, attrs: { value: String(z) } })));
    zoomSel.value = String(now);
    zoomSel.addEventListener("change", () => setZoom(Number(zoomSel.value)));
    return zoomSel;
  };
  const themes: [string, string][] = [["system", ui.tr("themeSystem")], ["dark", ui.tr("themeDark")], ["light", ui.tr("themeLight")], ["contrast", ui.tr("themeContrast")]];
  const interfaceRows = [
    row(ui.tr("language"), select(ui.tr("language"), [["en", "English"], ["ru", "Русский"]], ui.lang, (v) => {
      dialog.close();
      ui.relanguage(v === "ru" ? "ru" : "en");
    })),
    row(ui.tr("themeLabel"), select(ui.tr("themeLabel"), themes, saved("theme") ?? "system", (v) => {
      save("theme", v);
      if (v === "system") delete document.documentElement.dataset.theme;
      else document.documentElement.dataset.theme = v;
    })),
    row(ui.tr("settingsZoom"), zoomPick(ui.tr("settingsZoom")), btn(ui.tr("settingsHiDpi"), () => {
      setZoom(hiDpiZoom());
      zoomSel.value = String(storedZoom());
      note(ui.tr("settingsHiDpiDone"));
    })),
  ];
  const listRows = [
    row(ui.tr("settingsPageSize"), select(ui.tr("settingsPageSize"), PAGE_SIZES.map((n) => [String(n), n === 0 ? ui.tr("settingsPageAll") : String(n)]), String(PAGE_SIZE), (v) => {
      setPageSize(Number(v));
      note(ui.tr("settingsPageSizeHint"));
    })),
    h("p", { class: "muted", text: ui.tr("settingsPageSizeHint") }),
  ];
  const memoryRows = FORGETTABLE.map(([label, key, done]) =>
    h("div", { class: "tool-row" }, btn(ui.tr(label), () => {
      forget(key);
      note(ui.tr(done));
    })),
  );
  const reset = btn(ui.tr("resetSettings"), () => {
    if (reset.dataset.armed !== "1") {
      reset.dataset.armed = "1";
      reset.textContent = ui.tr("resetSettingsSure");
      return;
    }
    try {
      localStorage.clear();
    } catch {
      /* storage may be blocked; nothing to reset then */
    }
    location.reload();
  });
  reset.title = ui.tr("resetSettingsTip");
  const close = btn(ui.tr("close"), () => dialog.close());
  const dialog = h(
    "dialog",
    { class: "settings", attrs: { "aria-labelledby": "settings-title" } },
    h("h2", { text: ui.tr("settingsTitle"), attrs: { id: "settings-title" } }),
    h("h3", { text: ui.tr("settingsInterface") }),
    ...interfaceRows,
    h("h3", { text: ui.tr("settingsLists") }),
    ...listRows,
    h("h3", { text: ui.tr("settingsMemory") }),
    ...memoryRows,
    h("div", { class: "toolbar" }, reset, close),
  ) as HTMLDialogElement;
  dialog.addEventListener("click", (e) => {
    if (e.target === dialog) dialog.close();
  });
  dialog.addEventListener("close", () => dialog.remove());
  ui.host.append(dialog);
  dialog.showModal();
}
