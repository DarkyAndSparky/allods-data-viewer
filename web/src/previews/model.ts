import type { Api, ModelPart } from "../api";
import { h } from "../dom";
import { tf, type Key, type Lang } from "../i18n";
import type { ModelViewer } from "../viewer";

/** What the model preview controls need from the application. */
export interface ModelUi {
  readonly api: Api | null;
  readonly lang: Lang;
  /** The viewer of the model shown now; a control whose viewer was replaced stops. */
  isCurrent(viewer: ModelViewer): boolean;
  tr(key: Key): string;
  /** Reports a model-preview failure in the global red error notice. */
  reportError(message: string): void;
  /** Textures in the folder of a model and its sibling `Textures` folder (at most 300). */
  siblingTextures(modelPath: string): Promise<string[]>;
  /** Opens the "Parts and textures" panel; reports every change as a full assembly state. */
  partsPanel(
    path: string,
    changed: (state: { shown: Set<number>; textures: Map<number, string>; hires: boolean; fx: boolean }) => void,
  ): HTMLElement;
}

/** Adds the texture switch, the clip list and the play button to the model toolbar. */
export async function clipPicker(ui: ModelUi, path: string, viewer: ModelViewer, bar: HTMLElement): Promise<{ reset(): void } | null> {
  const api = ui.api;
  if (!api) return null;
  let clips: string[] = [];
  try {
    clips = await api.clips(path);
  } catch (e) {
    console.error(e);
  }
  if (!ui.isCurrent(viewer)) return null;
  const status = h("span", { class: "muted viewer-status", attrs: { role: "status", "aria-live": "polite" } });
  const tex = h("input", { attrs: { type: "checkbox", id: "texApply" } });
  const texSelect = h("select", { attrs: { "aria-label": ui.tr("texPick") } });
  texSelect.append(h("option", { text: ui.tr("texAuto"), attrs: { value: "" } }));
  const select = h("select", { attrs: { "aria-label": ui.tr("animClip") } });
  const play = h("button", { class: "btn", text: ui.tr("animPause"), attrs: { type: "button", disabled: "" } });
  const loop = h("input", { attrs: { type: "checkbox", id: "animLoop", checked: "" } });
  let paused = false;
  /** The choice made in the parts panel; null until the panel is opened. */
  let assembly: { shown: Set<number>; textures: Map<number, string>; hires: boolean; fx: boolean } | null = null;
  /** Shows the model the way the two switches ask: plain mesh, textured, animated, or both. */
  let latest = 0;
  const refresh = async (): Promise<void> => {
    // Several changes in a row (a click on each part) load one model each; only the last one is shown.
    const mine = ++latest;
    // A parse already in flight must not replace the next user selection while its data is loading.
    viewer.invalidateGlbLoads();
    paused = false;
    play.textContent = ui.tr("animPause");
    status.textContent = "";
    status.classList.remove("is-error");
    const clip = select.value === "" ? null : select.value;
    if (!tex.checked && clip === null) {
      viewer.stopAnimation();
      play.setAttribute("disabled", "");
      return;
    }
    status.textContent = ui.tr(tex.checked ? "texLoading" : "animLoading");
    try {
      const buf = tex.checked
        ? assembly !== null
          ? await api.assembledGlb(path, clip, {
              shown: [...assembly.shown].sort((a, b) => a - b),
              textures: Object.fromEntries(assembly.textures),
              hires: assembly.hires,
              fx: assembly.fx,
            })
          : await api.texturedGlb(path, clip, texSelect.value === "" ? null : texSelect.value)
        : await api.animatedGlb(path, clip ?? "");
      if (mine !== latest || !ui.isCurrent(viewer)) return;
      await viewer.playGlb(buf, tex.checked);
      if (mine !== latest) return;
      if (clip === null) play.setAttribute("disabled", "");
      else play.removeAttribute("disabled");
      status.textContent = "";
    } catch (e) {
      if (mine !== latest) return;
      if (tex.checked && viewer.hasGlb()) {
        // A choice that cannot be built (a bad texture) keeps the model that is on show, textures included.
        status.textContent = tf(ui.lang, "texFailed", { error: String(e) });
        status.classList.add("is-error");
        ui.reportError(status.textContent);
        return;
      }
      viewer.stopAnimation();
      play.setAttribute("disabled", "");
      if (tex.checked) {
        tex.checked = false;
        status.textContent = tf(ui.lang, "texFailed", { error: String(e) });
      } else {
        status.textContent = tf(ui.lang, "animFailed", { error: String(e) });
      }
      status.classList.add("is-error");
      ui.reportError(status.textContent);
    }
  };
  tex.addEventListener("change", () => void refresh());
  texSelect.addEventListener("change", () => {
    assembly = null;
    if (!tex.checked) tex.checked = true;
    void refresh();
  });
  bar.append(h("label", {}, tex, ui.tr("texApply")));
  const bones = h("input", { attrs: { type: "checkbox", id: "bones" } });
  bones.addEventListener("change", async () => {
    const mine = latest;
    try {
      if (bones.checked && !viewer.hasGlb()) {
        const buf = await api.texturedGlb(path, null, null);
        if (mine !== latest || !bones.checked || !ui.isCurrent(viewer)) return;
        await viewer.playGlb(buf, false);
        if (mine !== latest || !bones.checked || !ui.isCurrent(viewer)) return;
      }
      const n = viewer.setBones(bones.checked);
      status.textContent = bones.checked && n === 0 ? ui.tr("bonesNone") : "";
    } catch (e) {
      if (mine !== latest) return;
      bones.checked = false;
      status.textContent = `${ui.tr("bonesNone")}: ${String(e)}`;
      status.classList.add("is-error");
      ui.reportError(status.textContent);
      console.error(e);
    }
  });
  bar.append(h("label", {}, bones, ui.tr("bonesShow")));
  const onParts = (state: { shown: Set<number>; textures: Map<number, string>; hires: boolean; fx: boolean }): void => {
    assembly = state;
    if (!tex.checked) tex.checked = true;
    void refresh();
  };
  let parts = ui.partsPanel(path, onParts);
  bar.append(parts);
  // Textures lying next to the model (and in a sibling "Textures" folder): other skins of the
  // same model, or textures the database does not bind.
  void ui.siblingTextures(path).then((found) => {
    if (!ui.isCurrent(viewer) || found.length === 0) return;
    for (const t of found) {
      texSelect.append(h("option", { text: t.split("/").pop()?.replace(/\.\(Texture\)\.bin$/i, "") ?? t, attrs: { value: t } }));
    }
    bar.insertBefore(h("label", {}, ui.tr("texPick") + ": ", texSelect), status);
  });
  if (clips.length > 0) {
    select.append(h("option", { text: ui.tr("animNone"), attrs: { value: "" } }));
    for (const c of clips) {
      const name = (c.split("/").pop() ?? c).replace(/\.\(SkeletalAnimation\)\.bin$/i, "");
      select.append(h("option", { text: name, attrs: { value: c } }));
    }
    loop.addEventListener("change", () => viewer.setLoop(loop.checked));
    select.addEventListener("change", () => void refresh());
    play.addEventListener("click", () => {
      paused = !paused;
      viewer.setPaused(paused);
      play.textContent = ui.tr(paused ? "animPlay" : "animPause");
    });
    bar.append(h("label", {}, ui.tr("animClip") + ": ", select), play, h("label", {}, loop, ui.tr("animLoop")));
  }
  bar.append(status);
  return {
    /** Back to the plain mesh: no texture, no clip, a fresh parts panel, loop on. */
    reset: () => {
      tex.checked = false;
      texSelect.value = "";
      assembly = null;
      select.value = "";
      loop.checked = true;
      viewer.setLoop(true);
      bones.checked = false;
      viewer.setBones(false);
      const fresh = ui.partsPanel(path, onParts);
      parts.replaceWith(fresh);
      parts = fresh;
      void refresh();
    },
  };
}

/**
 * The "Parts and textures" panel: a list of the parts of the model with a switch and a texture
 * choice for each, and a switch for the sharp textures. It reports every change as a full state.
 */
export function partsPanel(
  ui: ModelUi,
  path: string,
  changed: (state: { shown: Set<number>; textures: Map<number, string>; hires: boolean; fx: boolean }) => void,
): HTMLElement {
  const api = ui.api;
  const box = h("details", { class: "parts" }, h("summary", { text: ui.tr("partsTitle") })) as HTMLDetailsElement;
  if (!api) return box;
  let loaded = false;
  box.addEventListener("toggle", () => {
    if (!box.open || loaded) return;
    loaded = true;
    void (async () => {
      let parts: ModelPart[] = [];
      try {
        parts = await api.modelParts(path);
      } catch (e) {
        console.error(e);
      }
      if (parts.length === 0) {
        box.append(h("p", { class: "muted", text: ui.tr("partsNone") }));
        return;
      }
      const state = {
        shown: new Set(parts.filter((p) => p.shown).map((p) => p.index)),
        textures: new Map<number, string>(),
        hires: true,
        fx: true,
      };
      const options = await ui.siblingTextures(path);
      const boxes: HTMLInputElement[] = [];
      const rows = parts.map((p) => {
        const check = h("input", { attrs: { type: "checkbox" } });
        check.checked = p.shown;
        check.addEventListener("change", () => {
          if (check.checked) state.shown.add(p.index);
          else state.shown.delete(p.index);
          changed(state);
        });
        boxes.push(check);
        const pick = h("select", { attrs: { "aria-label": ui.tr("texPick") } });
        const own = p.texture?.split("/").pop()?.replace(/\.\(Texture\)\.bin$/i, "") ?? "";
        pick.append(h("option", { text: own === "" ? ui.tr("texAuto") : `${own} (${ui.tr("partsDefault")})`, attrs: { value: "" } }));
        for (const t of options) {
          pick.append(h("option", { text: t.split("/").pop()?.replace(/\.\(Texture\)\.bin$/i, "") ?? t, attrs: { value: t } }));
        }
        pick.addEventListener("change", () => {
          if (pick.value === "") state.textures.delete(p.index);
          else state.textures.set(p.index, pick.value);
          changed(state);
        });
        return h("div", { class: "partrow" }, h("label", {}, check, p.name), pick);
      });
      const hires = h("input", { attrs: { type: "checkbox" } });
      hires.checked = true;
      hires.addEventListener("change", () => {
        state.hires = hires.checked;
        changed(state);
      });
      const setAll = (on: boolean): void => {
        state.shown = new Set(on ? parts.map((p) => p.index) : []);
        for (const b of boxes) b.checked = on;
        changed(state);
      };
      const all = h("button", { class: "btn", text: ui.tr("partsAll"), attrs: { type: "button" } });
      const none = h("button", { class: "btn", text: ui.tr("partsNothing"), attrs: { type: "button" } });
      all.addEventListener("click", () => setAll(true));
      none.addEventListener("click", () => setAll(false));
      const fxs = h("input", { attrs: { type: "checkbox" } });
      fxs.checked = true;
      fxs.addEventListener("change", () => {
        state.fx = fxs.checked;
        changed(state);
      });
      box.append(
        h("div", { class: "toolbar" }, h("label", {}, hires, ui.tr("partsHires")), h("label", {}, fxs, ui.tr("partsFx")), all, none),
        h("div", { class: "partlist" }, ...rows),
      );
      changed(state);
    })();
  });
  return box;
}

/** Texture files in the folder of a model and in its sibling `Textures` folder, at most 300. */
export async function siblingTextures(api: Api | null, modelPath: string): Promise<string[]> {
  if (!api) return [];
  const dir = modelPath.slice(0, modelPath.lastIndexOf("/"));
  const parent = dir.slice(0, dir.lastIndexOf("/"));
  const out: string[] = [];
  for (const d of [dir, `${dir}/Textures`, parent === "" ? "" : `${parent}/Textures`]) {
    if (d === "" || out.length >= 300) continue;
    try {
      for (const it of await api.listDir(d)) {
        if (it.kind === "texture" && !/\.hi\.bin$/i.test(it.name) && out.length < 300) out.push(`${d}/${it.name}`);
      }
    } catch {
      // the folder does not exist: nothing to add
    }
  }
  return out;
}
