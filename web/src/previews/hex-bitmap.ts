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
}

/** The "Bitmap" tab: the bytes of the page on screen drawn as a picture. */
export function bitmapPanel(env: BitmapEnv): { el: HTMLElement; update(bytes: Uint8Array): void } {
  const { tr } = env;
  const mode = h("select", { attrs: { "aria-label": tr("hexBitmapMode") } });
  const labels: Record<BitmapMode, Key> = { gray: "hexBitmapGray", rgb: "hexBitmapRgb", bgr: "hexBitmapBgr", rgba: "hexBitmapRgba", bgra: "hexBitmapBgra" };
  for (const m of BITMAP_MODES) {
    const o = h("option", { text: tr(labels[m]) });
    o.value = m;
    mode.append(o);
  }
  const num = (key: Key, value: string, min: number, max: number) =>
    h("input", { attrs: { type: "number", min: String(min), max: String(max), value, "aria-label": tr(key), title: tr(key) } });
  const width = num("hexBitmapWidth", saved("hex.bitmap.width") ?? "256", 1, 4096);
  const skip = num("hexBitmapSkip", "0", 0, 1 << 24);
  const zoom = h("select", { attrs: { "aria-label": tr("hexBitmapZoom") } });
  for (const z of ["1", "2", "4"]) {
    const o = h("option", { text: `${z}\u00d7` });
    o.value = z;
    zoom.append(o);
  }
  mode.value = BITMAP_MODES.find((m) => m === saved("hex.bitmap.mode")) ?? "gray";
  const status = h("p", { class: "muted" });
  const canvas = h("canvas", { class: "hx-bitmap-canvas", attrs: { role: "img", "aria-label": tr("hexTabBitmap") } });
  let bytes: Uint8Array = new Uint8Array(0);

  const draw = (): void => {
    const p = bitmapPixels(bytes, mode.value as BitmapMode, Number(width.value), Number(skip.value));
    canvas.width = p.width;
    canvas.height = Math.max(1, p.height);
    canvas.style.width = `${p.width * Number(zoom.value)}px`;
    canvas.style.height = `${Math.max(1, p.height) * Number(zoom.value)}px`;
    status.textContent = `${p.width} \u00d7 ${p.height}`;
    const ctx = canvas.getContext?.("2d");
    if (!ctx) return;
    ctx.clearRect(0, 0, canvas.width, canvas.height);
    if (p.height > 0) ctx.putImageData(new ImageData(p.data, p.width, p.height), 0, 0);
  };
  for (const c of [mode, width, skip, zoom]) c.addEventListener("change", () => {
    save("hex.bitmap.mode", mode.value);
    save("hex.bitmap.width", width.value);
    draw();
  });
  width.addEventListener("input", draw);
  skip.addEventListener("input", draw);
  const bar = h("div", { class: "hx-search-bar" }, mode, width, skip, zoom);
  const el = h("div", { class: "hx-bitmap" }, bar, status, h("div", { class: "hx-bitmap-scroll" }, canvas));
  return {
    el,
    update(b) {
      bytes = b;
      if (!el.hidden) draw();
    },
  };
}
