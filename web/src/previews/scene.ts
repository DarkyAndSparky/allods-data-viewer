import { h } from "../dom";
import type { Key } from "../i18n";
import { save, saved } from "../state";
import {
  DEFAULT_SCENE,
  SCENE_BACKGROUNDS,
  type AxesMode,
  type GridMode,
  type ModelViewer,
  type SceneOptions,
} from "../viewer";

const KEY = "adv.scene";

const NUMBERS = [
  ["brightness", -100, 300],
  ["lightPower", 0, 400],
  ["lightAzimuth", -180, 180],
  ["lightElevation", -90, 90],
  ["floorPos", -200, 200],
  ["wallPos", -200, 200],
  ["floorSize", 20, 400],
  ["wallSize", 20, 400],
] as const;

/** The scene settings stored last time; anything unreadable falls back to the defaults. */
export function loadScene(): SceneOptions {
  const out: SceneOptions = { ...DEFAULT_SCENE };
  try {
    const raw: unknown = JSON.parse(saved(KEY) ?? "{}");
    const o = (typeof raw === "object" && raw !== null ? raw : {}) as Record<string, unknown>;
    if (typeof o.background === "string" && o.background in SCENE_BACKGROUNDS) out.background = o.background as SceneOptions["background"];
    if (o.axes === "off" || o.axes === "model" || o.axes === "corner") out.axes = o.axes;
    if (o.grid === "off" || o.grid === "floor" || o.grid === "wall" || o.grid === "both") out.grid = o.grid;
    for (const [name, lo, hi] of NUMBERS) {
      const x = o[name];
      if (typeof x === "number" && x >= lo && x <= hi) out[name] = x;
    }
    out.autoRotate = o.autoRotate === true;
    out.showLight = o.showLight === true;
  } catch {
    return { ...DEFAULT_SCENE };
  }
  return out;
}

const BG_KEYS: Record<keyof typeof SCENE_BACKGROUNDS, Key> = {
  dark: "bgDark",
  gray: "bgGray",
  light: "bgLight",
  black: "bgBlack",
};
const AXES_KEYS: [AxesMode, Key][] = [["off", "axesOff"], ["model", "axesModel"], ["corner", "axesCorner"]];
const GRID_KEYS: [GridMode, Key][] = [["off", "gridOff"], ["floor", "gridFloor"], ["wall", "gridWall"], ["both", "gridBoth"]];

/** The collapsible "Scene" panel under the model; `reset` returns it to the defaults. */
export function scenePanel(tr: (key: Key) => string, viewer: ModelViewer): { el: HTMLElement; reset: () => void } {
  let opts = loadScene();
  const refreshers: (() => void)[] = [];
  const apply = (): void => {
    save(KEY, JSON.stringify(opts));
    viewer.setScene(opts);
    for (const r of refreshers) r();
  };
  const select = <T extends string>(label: Key, pairs: [T, Key][], get: () => T, set: (v: T) => void): HTMLElement => {
    const sel = h("select", { attrs: { "aria-label": tr(label) } });
    for (const [value, key] of pairs) sel.append(h("option", { text: tr(key), attrs: { value } }));
    sel.addEventListener("change", () => {
      set(sel.value as T);
      apply();
    });
    refreshers.push(() => (sel.value = get()));
    return h("label", { class: "scene-row" }, h("span", { text: tr(label) }), sel);
  };
  const slider = (label: Key, name: (typeof NUMBERS)[number][0], step: number, unit: string, enabled: () => boolean = () => true): HTMLElement => {
    const [, lo, hi] = NUMBERS.find((n) => n[0] === name)!;
    const input = h("input", { attrs: { type: "range", min: String(lo), max: String(hi), step: String(step), "aria-label": tr(label) } });
    const value = h("span", { class: "muted scene-value" });
    input.addEventListener("input", () => {
      opts = { ...opts, [name]: Number(input.value) };
      apply();
    });
    refreshers.push(() => {
      input.value = String(opts[name]);
      input.disabled = !enabled();
      value.textContent = `${opts[name]}${unit}`;
    });
    return h("label", { class: "scene-row" }, h("span", { text: tr(label) }), input, value);
  };
  const rotate = h("input", { attrs: { type: "checkbox" } });
  rotate.addEventListener("change", () => {
    opts = { ...opts, autoRotate: rotate.checked };
    apply();
  });
  refreshers.push(() => (rotate.checked = opts.autoRotate));
  const showLight = h("input", { attrs: { type: "checkbox" } });
  showLight.addEventListener("change", () => {
    opts = { ...opts, showLight: showLight.checked };
    apply();
  });
  refreshers.push(() => (showLight.checked = opts.showLight));
  const floorOn = (): boolean => opts.grid === "floor" || opts.grid === "both";
  const wallOn = (): boolean => opts.grid === "wall" || opts.grid === "both";
  const bgPairs = (Object.keys(SCENE_BACKGROUNDS) as (keyof typeof SCENE_BACKGROUNDS)[]).map((k): [typeof k, Key] => [k, BG_KEYS[k]]);
  const el = h(
    "details",
    { class: "parts scene" },
    h("summary", { text: tr("sceneTitle") }),
    h(
      "div",
      { class: "scene-grid" },
      select("sceneBg", bgPairs, () => opts.background, (v) => (opts = { ...opts, background: v })),
      slider("sceneBrightness", "brightness", 10, "%"),
      slider("sceneLightPower", "lightPower", 10, "%"),
      slider("sceneLightAz", "lightAzimuth", 5, "°"),
      slider("sceneLightEl", "lightElevation", 5, "°"),
      h("label", { class: "scene-row" }, showLight, h("span", { text: tr("sceneShowLight") })),
      select("sceneAxes", AXES_KEYS, () => opts.axes, (v) => (opts = { ...opts, axes: v })),
      select("sceneGrid", GRID_KEYS, () => opts.grid, (v) => (opts = { ...opts, grid: v })),
      slider("sceneFloorPos", "floorPos", 5, "%", floorOn),
      slider("sceneFloorSize", "floorSize", 10, "%", floorOn),
      slider("sceneWallPos", "wallPos", 5, "%", wallOn),
      slider("sceneWallSize", "wallSize", 10, "%", wallOn),
      h("label", { class: "scene-row" }, rotate, h("span", { text: tr("sceneRotate") })),
    ),
  );
  apply();
  return {
    el,
    reset: () => {
      opts = { ...DEFAULT_SCENE };
      apply();
    },
  };
}
