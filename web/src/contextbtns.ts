import { h } from "./dom";
import type { Ui } from "./ctx";
import { showShips, type ShipsUi } from "./shipspanel";

const wired = new WeakSet<HTMLElement>();

/** The header buttons that depend on the client: Ships (only when the client has vessels) and Maps (a placeholder for the planned map viewer). */
export function contextButtons(tr: (key: "tabShips" | "tabMaps") => string): HTMLElement {
  const mk = (act: string, key: "tabShips" | "tabMaps"): HTMLButtonElement => h("button", { class: "tab ctx-tab", text: tr(key), attrs: { type: "button", "data-ctx": act, hidden: "" } });
  return h("div", { class: "ctx-btns" }, mk("ships", "tabShips"), mk("maps", "tabMaps"));
}

/** Shows the buttons for the client that was just opened; the Ships one only when it has ships. */
export async function refreshContext(ui: Ui): Promise<void> {
  const ships = ui.host.querySelector<HTMLButtonElement>('[data-ctx="ships"]');
  const maps = ui.host.querySelector<HTMLButtonElement>('[data-ctx="maps"]');
  if (!ships || !maps) return;
  if (!wired.has(ships)) {
    wired.add(ships);
    ships.addEventListener("click", () => {
      ui.host.querySelector<HTMLButtonElement>('[data-tab="view"]')?.click();
      showShips(ui as unknown as ShipsUi);
    });
    maps.addEventListener("click", () => {
      ui.host.querySelector<HTMLButtonElement>('[data-tab="view"]')?.click();
      ui.closeViewer();
      ui.view.replaceChildren(h("div", { class: "view-body" }, h("h2", { class: "file-title", text: ui.tr("tabMaps") }), h("p", { class: "muted", text: ui.tr("mapsSoon") })));
    });
  }
  maps.hidden = !ui.api;
  let count = 0;
  try { count = ui.api ? (await ui.api.vesselList()).length : 0; } catch { count = 0; }
  ships.hidden = count === 0;
}
