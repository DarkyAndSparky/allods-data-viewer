import { h } from "../dom";
import type { Key } from "../i18n";
import { save, saved } from "../state";

/** How bytes are read as pixels. */
export const BITMAP_MODES = ["gray", "rgb", "bgr", "rgba", "bgra"] as const;
export type BitmapMode = (typeof BITMAP_MODES)[number];

const BYTES_PER_PIXEL: Record<BitmapMode, number> = { gray: 1, rgb: 3, bgr: 3, rgba: 4, bgra: 4 };
/** The drawing never exceeds this many pixels, whatever the page size and width. */
export const MAX_PIXELS = 4 * 1024 * 1024;

export interface Pixels {
  width: number;
  height: number;
  /** RGBA, `width * height * 4` bytes. */
  data: Uint8ClampedArray<ArrayBuffer>;
}

/**
 * Bytes as an image: `width` pixels per row, starting `skip` bytes into `bytes`. A last row that
 * is cut short is left transparent; no bytes give an empty image. Alpha of the RGB modes is opaque.
 */
export function bitmapPixels(bytes: Uint8Array, mode: BitmapMode, width: number, skip: number): Pixels {
  const w = Math.max(1, Math.min(4096, Math.floor(width) || 1));
  const bpp = BYTES_PER_PIXEL[mode];
  const start = Math.max(0, Math.floor(skip) || 0);
  const count = Math.min(Math.floor(Math.max(0, bytes.length - start) / bpp), MAX_PIXELS);
  const height = Math.ceil(count / w);
  const data = new Uint8ClampedArray(new ArrayBuffer(w * height * 4));
  for (let i = 0; i < count; i++) {
    const s = start + i * bpp;
    const d = i * 4;
    if (mode === "gray") {
      data[d] = data[d + 1] = data[d + 2] = bytes[s] ?? 0;
      data[d + 3] = 255;
      continue;
    }
    const swap = mode === "bgr" || mode === "bgra";
    data[d] = bytes[s + (swap ? 2 : 0)] ?? 0;
    data[d + 1] = bytes[s + 1] ?? 0;
    data[d + 2] = bytes[s + (swap ? 0 : 2)] ?? 0;
    data[d + 3] = bpp === 4 ? (bytes[s + 3] ?? 0) : 255;
  }
  return { width: w, height, data };
}

export interface BitmapEnv {
  tr: (key: Key) => string;
  /** Where the big window is added (the app's host element); without it there is no Expand button. */
  host?: HTMLElement;
}

const ZOOMS = ["1", "2", "4", "8", "fit"] as const;

/** One captioned control: the name above, the control below, so a long name never squeezes the row. */
function field(caption: string, control: HTMLElement): HTMLElement {
  return h("label", { class: "hx-fld" }, h("span", { text: caption }), control);
}

/** A bitmap view with its own controls; the small panel and the big window are two of these. */
function bitmapView(env: BitmapEnv, big: boolean, getBytes: () => Uint8Array): { el: HTMLElement; draw(): void; expand: HTMLButtonElement } {
  const { tr } = env;
  const mode = h("select", { attrs: { "aria-label": tr("hexBitmapMode") } });
  const labels: Record<BitmapMode, Key> = { gray: "hexBitmapGray", rgb: "hexBitmapRgb", bgr: "hexBitmapBgr", rgba: "hexBitmapRgba", bgra: "hexBitmapBgra" };
  for (const m of BITMAP_MODES) {
    const o = h("option", { text: tr(labels[m]) });
    o.value = m;
    mode.append(o);
  }
  const num = (key: Key, value: string, max: number) =>
    h("input", { attrs: { type: "number", min: "0", max: String(max), value, "aria-label": tr(key) } });
  const width = num("hexBitmapWidth", saved("hex.bitmap.width") ?? "256", 4096);
  width.min = "1";
  const skip = num("hexBitmapSkip", "0", 1 << 24);
  const zoom = h("select", { attrs: { "aria-label": tr("hexBitmapZoom") } });
  for (const z of ZOOMS) {
    const o = h("option", { text: z === "fit" ? tr("hexBitmapFit") : `${z}\u00d7` });
    o.value = z;
    zoom.append(o);
  }
  mode.value = BITMAP_MODES.find((m) => m === saved("hex.bitmap.mode")) ?? "gray";
  zoom.value = big ? "fit" : "4";
  const status = h("span", { class: "muted" });
  const canvas = h("canvas", { class: "hx-bitmap-canvas", attrs: { role: "img", "aria-label": tr("hexTabBitmap") } });
  const expand = h("button", { class: "btn", text: tr("hexBitmapExpand"), attrs: { type: "button" } });
  const draw = (): void => {
    const p = bitmapPixels(getBytes(), mode.value as BitmapMode, Number(width.value), Number(skip.value));
    const rows = Math.max(1, p.height);
    canvas.width = p.width;
    canvas.height = rows;
    const fit = zoom.value === "fit";
    canvas.style.width = fit ? "100%" : `${p.width * Number(zoom.value)}px`;
    canvas.style.height = fit ? "auto" : `${rows * Number(zoom.value)}px`;
    status.textContent = `${p.width} \u00d7 ${p.height}`;
    const ctx = canvas.getContext?.("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (p.height > 0) ctx.putImageData(new ImageData(p.data, p.width, p.height), 0, 0);
  };
  const changed = (): void => {
    save("hex.bitmap.mode", mode.value);
    save("hex.bitmap.width", width.value);
    draw();
  };
  for (const c of [mode, width, skip, zoom]) c.addEventListener("change", changed);
  width.addEventListener("input", draw);
  skip.addEventListener("input", draw);
  const fields = h("div", { class: "hx-fields" }, field(tr("hexBitmapMode"), mode), field(tr("hexBitmapWidth"), width), field(tr("hexBitmapSkip"), skip), field(tr("hexBitmapZoom"), zoom));
  const tools = h("div", { class: "hx-bitmap-tools" }, status);
  if (!big && env.host) tools.append(expand);
  const el = h("div", { class: big ? "hx-bitmap big" : "hx-bitmap" }, fields, tools, h("div", { class: "hx-bitmap-scroll" }, canvas));
  return { el, draw, expand };
}

/** The "Bitmap" tab: the bytes of the page on screen drawn as a picture, also in a big window. */
export function bitmapPanel(env: BitmapEnv): { el: HTMLElement; update(bytes: Uint8Array): void } {
  let bytes: Uint8Array = new Uint8Array(0);
  const small = bitmapView(env, false, () => bytes);
  let bigDraw: (() => void) | null = null;
  small.expand.addEventListener("click", () => {
    if (!env.host) return;
    const view = bitmapView(env, true, () => bytes);
    const close = h("button", { class: "btn", text: "\u2715", attrs: { type: "button", title: env.tr("close"), "aria-label": env.tr("close") } });
    const dialog = h("dialog", { class: "bitmap-big" }, h("div", { class: "bitmap-big-head" }, h("strong", { text: env.tr("hexTabBitmap") }), close), view.el);
    close.addEventListener("click", () => dialog.close());
    dialog.addEventListener("close", () => {
      bigDraw = null;
      dialog.remove();
      small.draw();
    });
    env.host.append(dialog);
    dialog.showModal();
    bigDraw = view.draw;
    view.draw();
  });
  return {
    el: small.el,
    update(b) {
      bytes = b;
      if (!small.el.hidden) small.draw();
      bigDraw?.();
    },
  };
}
