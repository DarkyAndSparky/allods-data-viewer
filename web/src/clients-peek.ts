import type { Api } from "./api";
import { toAppError } from "./api";
import type { Ui } from "./ctx";
import { h } from "./dom";
import { baseName } from "./paths";
import { previewBody } from "./previews";
import { audioPane } from "./previews/audio";
import { videoPane } from "./previews/video";
import { ModelSnapshot } from "./thumbs";

// One view of the interface per column: it reads through the column's own session, so the
// sound, video and model panes of the Overview work on the client shown in that column.
const views = new WeakMap<HTMLElement, Ui>();

/**
 * Fills the preview of a column with the chosen file: text, a picture, the streams of a sound
 * bank (with play and save), a video player or a still picture of a model (no viewer controls).
 */
export async function peekFile(ui: Ui, api: Api | null, path: string, into: HTMLElement, current: () => boolean): Promise<void> {
  const note = (text: string): void => into.replaceChildren(h("div", { class: "muted", text }));
  const mine = (views.get(into) ?? Object.create(ui)) as Ui;
  views.set(into, mine);
  Object.defineProperty(mine, "api", { value: api, configurable: true });
  mine.player?.dispose();
  mine.player = null;
  if (!api) return note(baseName(path));
  try {
    const p = await api.preview(path);
    if (!current()) return;
    switch (p.kind) {
      case "text":
        return void into.replaceChildren(h("pre", { class: "diff", text: p.text.slice(0, 4000) }));
      case "binary":
        return void into.replaceChildren(h("pre", { class: "diff", text: p.hex.slice(0, 4000) }));
      case "image": {
        const png = await api.image(path, p.index);
        if (current()) into.replaceChildren(h("img", { class: "cmp-img", attrs: { src: ui.blobUrl(png, "image/png"), alt: baseName(path) } }));
        return;
      }
      case "audio":
        return void into.replaceChildren(audioPane(mine, path, p.streams));
      case "video":
        return void into.replaceChildren(videoPane(mine, api, path, p));
      case "model": {
        note(baseName(path));
        ui.snapshot ??= new ModelSnapshot();
        const blob = await ui.snapshot.render(await api.mesh(path));
        if (!current()) return;
        if (!blob) return note(baseName(path));
        const url = URL.createObjectURL(blob);
        ui.urls.push(url);
        return void into.replaceChildren(h("img", { class: "cmp-img", attrs: { src: url, alt: baseName(path) } }));
      }
      case "bev":
      case "loc":
      case "svg":
      case "animation": {
        const body = await previewBody(mine, path, p);
        if (current()) into.replaceChildren(body);
        return;
      }
      default:
        return note(baseName(path));
    }
  } catch (e) {
    if (current()) note(`${baseName(path)}: ${toAppError(e).detail}`);
  }
}
