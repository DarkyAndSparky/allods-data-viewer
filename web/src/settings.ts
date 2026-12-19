import { h } from "./dom";
import type { Key } from "./i18n";
import { stepZoom } from "./shortcuts";
import type { Ui } from "./ctx";

/** What can be cleared: the label key and the localStorage key it forgets. */
export const FORGETTABLE: [Key, string][] = [
  ["forgetRecent", "adv.recent"],
  ["forgetSearches", "adv.searchHistory"],
  ["forgetBookmarks", "adv.bookmarks"],
  ["forgetConsole", "tool.history"],
];

/** Removes one remembered list; storage may be unavailable, then there is nothing to remove. */
export function forget(key: string): void {
  try {
    localStorage.removeItem(key);
  } catch {
    /* nothing stored */
  }
}

/** The settings of the Tools tab: interface size and the remembered lists. Everything else is reset in the keys help (F1). */
export function settingsPanel(ui: Pick<Ui, "tr" | "notice">): HTMLElement {
  const note = (text: string): void => {
    ui.notice.textContent = text;
    ui.notice.hidden = false;
  };
  const btn = (text: string, run: () => void): HTMLElement => {
    const b = h("button", { class: "btn", text, attrs: { type: "button" } });
    b.addEventListener("click", run);
    return b;
  };
  const zoom = h(
    "div",
    { class: "tool-row" },
    h("span", { text: ui.tr("settingsZoom") }),
    btn("−", () => stepZoom(-1)),
    btn("100%", () => stepZoom(0)),
    btn("+", () => stepZoom(1)),
  );
  const lists = FORGETTABLE.map(([label, key]) =>
    h("div", { class: "tool-row" }, btn(ui.tr(label), () => {
      forget(key);
      note(ui.tr("settingsCleared"));
    })),
  );
  return h("details", { class: "parts" }, h("summary", {}, h("span", { text: ui.tr("settingsTitle") })), zoom, ...lists);
}
