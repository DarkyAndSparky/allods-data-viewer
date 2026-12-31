import { h } from "../dom";
import type { Ui } from "../ctx";

/** What a picture shows: all channels, colour without transparency, or one channel as grey. */
export const CHANNEL_MODES = ["rgba", "rgb", "r", "g", "b", "a"] as const;
export type ChannelMode = (typeof CHANNEL_MODES)[number];
export const BACKGROUNDS = ["checker", "dark", "light"] as const;
export type Background = (typeof BACKGROUNDS)[number];

/** MIME of get_image bytes. Raster files can be passed through in their original format. */
export function imageMime(format: string): string {
  switch (format.toUpperCase()) {
    case "JPG":
    case "JPEG": return "image/jpeg";
    case "GIF": return "image/gif";
    case "BMP": return "image/bmp";
    case "PNG": return "image/png";
    default: return "image/png"; // Game textures and decoded formats are encoded as PNG.
  }
}

/** Rewrites RGBA pixels in place for one view mode (the picture itself is never changed). */
export function applyChannel(px: Uint8ClampedArray, mode: ChannelMode): void {
  for (let i = 0; i + 3 < px.length; i += 4) {
    const r = px[i] ?? 0;
    const g = px[i + 1] ?? 0;
    const b = px[i + 2] ?? 0;
    const a = px[i + 3] ?? 0;
    if (mode === "rgb") px[i + 3] = 255;
    else if (mode !== "rgba") {
      const v = mode === "r" ? r : mode === "g" ? g : mode === "b" ? b : a;
      px[i] = v;
      px[i + 1] = v;
      px[i + 2] = v;
      px[i + 3] = 255;
    }
  }
}

/** Draws an atlas grid of `cols` x `rows` cells over RGBA pixels (one pixel wide lines). */
export function drawGrid(px: Uint8ClampedArray, width: number, height: number, cols: number, rows: number): void {
  const put = (x: number, y: number): void => {
    const o = (y * width + x) * 4;
    px[o] = 255;
    px[o + 1] = 64;
    px[o + 2] = 64;
    px[o + 3] = 255;
  };
  for (let c = 0; c <= cols; c++) {
    const x = Math.min(width - 1, Math.round((c * width) / cols));
    for (let y = 0; y < height; y++) put(x, y);
  }
  for (let r = 0; r <= rows; r++) {
    const y = Math.min(height - 1, Math.round((r * height) / rows));
    for (let x = 0; x < width; x++) put(x, y);
  }
}

async function render(bytes: ArrayBuffer, mime: string, mode: ChannelMode, grid: [number, number] | null = null): Promise<Blob | null> {
  if (typeof createImageBitmap !== "function") return null;
  const bmp = await createImageBitmap(new Blob([bytes], { type: mime }));
  try {
    const canvas = document.createElement("canvas");
    canvas.width = bmp.width;
    canvas.height = bmp.height;
    const ctx = canvas.getContext("2d");
    if (!ctx) return null;
    ctx.drawImage(bmp, 0, 0);
    const data = ctx.getImageData(0, 0, canvas.width, canvas.height);
    applyChannel(data.data, mode);
    if (grid) drawGrid(data.data, canvas.width, canvas.height, grid[0], grid[1]);
    ctx.putImageData(data, 0, 0);
    return await new Promise((done) => canvas.toBlob(done, "image/png"));
  } finally {
    bmp.close();
  }
}

/** Two selects for a picture pane: the channel to show and the background behind it. */
export function textureTools(ui: Ui, bytes: ArrayBuffer, mime: string, img: HTMLImageElement, wrap: HTMLElement): HTMLElement[] {
  const names: Record<ChannelMode, "chAll" | "chRgb" | "chR" | "chG" | "chB" | "chA"> = {
    rgba: "chAll", rgb: "chRgb", r: "chR", g: "chG", b: "chB", a: "chA",
  };
  const bgNames = { checker: "bgChecker", dark: "bgDark", light: "bgLight" } as const;
  const channel = h("select", { attrs: { "aria-label": ui.tr("channelLabel"), title: ui.tr("channelLabel") } });
  for (const m of CHANNEL_MODES) channel.append(h("option", { text: ui.tr(names[m]), attrs: { value: m } }));
  channel.value = "rgba";
  const original = img.src;
  let request = 0;
  const cols = h("input", { class: "grid-in", attrs: { type: "number", min: "1", max: "64", placeholder: "4", "aria-label": ui.tr("gridCols"), title: ui.tr("gridCols") } });
  const rows = h("input", { class: "grid-in", attrs: { type: "number", min: "1", max: "64", placeholder: "4", "aria-label": ui.tr("gridRows"), title: ui.tr("gridRows") } });
  const cells = (): [number, number] | null => {
    const c = Math.trunc(Number(cols.value));
    const r = Math.trunc(Number(rows.value));
    return c >= 1 && r >= 1 && c <= 64 && r <= 64 ? [c, r] : null;
  };
  const refresh = (): void => {
    const mode = channel.value as ChannelMode;
    const grid = cells();
    const current = ++request;
    if (mode === "rgba" && !grid) {
      img.src = original;
      return;
    }
    void render(bytes, mime, mode, grid)
      .then(async (b) => {
        if (b && current === request) img.src = ui.blobUrl(await b.arrayBuffer(), "image/png");
      })
      .catch(() => undefined);
  };
  channel.addEventListener("change", refresh);
  cols.addEventListener("change", refresh);
  rows.addEventListener("change", refresh);
  const bg = h("select", { attrs: { "aria-label": ui.tr("backgroundLabel"), title: ui.tr("backgroundLabel") } });
  for (const b of BACKGROUNDS) bg.append(h("option", { text: ui.tr(bgNames[b]), attrs: { value: b } }));
  bg.value = "checker";
  const paint = (): void => {
    for (const b of BACKGROUNDS) wrap.classList.toggle(`bg-${b}`, bg.value === b);
  };
  bg.addEventListener("change", paint);
  paint();
  const channelControl = h("label", { class: "image-tool" },
    h("span", { class: "image-tool-label", text: ui.tr("channelLabel") }), channel);
  const backgroundControl = h("label", { class: "image-tool" },
    h("span", { class: "image-tool-label", text: ui.tr("backgroundLabel") }), bg);
  const gridControl = h("div", { class: "image-tool image-grid-tool" },
    h("span", { class: "image-tool-label", text: ui.tr("gridLabel") }),
    h("label", {}, h("span", { class: "sr-only", text: ui.tr("gridCols") }), cols),
    h("span", { class: "muted" }, "×"),
    h("label", {}, h("span", { class: "sr-only", text: ui.tr("gridRows") }), rows));
  return [channelControl, backgroundControl, gridControl];
}
