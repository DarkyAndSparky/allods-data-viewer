import { h } from "./dom";
import type { Ui } from "./ctx";
import { toAppError } from "./api";
import { ModelViewer, VIEW_SIDES, type ViewSide } from "./viewer";
import { withExtension } from "./dialogs";
import { copyPng } from "./snapshot-copy";
import { showErrorNotice, showNotice } from "./notice";
import { iconBtn, panelState, setPanelKind, setPanels } from "./layout";
import { tf, type Key } from "./i18n";
import { loadScene, scenePanel } from "./previews/scene";
import { workDir } from "./workdir";

/** One part of an equipment item: what it is called, the slot it hangs on and its model. */
export interface ShipPart { name: string; slot: string | null; model: string | null }
/** The short name of a database file: `Solo/…/CannonHeavy2.(VesselItem).xdb` is `CannonHeavy2`. */
export function shortName(path: string): string {
  const last = path.split("/").pop() ?? path;
  return last.split(".(")[0]?.replace(/\.xdb$/i, "") ?? last;
}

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
export type ShipsUi = Pick<Ui, "tr" | "api" | "lang" | "notice" | "dialogs" | "host"> & Pick<Ui, "view" | "closeViewer" | "viewer" | "stopAudio" | "previewSeq" | "folderView" | "clearError">;

/**
 * Ctrl+Shift+V: composite ships, like any other preview: the list of ships and the 3D scene in the
 * middle with the viewer's switches, and the right panel with the composition (equipment items as
 * spoilers with their parts, grouped by class like the streams of a sound bank) and the scene
 * settings (paint job, animation, effects, bones).
 */
export function showShips(ui: ShipsUi): void {
  if (!ui.api) return;
  const api = ui.api;
  ui.previewSeq++;
  ui.folderView = null;
  ui.stopAudio();
  ui.closeViewer();
  ui.clearError();
  setPanelKind("ships");
  // Anything else shown later raises `previewSeq`; a build that ends after that must not touch the window.
  const shownAs = ui.previewSeq;
  const left = (): boolean => ui.previewSeq !== shownAs;
  let viewer: ModelViewer | null = null;
  let last: ArrayBuffer | null = null;
  const btn = (text: string, tip = ""): HTMLButtonElement => h("button", { class: "btn", text, attrs: { type: "button", title: tip } });
  const check = (label: string, on = false): [HTMLLabelElement, HTMLInputElement] => {
    const cb = h("input", { attrs: { type: "checkbox" } });
    cb.checked = on;
    return [h("label", { class: "ships-check" }, cb, ` ${label}`), cb];
  };
  const filter = h("input", { class: "proc-in ships-filter", attrs: { type: "text", placeholder: ui.tr("shipsFilter"), spellcheck: "false" } });
  const status = h("p", { class: "muted ships-status", attrs: { role: "status" } });
  const shipSel = h("select", { class: "ships-pick", attrs: { "aria-label": ui.tr("shipsTitle"), title: ui.tr("shipsTitle") } });
  const stage = h("div", { class: "stage" });
  const stageError = h("div", {
    class: "ships-stage-error viewer-stage-error",
    attrs: { role: "alert", hidden: "" },
  });
  const showStageError = (message: string): void => {
    if (viewer) {
      viewer.stopAnimation();
      viewer.setBones(false);
      viewer.setEffects(false);
    }
    const canvas = stage.querySelector("canvas");
    if (canvas) canvas.style.visibility = "hidden";
    stageError.replaceChildren(
      h("span", { class: "ships-stage-error-icon", text: "⚠", attrs: { "aria-hidden": "true" } }),
      h("span", { text: message }),
    );
    stageError.hidden = false;
  };
  const clearStageError = (): void => {
    stageError.hidden = true;
    const canvas = stage.querySelector("canvas");
    if (canvas) canvas.style.visibility = "visible";
  };
  stage.append(stageError);
  const title = h("h2", { class: "file-title", text: ui.tr("shipsTitle") });
  const sub = h("p", { class: "muted" });
  const compo = h("div", { class: "ships-compo" });
  const sceneBox = h("div", { class: "ships-scenebox" });
  const paintSel = h("select", { attrs: { "aria-label": ui.tr("shipsPaint"), title: ui.tr("shipsPaint") } });
  const animSel = h("select", { attrs: { "aria-label": ui.tr("shipsAnim"), title: ui.tr("shipsAnim") } });
  const [wireL, wire] = check(ui.tr("wireframe"));
  const [zupL, zup] = check(ui.tr("zUp"), true);
  const [flatL, flat] = check(ui.tr("flatShading"));
  const [fxL, fx] = check(ui.tr("shipsEffects"), true);
  const [bonesL, bones] = check(ui.tr("bonesShow"));
  const [texL, tex] = check(ui.tr("texApply"), true);
  const [loopL, loop] = check(ui.tr("animLoop"), true);
  const pause = btn(ui.tr("animPause"));
  let paused = false;
  const saveObj = btn(ui.tr("saveObj"));
  const workCopy = btn(ui.tr("workCopy"), ui.tr("workCopyTip"));
  const resetAll = btn(ui.tr("resetAll"), ui.tr("resetAllTip"));
  const sides = h("select", { attrs: { "aria-label": ui.tr("viewFrom"), title: ui.tr("viewFrom") } }, h("option", { text: ui.tr("viewFrom"), attrs: { value: "" } }));
  for (const v of VIEW_SIDES) sides.append(h("option", { text: ui.tr(`view_${v}`), attrs: { value: v } }));
  const reset = btn(ui.tr("resetView"));
  const shot = btn(ui.tr("screenshot"), ui.tr("screenshotTip"));
  const copyShot = btn(ui.tr("copyShot"), ui.tr("copyShotTip"));
  const saveGlb = btn(ui.tr("saveGlb"));
  const bar = h("div", { class: "toolbar compact ships-bar" }, filter, shipSel, wireL, zupL, flatL, sides, reset, resetAll, shot, copyShot, saveGlb, saveObj, workCopy);
  const sceneSwitches = h("div", { class: "ships-anim" });
  const exportItems = h("div", { class: "ships-export-items" });
  const exportMenu = h("details", { class: "ships-export" }, h("summary", { class: "btn", text: ui.tr("shipsExport") }), exportItems);
  exportItems.addEventListener("click", () => { exportMenu.open = false; });
  const scene = h("div", { class: "ships-scene" },
    h("label", {}, `${ui.tr("shipsPaint")} `, paintSel), h("label", {}, `${ui.tr("shipsAnim")} `, animSel), h("div", { class: "ships-anim" }, pause, loopL), fxL, bonesL, texL, sceneSwitches);
  // In a narrow window the bar keeps the ship, the view and its reset, so the 3D scene stays on screen:
  // saving and snapshots go into the Export menu, the view switches into the Scene section.
  const narrow = window.matchMedia?.("(max-width: 1100px)");
  const arrange = (): void => {
    if (narrow?.matches) {
      sceneSwitches.append(wireL, zupL, flatL, resetAll);
      exportItems.append(shot, copyShot, saveGlb, saveObj, workCopy);
      bar.append(filter, shipSel, sides, reset, exportMenu);
    } else {
      exportMenu.remove();
      bar.append(filter, shipSel, wireL, zupL, flatL, sides, reset, resetAll, shot, copyShot, saveGlb, saveObj, workCopy);
    }
  };
  arrange();
  const onWidth = (): void => {
    if (!bar.isConnected) narrow?.removeEventListener("change", onWidth);
    else arrange();
  };
  narrow?.addEventListener("change", onWidth);
  const center = h("div", { class: "ships-center" }, status, stage, sceneBox);
  center.hidden = true;
  const empty = h("p", { class: "muted", text: ui.tr("shipsPick") });
  let all: string[] = [];
  let ship: ShipInfo | null = null;
  let chosen = new Set<string>();
  let timer = 0;
  let busy = false;
  let assemblySeq = 0;
  let selectionSeq = 0;
  const fileFailure = (e: unknown): void => {
    const message = ui.tr("shipsFailed").replace("{error}", toAppError(e).detail);
    // File I/O failures must never hide or stop a healthy scene.
    showErrorNotice(ui.notice, message, ui.tr("close"));
  };
  const buildFailure = (e: unknown): void => {
    const message = ui.tr("shipsFailed").replace("{error}", toAppError(e).detail);
    status.textContent = message;
    status.classList.add("is-error");
    showStageError(message);
    showErrorNotice(ui.notice, message, ui.tr("close"));
  };
  const syncExportButtons = (): void => {
    const ready = Boolean(last && !busy);
    saveGlb.disabled = !ready;
    workCopy.disabled = !ready;
    saveObj.disabled = !viewer?.hasGlb() || busy;
  };
  syncExportButtons();
  const later = (): void => { window.clearTimeout(timer); timer = window.setTimeout(() => void assemble(), 250); };
  const drawCompo = (): void => {
    compo.replaceChildren();
    let lastCls: string | null = null;
    for (const i of ship?.items ?? []) {
      if (i.cls !== lastCls) { lastCls = i.cls; compo.append(h("div", { class: "ships-group", text: i.cls || "—" })); }
      const cb = h("input", { attrs: { type: "checkbox" } });
      cb.checked = chosen.has(i.name);
      cb.addEventListener("click", (e) => e.stopPropagation());
      cb.addEventListener("change", () => { if (cb.checked) chosen.add(i.name); else chosen.delete(i.name); later(); });
      const only = btn(ui.tr("shipsOnly"));
      only.addEventListener("click", (e) => { e.preventDefault(); e.stopPropagation(); chosen = chooseOnly(ship?.items ?? [], chosen, i.name); drawCompo(); later(); });
      const sum = h("summary", { class: "ships-item" }, cb, h("span", { class: "name", text: shortName(i.name), attrs: { title: i.name } }), h("span", { class: "muted", text: `${i.parts.length}` }), only);
      const body = h("div", { class: "ships-parts" });
      for (const p of i.parts) {
        body.append(h("div", { class: "ships-part", attrs: { title: p.model ?? "" } }, h("span", { text: shortName(p.name) }), h("span", { class: "muted", text: p.slot ? ` @ ${p.slot}` : "" }), h("span", { class: "muted", text: p.model ? ` — ${shortName(p.model)}` : "" })));
      }
      compo.append(h("details", { class: "ships-spoiler" }, sum, body));
    }
  };
  const assemble = async (): Promise<void> => {
    if (!ship) return;
    const request = ++assemblySeq;
    const vessel = ship.vessel;
    last = null;
    busy = true;
    syncExportButtons();
    status.classList.remove("is-error");
    status.textContent = ui.tr("shipsBuilding");
    try {
      const buf = await api.vesselGlb(vessel, [...chosen], paintSel.value === "" ? null : paintSel.value);
      if (left() || request !== assemblySeq || ship?.vessel !== vessel) return;
      if (!viewer) {
        try {
          viewer = new ModelViewer(stage, { positions: new Float32Array(9), uvs: new Float32Array(6), indices: new Uint32Array([0, 1, 2]), bounds: [-1, -1, -1, 1, 1, 1] });
        } catch {
          const message = ui.tr("shipsNoGl");
          status.textContent = message;
          showStageError(message);
          busy = false;
          syncExportButtons();
          showErrorNotice(ui.notice, message, ui.tr("close"));
          return;
        }
        ui.viewer = viewer;
        const v = viewer;
        v.setScene(loadScene());
        const sp = scenePanel((k) => ui.tr(k), v);
        sceneBox.replaceChildren(sp.el);
        reset.addEventListener("click", () => sp.reset());
        v.setZUp(true);
        wire.addEventListener("change", () => v.setWireframe(wire.checked));
        flat.addEventListener("change", () => v.setFlat(flat.checked));
        zup.addEventListener("change", () => v.setZUp(zup.checked));
        fx.addEventListener("change", () => v.setEffects(fx.checked));
        bones.addEventListener("change", () => { if (v.setBones(bones.checked) === 0 && bones.checked) status.textContent = ui.tr("bonesNone"); });
        tex.addEventListener("change", () => v.setTextures(tex.checked));
        loop.addEventListener("change", () => v.setLoop(loop.checked));
        pause.addEventListener("click", () => { paused = !paused; v.setPaused(paused); pause.classList.toggle("active", paused); });
        resetAll.addEventListener("click", () => {
          wire.checked = false; flat.checked = false; zup.checked = true; fx.checked = true; bones.checked = false; tex.checked = true; loop.checked = true;
          v.setWireframe(false); v.setFlat(false); v.setZUp(true); v.setEffects(true); v.setBones(false); v.setTextures(true); v.setLoop(true);
          paused = false; v.setPaused(false); pause.classList.remove("active");
          animSel.value = ""; v.playClip(null);
          if (paintSel.value !== "") { paintSel.value = ""; later(); }
          v.resetView();
        });
        saveObj.addEventListener("click", async () => {
          const exportName = shortName(ship?.vessel ?? "ship");
          const selection = selectionSeq;
          const text = v.exportObj();
          if (text === "") return;
          const dest = await ui.dialogs?.saveTo(withExtension(exportName, "obj"), [{ name: ui.tr("filterObj"), extensions: ["obj"] }]);
          if (!dest || selection !== selectionSeq) return;
          try { await api.saveScreenshot(dest, new TextEncoder().encode(text)); showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close")); } catch (e) { fileFailure(e); }
        });
        animSel.addEventListener("change", () => v.playClip(animSel.value === "" ? null : animSel.value));
        reset.addEventListener("click", () => v.resetView());
        sides.addEventListener("change", () => { if (sides.value !== "") v.viewFrom(sides.value as ViewSide); sides.value = ""; });
        copyShot.addEventListener("click", async () => {
          showNotice(ui.notice, ui.tr((await copyPng(await v.snapshotPng())) ? "copied" : "copyFailed"), ui.tr("close"));
        });
        shot.addEventListener("click", async () => {
          const dest = await ui.dialogs?.saveTo(withExtension(shortName(ship?.vessel ?? "ship"), "png"), [{ name: ui.tr("filterPng"), extensions: ["png"] }]);
          if (!dest) return;
          try { await api.saveScreenshot(dest, await v.snapshotPng()); showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close")); } catch (e) { fileFailure(e); }
        });
      }
      const keep = animSel.value;
      await viewer.playGlb(buf, true, true);
      if (left() || request !== assemblySeq || ship?.vessel !== vessel) return;
      last = buf;
      clearStageError();
      viewer.setEffects(fx.checked);
      if (bones.checked) viewer.setBones(true);
      viewer.setTextures(tex.checked);
      viewer.setLoop(loop.checked);
      animSel.replaceChildren(h("option", { text: ui.tr("shipsNoAnim"), attrs: { value: "" } }), ...viewer.clipNames().map((n) => h("option", { text: n, attrs: { value: n } })));
      if (viewer.clipNames().includes(keep)) { animSel.value = keep; viewer.playClip(keep); }
      status.textContent = "";
      busy = false;
      syncExportButtons();
    } catch (e) {
      if (left() || request !== assemblySeq || ship?.vessel !== vessel) return;
      console.error(e);
      last = null;
      busy = false;
      syncExportButtons();
      buildFailure(e);
    }
  };
  saveGlb.addEventListener("click", async () => {
    const buffer = last;
    const vesselName = ship?.vessel;
    const selection = selectionSeq;
    if (!buffer || !vesselName || busy) return;
    const dest = await ui.dialogs?.saveTo(withExtension(shortName(vesselName), "glb"), [{ name: ui.tr("filterGlb"), extensions: ["glb"] }]);
    if (!dest || selection !== selectionSeq) return;
    try { await api.saveScreenshot(dest, new Uint8Array(buffer)); showNotice(ui.notice, tf(ui.lang, "saved", { path: dest }), ui.tr("close")); } catch (e) { fileFailure(e); }
  });
  workCopy.addEventListener("click", async () => {
    if (!last || !ship) return;
    const dir = workDir();
    if (dir === "") return showNotice(ui.notice, ui.tr("workNeed"), ui.tr("close"));
    const dest = `${dir.replace(/[\\/]+$/, "")}/${shortName(ship.vessel)}_${Date.now()}.glb`;
    try { await api.saveScreenshot(dest, new Uint8Array(last)); showNotice(ui.notice, tf(ui.lang, "workCopied", { path: dest }), ui.tr("close")); } catch (e) { fileFailure(e); }
  });
  const choose = async (name: string): Promise<void> => {
    const request = ++selectionSeq;
    ++assemblySeq;
    ship = null;
    last = null;
    busy = true;
    // Invalidate a GLTF parse already in progress before requesting the next vessel.
    viewer?.stopAnimation();
    title.textContent = ui.tr("shipsTitle");
    sub.textContent = "";
    compo.replaceChildren();
    paintSel.replaceChildren(h("option", { text: ui.tr("shipsOwnPaint"), attrs: { value: "" } }));
    animSel.replaceChildren(h("option", { text: ui.tr("shipsNoAnim"), attrs: { value: "" } }));
    center.hidden = false;
    empty.hidden = true;
    clearStageError();
    status.textContent = ui.tr("loading");
    syncExportButtons();
    try {
      const parsed = parseShip(await api.vesselJson(name));
      if (request !== selectionSeq) return;
      if (!parsed.vessel) throw new Error("The vessel document has no vessel name");
      ship = parsed;
    } catch (e) {
      if (request !== selectionSeq) return;
      busy = false;
      syncExportButtons();
      buildFailure(e);
      return;
    }
    busy = false;
    chosen = new Set(ship.items.map((i) => i.name));
    title.textContent = shortName(name);
    sub.textContent = ui.tr("shipsSummary").replace("{items}", String(ship.items.length)).replace("{parts}", String(ship.items.reduce((n, i) => n + i.parts.length, 0)));
    paintSel.replaceChildren(h("option", { text: ui.tr("shipsOwnPaint"), attrs: { value: "" } }), ...ship.paints.map((p) => h("option", { text: p, attrs: { value: p } })));
    center.hidden = false;
    empty.hidden = true;
    drawCompo();
    await assemble();
  };
  const draw = (): void => {
    const q = filter.value.trim().toLowerCase();
    const names = all.filter((n) => q === "" || n.toLowerCase().includes(q) || n === shipSel.value);
    shipSel.replaceChildren(h("option", { text: ui.tr("shipsPick"), attrs: { value: "" } }), ...names.map((n) => h("option", { text: shortName(n), attrs: { value: n, title: n } })));
    if (ship) shipSel.value = ship.vessel;
    if (all.length === 0) status.textContent = ui.tr("shipsNone");
  };
  shipSel.addEventListener("change", () => { if (shipSel.value !== "") void choose(shipSel.value); });
  paintSel.addEventListener("change", later);
  filter.addEventListener("input", draw);
  const middle = h("div", { class: "view-body preview-workspace ships-view" }, bar, empty, center);
  const section = (key: Key, open: boolean, ...kids: HTMLElement[]): HTMLElement => {
    const d = h("details", { class: "info-section" }, h("summary", { text: ui.tr(key) }), h("div", { class: "info-body" }, ...kids));
    d.open = open;
    return d;
  };
  const info = h("aside", { class: "infopanel" }, title, sub, section("shipsScene", true, scene), section("shipsItems", true, compo));
  const handle = iconBtn("\u203A", ui.tr("infoHide"), "info");
  handle.classList.add("info-handle");
  handle.addEventListener("click", () => setPanels(ui.host, (k) => ui.tr(k), { info: !panelState().info }));
  ui.view.replaceChildren(h("div", { class: "view-split" }, middle, info, handle));
  void (async () => {
    try { all = await api.vesselList(); } catch (e) { buildFailure(e); return; }
    draw();
  })();
}
