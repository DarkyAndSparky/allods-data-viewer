import { h } from "../dom";
import type { Key } from "../i18n";
import { save, saved } from "../state";
import { DEFAULT_SCENE, SCENE_BACKGROUNDS, type ModelViewer, type SceneOptions } from "../viewer";

const KEY = "adv.scene";

/** The scene settings stored last time; anything unreadable falls back to the defaults. */
export function loadScene(): SceneOptions {
  try {
    const raw: unknown = JSON.parse(saved(KEY) ?? "{}");
    const o = (typeof raw === "object" && raw !== null ? raw : {}) as Partial<SceneOptions>;
    return {
      background: o.background !== undefined && o.background in SCENE_BACKGROUNDS ? o.background : DEFAULT_SCENE.background,
      light: typeof o.light === "number" && o.light >= 20 && o.light <= 200 ? o.light : DEFAULT_SCENE.light,
      axes: o.axes === true,
      grid: o.grid === true,
      autoRotate: o.autoRotate === true,
    };
  } catch {
    return { ...DEFAULT_SCENE };
  }
}

const BG_KEYS: Record<keyof typeof SCENE_BACKGROUNDS, Key> = {
  dark: "bgDark",
  gray: "bgGray",
  light: "bgLight",
  black: "bgBlack",
};

/** The collapsible "Scene" panel under the model; `reset` returns it to the defaults. */
export function scenePanel(tr: (key: Key) => string, viewer: ModelViewer): { el: HTMLElement; reset: () => void } {
  let opts = loadScene();
  const bg = h("select", { attrs: { "aria-label": tr("sceneBg") } });
  for (const k of Object.keys(SCENE_BACKGROUNDS) as (keyof typeof SCENE_BACKGROUNDS)[]) {
    bg.append(h("option", { text: tr(BG_KEYS[k]), attrs: { value: k } }));
  }
  const light = h("input", { attrs: { type: "range", min: "20", max: "200", step: "10", "aria-label": tr("sceneLight") } });
  const lightLabel = h("span", { class: "muted" });
  const axes = h("input", { attrs: { type: "checkbox" } });
  const grid = h("input", { attrs: { type: "checkbox" } });
  const rotate = h("input", { attrs: { type: "checkbox" } });
  const show = (): void => {
    bg.value = opts.background;
    light.value = String(opts.light);
    lightLabel.textContent = `${opts.light}%`;
    axes.checked = opts.axes;
    grid.checked = opts.grid;
    rotate.checked = opts.autoRotate;
  };
  const apply = (): void => {
    save(KEY, JSON.stringify(opts));
    viewer.setScene(opts);
    show();
  };
  bg.addEventListener("change", () => {
    opts = { ...opts, background: bg.value as SceneOptions["background"] };
    apply();
  });
  light.addEventListener("input", () => {
    opts = { ...opts, light: Number(light.value) };
    apply();
  });
  axes.addEventListener("change", () => {
    opts = { ...opts, axes: axes.checked };
    apply();
  });
  grid.addEventListener("change", () => {
    opts = { ...opts, grid: grid.checked };
    apply();
  });
  rotate.addEventListener("change", () => {
    opts = { ...opts, autoRotate: rotate.checked };
    apply();
  });
  const el = h(
    "details",
    { class: "parts" },
    h("summary", { text: tr("sceneTitle") }),
    h(
      "div",
      { class: "toolbar" },
      h("label", {}, tr("sceneBg") + ": ", bg),
      h("label", {}, tr("sceneLight") + ": ", light, lightLabel),
      h("label", {}, axes, tr("sceneAxes")),
      h("label", {}, grid, tr("sceneGrid")),
      h("label", {}, rotate, tr("sceneRotate")),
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
