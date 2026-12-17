import type { Preview } from "../api";
import { h } from "../dom";
import { tf, type Lang } from "../i18n";
import { baseName } from "../paths";
import type { Ui } from "../ctx";

/** The picture pane: the PNG of one mip level with the zoom controls. */
export async function imagePane(ui: Ui, path: string, p: Extract<Preview, { kind: "image" }>): Promise<HTMLElement> {
  const box = h("div", {});
  box.append(h("p", { text: tf(ui.lang, "imageInfo", { w: p.width, h: p.height, format: p.format }) }));
  if (p.guessed && p.candidates.length > 1) {
    const sel = h("select", { attrs: { "aria-label": ui.tr("sizeLabel") } });
    p.candidates.forEach(([w, hh], i) => {
      const label = p.labels[i] ? ` ${p.labels[i]}` : "";
      const o = h("option", { text: `${w}×${hh}${label}`, attrs: { value: String(i) } });
      o.selected = i === p.index;
      sel.append(o);
    });
    sel.addEventListener("change", () => void ui.select(path, Number(sel.value)));
    const auto = h("button", { text: ui.tr("sizeAuto"), attrs: { type: "button" } });
    auto.addEventListener("click", () => void ui.select(path));
    // Ctrl+click on the size line steps through the candidates (8x512 -> 16x256 -> ...).
    const info = box.firstElementChild;
    if (info instanceof HTMLElement) {
      info.title = ui.tr("sizeCycleHint");
      info.style.cursor = "pointer";
      info.addEventListener("click", (e: MouseEvent) => {
        if (!e.ctrlKey) return;
        void ui.select(path, (p.index + 1) % p.candidates.length);
      });
    }
    box.append(h("p", { class: "muted", text: ui.tr("sizeGuessed") }), sel, " ", auto);
  }
  if (ui.api) {
    const png = await ui.api.image(path, p.index);
    const img = h("img", { class: "picture", attrs: { src: ui.blobUrl(png, "image/png"), alt: baseName(path) } });
    // Zoom is a percentage of the natural size; 0 means "fit to the window".
    let zoom = 0;
    const label = h("span", { class: "muted", text: "" });
    const apply = (): void => {
      img.style.maxWidth = zoom === 0 ? "100%" : "none";
      img.style.width = zoom === 0 ? "" : `${(p.width * zoom) / 100}px`;
      label.textContent = zoom === 0 ? ui.tr("zoomFit") : `${zoom}%`;
    };
    const range = h("input", { attrs: { type: "range", min: "0", max: "800", step: "25", value: "0", "aria-label": ui.tr("zoomLabel") } });
    range.addEventListener("input", () => { zoom = Number(range.value); apply(); });
    img.addEventListener("wheel", (e: WheelEvent) => {
      if (!e.ctrlKey) return;
      e.preventDefault();
      zoom = Math.min(800, Math.max(25, (zoom === 0 ? 100 : zoom) + (e.deltaY < 0 ? 25 : -25)));
      range.value = String(zoom);
      apply();
    }, { passive: false });
    apply();
    // Back to the default view: fit to the window, scrolled to the top left.
    const reset = h("button", { class: "btn", text: ui.tr("resetAll"), attrs: { type: "button", title: ui.tr("resetAllTip") } });
    reset.addEventListener("click", () => {
      // The guessed size goes back to the automatic one, zoom to "fit", scroll to the top left.
      if (p.guessed && p.candidates.length > 1) void ui.select(path);
      zoom = 0;
      range.value = "0";
      apply();
      ui.view.scrollTo(0, 0);
    });
    box.append(h("label", { class: "muted" }, ui.tr("zoomLabel") + " ", range, " ", label, " "), reset, img);
  }
  return box;
}

export function imageInfoLine(lang: Lang, p: Extract<Preview, { kind: "image" }>): string {
  return tf(lang, "imageInfo", { w: p.width, h: p.height, format: p.format });
}
