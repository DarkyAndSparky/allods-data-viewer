import { h } from "./dom";
import type { Ui } from "./ctx";
import { toAppError } from "./api";
import { ModelViewer } from "./viewer";

/** One part of an equipment item: what it is called, the slot it hangs on and its model. */
export interface ShipPart { name: string; slot: string | null; model: string | null }
/** One equipment item of a ship (a hull variant, a cannon set, an engine, sails…). */
export interface ShipItem { name: string; cls: string; parts: ShipPart[]; states: string[] }
/** What the panel needs of `adv vessel <client> <name> --json`. */
export interface ShipInfo { vessel: string; items: ShipItem[]; paints: string[] }

/** Reads the JSON document of `adv vessel … --json`; anything that is not that document gives an empty ship. */
export function parseShip(text: string): ShipInfo {
  type Raw = { vessel?: string; equipment?: Array<{ name?: string; class?: string | null; components?: Array<{ name?: string; attach?: { slot?: string | null; model?: { geometry?: string } | null } | null; states?: Array<{ name?: string }> }> }> };
  let doc: Raw = {};
  try { doc = JSON.parse(text) as Raw; } catch { return { vessel: "", items: [], paints: [] }; }
  const paints = new Set<string>();
  const items = (doc.equipment ?? []).map((i): ShipItem => {
    const states = new Set<string>();
    const parts = (i.components ?? []).map((c): ShipPart => {
      for (const s of c.states ?? []) if (s.name) { states.add(s.name); paints.add(s.name); }
      return { name: c.name ?? "", slot: c.attach?.slot ?? null, model: c.attach?.model?.geometry ?? null };
    });
    return { name: i.name ?? "", cls: i.class ?? "", parts, states: [...states] };
  });
  return { vessel: doc.vessel ?? "", items, paints: [...paints].sort() };
}

/** The items to assemble when `only` is asked for: the item alone among the items of its class. */
export function chooseOnly(items: ShipItem[], chosen: Set<string>, only: string): Set<string> {
  const cls = items.find((i) => i.name === only)?.cls ?? "";
  const next = new Set(chosen);
  for (const i of items) if (i.cls === cls) next.delete(i.name);
  next.add(only);
  return next;
}

let box: HTMLDialogElement | null = null;

/**
 * Ctrl+Shift+V: composite ships. The list comes from `adv vessel`, a ship from `--json`; the
 * equipment and the paint job are chosen in lists and the model is assembled in 3D from the same
 * code as `adv vessel <client> <name> --glb`.
 */
export function showShipsPanel(ui: Pick<Ui, "host" | "tr" | "api">): void {
  if (!ui.api) return;
  const api = ui.api;
  box?.remove();
  let viewer: ModelViewer | null = null;
  const filter = h("input", { class: "proc-in", attrs: { type: "text", placeholder: ui.tr("shipsFilter"), spellcheck: "false" } });
  const status = h("p", { class: "muted", attrs: { role: "status" } });
  const list = h("div", { class: "hit-list proc-list" });
  const itemsBox = h("div", { class: "ships-items" });
  const partsOut = h("pre", { class: "proc-out" });
  const paintSel = h("select", { attrs: { "aria-label": ui.tr("shipsPaint") } });
  const build = h("button", { class: "btn", text: ui.tr("shipsBuild"), attrs: { type: "button" } });
  const stage = h("div", { class: "ships-view" });
  const form = h("div", { class: "prop-form" }, h("span", { text: ui.tr("shipsPaint") }), paintSel, build);
  const detail = h("div");
  detail.hidden = true;
  let all: string[] = [];
  let ship: ShipInfo | null = null;
  let chosen = new Set<string>();
  let timer = 0;
  const fail = (e: unknown): void => { status.textContent = ui.tr("shipsFailed").replace("{error}", toAppError(e).detail); };
  const showParts = (): void => {
    const lines: string[] = [];
    for (const i of ship?.items ?? []) {
      if (!chosen.has(i.name)) continue;
      lines.push(`${i.name}${i.cls ? ` [${i.cls}]` : ""}`);
      for (const p of i.parts) lines.push(`  ${p.name}${p.slot ? ` @ ${p.slot}` : ""}${p.model ? ` — ${p.model}` : ""}`);
    }
    partsOut.textContent = lines.join("\n");
  };
  const assemble = async (): Promise<void> => {
    if (!ship) return;
    showParts();
    status.textContent = ui.tr("shipsBuilding");
    try {
      const buf = await api.vesselGlb(ship.vessel, [...chosen], paintSel.value === "" ? null : paintSel.value);
      if (!viewer) {
        try {
          viewer = new ModelViewer(stage, { positions: new Float32Array(9), uvs: new Float32Array(6), indices: new Uint32Array([0, 1, 2]), bounds: [-1, -1, -1, 1, 1, 1] });
        } catch {
          status.textContent = ui.tr("shipsNoGl");
          return;
        }
      }
      await viewer.playGlb(buf, true, true);
      status.textContent = "";
    } catch (e) {
      fail(e);
    }
  };
  const later = (): void => { window.clearTimeout(timer); timer = window.setTimeout(() => void assemble(), 250); };
  const drawItems = (): void => {
    itemsBox.replaceChildren();
    let last: string | null = null;
    for (const i of ship?.items ?? []) {
      if (i.cls !== last) { last = i.cls; itemsBox.append(h("div", { class: "ships-group", text: i.cls || "—" })); }
      const cb = h("input", { attrs: { type: "checkbox" } });
      cb.checked = chosen.has(i.name);
      cb.addEventListener("change", () => { if (cb.checked) chosen.add(i.name); else chosen.delete(i.name); later(); });
      const only = h("button", { class: "btn", text: ui.tr("shipsOnly"), attrs: { type: "button" } });
      only.addEventListener("click", () => { chosen = chooseOnly(ship?.items ?? [], chosen, i.name); drawItems(); later(); });
      itemsBox.append(h("div", { class: "ships-row" }, h("label", {}, cb, h("span", { text: ` ${i.name}` })), only));
    }
  };
  const choose = async (name: string): Promise<void> => {
    status.textContent = ui.tr("loading");
    try {
      ship = parseShip(await api.vesselJson(name));
    } catch (e) { fail(e); return; }
    chosen = new Set(ship.items.map((i) => i.name));
    paintSel.replaceChildren(h("option", { text: ui.tr("shipsOwnPaint"), attrs: { value: "" } }), ...ship.paints.map((p) => h("option", { text: p, attrs: { value: p } })));
    detail.hidden = false;
    drawItems();
    await assemble();
  };
  const draw = (): void => {
    const q = filter.value.trim().toLowerCase();
    const names = all.filter((n) => q === "" || n.toLowerCase().includes(q));
    status.textContent = all.length === 0 ? ui.tr("shipsNone") : ui.tr("shipsCount").replace("{n}", String(names.length));
    list.replaceChildren(...names.map((n) => {
      const b = h("button", { class: "node file", attrs: { type: "button" } }, h("span", { class: "name", text: n }));
      b.addEventListener("click", () => void choose(n));
      return b;
    }));
  };
  build.addEventListener("click", () => void assemble());
  paintSel.addEventListener("change", later);
  filter.addEventListener("input", draw);
  detail.append(form, h("h3", { text: ui.tr("shipsItems") }), itemsBox, stage, h("h3", { text: ui.tr("shipsParts") }), partsOut);
  const dialog = h("dialog", { class: "quick" }, h("h2", { text: ui.tr("shipsTitle") }), h("p", { class: "muted", text: ui.tr("shipsNote") }), filter, status, list, detail);
  dialog.addEventListener("click", (e) => { if (e.target === dialog) dialog.close(); });
  dialog.addEventListener("close", () => { window.clearTimeout(timer); viewer?.dispose(); viewer = null; dialog.remove(); });
  ui.host.append(dialog);
  box = dialog;
  dialog.showModal();
  filter.focus();
  void (async () => {
    status.textContent = ui.tr("loading");
    try { all = await api.vesselList(); } catch (e) { fail(e); return; }
    draw();
  })();
}
