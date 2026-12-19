import { h } from "../dom";
import type { Ui } from "../ctx";

/** What a picture shows: all channels, colour without transparency, or one channel as grey. */
export const CHANNEL_MODES = ["rgba", "rgb", "r", "g", "b", "a"] as const;
export type ChannelMode = (typeof CHANNEL_MODES)[number];
export const BACKGROUNDS = ["checker", "dark", "light"] as const;
export type Background = (typeof BACKGROUNDS)[number];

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

async function render(png: ArrayBuffer, mode: ChannelMode): Promise<Blob | null> {
  if (typeof createImageBitmap !== "function") return null;
  const bmp = await createImageBitmap(new Blob([png], { type: "image/png" }));
  const canvas = document.createElement("canvas");
  canvas.width = bmp.width;
  canvas.height = bmp.height;
  const ctx = canvas.getContext("2d");
  if (!ctx) return null;
  ctx.drawImage(bmp, 0, 0);
  const data = ctx.getImageData(0, 0, canvas.width, canvas.height);
  applyChannel(data.data, mode);
  ctx.putImageData(data, 0, 0);
  return new Promise((done) => canvas.toBlob(done, "image/png"));
}

/** Two selects for a picture pane: the channel to show and the background behind it. */
export function textureTools(ui: Ui, png: ArrayBuffer, img: HTMLImageElement, wrap: HTMLElement): HTMLElement[] {
  const names: Record<ChannelMode, "chAll" | "chRgb" | "chR" | "chG" | "chB" | "chA"> = {
    rgba: "chAll", rgb: "chRgb", r: "chR", g: "chG", b: "chB", a: "chA",
  };
  const bgNames = { checker: "bgChecker", dark: "bgDark", light: "bgLight" } as const;
  const channel = h("select", { attrs: { "aria-label": ui.tr("channelLabel"), title: ui.tr("channelLabel") } });
  for (const m of CHANNEL_MODES) channel.append(h("option", { text: ui.tr(names[m]), attrs: { value: m } }));
  const original = img.src;
  channel.addEventListener("change", () => {
    const mode = channel.value as ChannelMode;
    if (mode === "rgba") {
      img.src = original;
      return;
    }
    void render(png, mode)
      .then(async (b) => {
        if (b) img.src = ui.blobUrl(await b.arrayBuffer(), "image/png");
      })
      .catch(() => undefined);
  });
  const bg = h("select", { attrs: { "aria-label": ui.tr("backgroundLabel"), title: ui.tr("backgroundLabel") } });
  for (const b of BACKGROUNDS) bg.append(h("option", { text: ui.tr(bgNames[b]), attrs: { value: b } }));
  const paint = (): void => {
    for (const b of BACKGROUNDS) wrap.classList.toggle(`bg-${b}`, bg.value === b);
  };
  bg.addEventListener("change", paint);
  paint();
  return [channel, bg];
}
