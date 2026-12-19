import type { Api, Preview } from "../api";
import { createPlayer } from "../player";
import { h } from "../dom";
import { tf } from "../i18n";
import type { Ui } from "../ctx";

/** The in-window player for a video; the app decodes, the page only converts and shows. */
export function videoPane(ui: Ui, api: Api | null, path: string, p: Extract<Preview, { kind: "video" }>): HTMLElement {
  const nf = new Intl.NumberFormat(ui.lang);
  const parts = [
    tf(ui.lang, "videoSize", { width: p.width, height: p.height }),
    tf(ui.lang, "videoFps", { fps: nf.format(Math.round(p.fps * 100) / 100) }),
  ];
  if (p.seconds !== null) parts.push(tf(ui.lang, "videoLength", { seconds: p.seconds.toFixed(1) }));
  if (p.frames !== null) parts.push(tf(ui.lang, "frameCount", { count: p.frames }));
  let player: HTMLElement;
  if (!api) {
    player = h("p", { class: "muted", text: ui.tr("videoNote") });
  } else {
    ui.player?.dispose();
    ui.player = createPlayer({
      open: () => api.videoOpen(path),
      frames: (start, count) => api.videoFrames(path, start, count),
      audio: () => api.videoAudio(path),
      onPlay: () => {
        ui.dockAudio.pause();
        ui.clearError();
      },
      label: (key) => ui.tr(key),
    });
    player = ui.player.el;
  }
  return h("div", { class: "fill" }, player, h("p", { class: "muted compact", text: parts.join(", ") }));
}
