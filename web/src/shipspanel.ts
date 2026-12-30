import { h } from "./dom";
import type { Ui } from "./ctx";
import { toAppError } from "./api";
import { ModelViewer, VIEW_SIDES, type ViewSide } from "./viewer";
import { withExtension } from "./dialogs";
import { copyPng } from "./snapshot-copy";
import { showNotice } from "./notice";
import { setPanelKind } from "./layout";
import { tf } from "./i18n";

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

/** What the ships view needs of the application window. */
export type ShipsUi = Pick<Ui, "tr" | "api" | "lang" | "notice" | "dialogs"> & Pick<Ui, "view" | "closeViewer" | "viewer" | "stopAudio" | "previewSeq" | "folderView" | "clearError">;

/**
 * Ctrl+Shift+V: composite ships, in the main area like any other view (not a floating window).
 * The list comes from the database, the equipment and the paint job are chosen in lists and the
 * model is assembled in the same 3D viewer the model preview uses, with the same switches.
 */
export function showShips(ui: ShipsUi): void {
  if (!ui.api) return;
  const api = ui.api;
  ui.previewSeq++;
  ui.folderView = null;
  ui.stopAudio();
  ui.closeViewer();
  ui.clearError();
  setPanelKind("model");
  let viewer: ModelViewer | null = null;
  let last: ArrayBuffer | null = null;
  const filter = h("input", { class: "proc-in", attrs: { type: "text", placeholder: ui.tr("shipsFilter"), spellcheck: "false" } });
  const status = h("p", { class: "muted", attrs: { role: "status" } });
  const list = h("div", { class: "ships-list" });
  const itemsBox = h("div", { class: "ships-items" });
  const partsOut = h("pre", { class: "proc-out" });
  const paintSel = h("select", { attrs: { "aria-label": ui.tr("shipsPaint"), title: ui.tr("shipsPaint") } });
  const stage = h("div", { class: "stage" });
  const title = h("h2", { class: "file-title" });
  const wire = h("input", { attrs: { type: "checkbox" } });
  const zup = h("input", { attrs: { type: "checkbox" } });
  const flat = h("input", { attrs: { type: "checkbox" } });
  const sides = h("select", { attrs: { "aria-label": ui.tr("viewFrom"), title: ui.tr("viewFrom") } }, h("option", { text: ui.tr("viewFrom"), attrs: { value: "" } }));
  for (const v of VIEW_SIDES) sides.append(h("option", { text: ui.tr(`view_${v}`), attrs: { value: v } }));
  const btn = (text: string, tip = ""): HTMLButtonElement => h("button", { class: "btn", text, attrs: { type: "button", title: tip } });
  const reset = btn(ui.tr("resetView"));
  const shot = btn(ui.tr("screenshot"), ui.tr("screenshotTip"));
  const copyShot = btn(ui.tr("copyShot"), ui.tr("copyShotTip"));
  const saveGlb = btn(ui.tr("saveGlb"));
  const bar = h("div", { class: "toolbar" }, h("label", {}, wire, ui.tr("wireframe")), h("label", {}, zup, ui.tr("zUp")), h("label", {}, flat, ui.tr("flatShading")), sides, paintSel, reset, shot, copyShot, saveGlb);
  const detail = h("div", { class: "ships-detail" }, title, bar, stage, h("h3", { text: ui.tr("shipsItems") }), itemsBox, h("h3", { text: ui.tr("shipsParts") }), partsOut);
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
      last = buf;
      if (!viewer) {
        try {
          viewer = new ModelViewer(stage, { positions: new Float32Array(9), uvs: new Float32Array(6), indices: new Uint32Array([0, 1, 2]), bounds: [-1, -1, -1, 1, 1, 1] });
        } catch {
          status.textContent = ui.tr("shipsNoGl");
          return;
        }
        ui.viewer = viewer;
        const v = viewer;
        wire.addEventListener("change", () => v.setWireframe(wire.checked));
        flat.addEventListener("change", () => v.setFlat(flat.checked));
        zup.addEventListener("change", () => v.setZUp(zup.checked));
        reset.addEventListener("click", () => v.resetView());
        sides.addEventListener("change", () => { if (sides.value !== "") v.viewFrom(sides.value as ViewSide); sides.value = ""; });
        copyShot.addEventListener("click", async () => {
          showNotice(ui.notice, ui.tr((await copyPng(await v.snapshotPng())) ? "copied" : "copyFailed"), ui.tr("close"));
        });
        shot.addEventListener("click", async () => {
          const dest = await ui.dialogs?.saveTo(withExtension(ship?.vessel.split("/").pop()?.split(".")[0] ?? "ship", "png"), [{ name: ui.tr("filterPng"), extensions: ["png"] }]);
          if (!dest) return;
          try { await api.saveScreenshot(dest, await v.snapshotPng()); showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close")); } catch (e) { fail(e); }
        });
      }
      await viewer.playGlb(buf, true, true);
      status.textContent = "";
    } catch (e) {
      fail(e);
    }
  };
  saveGlb.addEventListener("click", async () => {
    if (!last || !ship) return;
    const dest = await ui.dialogs?.saveTo(withExtension(ship.vessel.split("/").pop()?.split(".")[0] ?? "ship", "glb"), [{ name: ui.tr("filterGlb"), extensions: ["glb"] }]);
    if (!dest) return;
    try { await api.saveScreenshot(dest, new Uint8Array(last)); showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close")); } catch (e) { fail(e); }
  });
  const later = (): void => { window.clearTimeout(timer); timer = window.setTimeout(() => void assemble(), 250); };
  const drawItems = (): void => {
    itemsBox.replaceChildren();
    let lastCls: string | null = null;
    for (const i of ship?.items ?? []) {
      if (i.cls !== lastCls) { lastCls = i.cls; itemsBox.append(h("div", { class: "ships-group", text: i.cls || "—" })); }
      const cb = h("input", { attrs: { type: "checkbox" } });
      cb.checked = chosen.has(i.name);
      cb.addEventListener("change", () => { if (cb.checked) chosen.add(i.name); else chosen.delete(i.name); later(); });
      const only = btn(ui.tr("shipsOnly"));
      only.addEventListener("click", () => { chosen = chooseOnly(ship?.items ?? [], chosen, i.name); drawItems(); later(); });
      itemsBox.append(h("div", { class: "ships-row" }, h("label", {}, cb, h("span", { text: ` ${i.name}` })), only));
    }
  };
  const choose = async (name: string): Promise<void> => {
    status.textContent = ui.tr("loading");
    try { ship = parseShip(await api.vesselJson(name)); } catch (e) { fail(e); return; }
    chosen = new Set(ship.items.map((i) => i.name));
    title.textContent = name.split("/").pop()?.split(".")[0] ?? name;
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
      const b = h("button", { class: "node file", attrs: { type: "button" } }, h("span", { class: "name", text: n.split("/").pop()?.split(".")[0] ?? n }));
      b.title = n;
      b.addEventListener("click", () => void choose(n));
      return b;
    }));
  };
  paintSel.addEventListener("change", later);
  filter.addEventListener("input", draw);
  const side = h("div", { class: "ships-side" }, h("h2", { text: ui.tr("shipsTitle") }), h("p", { class: "muted", text: ui.tr("shipsNote") }), filter, status, list);
  ui.view.replaceChildren(h("div", { class: "ships-layout model fill" }, side, detail));
  filter.focus();
  void (async () => {
    status.textContent = ui.tr("loading");
    try { all = await api.vesselList(); } catch (e) { fail(e); return; }
    draw();
  })();
}
