import type { Preview } from "../api";
import { h } from "../dom";
import { tf, type Lang } from "../i18n";
import { baseName } from "../paths";
import type { Ui } from "../ctx";
import { imageMime, textureTools } from "./channels";
import { wirePanZoom } from "./panzoom";

/** The zoom of the last picture, kept for the session so paging through pictures keeps the size. */
let lastZoom = 0;

/** The picture pane: the PNG of one mip level with the zoom controls. */
export async function imagePane(ui: Ui, path: string, p: Extract<Preview, { kind: "image" }>): Promise<HTMLElement> {
  // One compact row of controls above the picture; the picture takes all the remaining room.
  const box = h("div", { class: "fill" });
  const bar = h("div", { class: "toolbar compact" });
  const info = h("span", { text: tf(ui.lang, "imageInfo", { w: p.width, h: p.height, format: p.format }) });
  bar.append(info);
  if (p.guessed) {
    const sizeControl = h("label", { class: "image-tool" },
      h("span", { class: "image-tool-label", text: ui.tr("sizeLabel") }));
    if (p.candidates.length > 1) {
      const sel = h("select", { attrs: { "aria-label": ui.tr("sizeLabel"), title: ui.tr("sizeGuessed") } });
      p.candidates.forEach(([w, hh], i) => {
        const label = p.labels[i] ? ` ${p.labels[i]}` : "";
        const o = h("option", { text: `${w}×${hh}${label}`, attrs: { value: String(i) } });
        o.selected = i === p.index;
        sel.append(o);
      });
      sel.addEventListener("change", () => void ui.select(path, Number(sel.value)));
      sizeControl.append(sel);
      // Ctrl+click on the size line steps through the candidates (8x512 -> 16x256 -> ...).
      info.title = ui.tr("sizeCycleHint");
      info.style.cursor = "pointer";
      info.addEventListener("click", (e: MouseEvent) => {
        if (!e.ctrlKey) return;
        void ui.select(path, (p.index + 1) % p.candidates.length);
      });
    }
    const auto = h("button", { class: "btn", text: ui.tr("sizeAuto"), attrs: { type: "button", title: ui.tr("sizeAuto") } });
    auto.addEventListener("click", () => void ui.select(path));
    bar.append(sizeControl, auto);
  }
  box.append(bar);
  if (ui.api) {
    const png = await ui.api.image(path, p.index);
    const mime = imageMime(p.format);
    const img = h("img", { class: "picture", attrs: { src: ui.blobUrl(png, mime), alt: baseName(path) } });
    const wrap = h("div", { class: "picture-wrap" }, img);
    // Zoom is a percentage of the natural size; 0 means "fit to the window" (no scrolling).
    let zoom = lastZoom;
    const label = h("span", { class: "muted", text: "" });
    const apply = (): void => {
      lastZoom = zoom;
      img.classList.toggle("fit", zoom === 0);
      // The base .picture rule caps max-width at 100%; remove that cap while zoomed or
      // PNG/JPG files opened directly from a folder can never grow beyond the viewport.
      img.style.maxWidth = zoom === 0 ? "" : "none";
      const naturalWidth = img.naturalWidth || p.width;
      img.style.width = zoom === 0 ? "" : `${(naturalWidth * zoom) / 100}px`;
      label.textContent = zoom === 0 ? ui.tr("zoomFit") : `${zoom}%`;
    };
    const range = h("input", { attrs: { type: "range", min: "0", max: "800", step: "25", value: String(lastZoom), "aria-label": ui.tr("zoomLabel") } });
    range.addEventListener("input", () => { zoom = Number(range.value); apply(); });
    wirePanZoom(wrap, img, () => zoom, (z) => {
      zoom = z;
      range.value = String(zoom);
      apply();
    });
    img.addEventListener("load", apply);
    apply();
    // Back to the default view: automatic size, fit to the window.
    const reset = h("button", { class: "btn", text: ui.tr("resetAll"), attrs: { type: "button", title: ui.tr("resetAllTip") } });
    reset.addEventListener("click", () => {
      if (p.guessed && p.candidates.length > 1) void ui.select(path);
      zoom = 0;
      range.value = "0";
      apply();
      wrap.scrollTo(0, 0);
    });
    bar.append(h("label", { class: "muted" }, ui.tr("zoomLabel") + " ", range, " ", label), ...textureTools(ui, png, mime, img, wrap), reset);
    box.append(wrap);
  }
  return box;
}

export function imageInfoLine(lang: Lang, p: Extract<Preview, { kind: "image" }>): string {
  return tf(lang, "imageInfo", { w: p.width, h: p.height, format: p.format });
}
