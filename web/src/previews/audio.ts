import { toAppError } from "../api";
import { soundMime } from "../audiomime";
import { h } from "../dom";
import { formatDuration } from "../paths";
import { tf, type Key } from "../i18n";
import type { Ui } from "../ctx";
import { exportBankButton, saveButton } from "../saveas";
import { rememberBank, rememberStream } from "../mediakeys";
import { PAGE_SIZE, pageRows } from "../paging";
import { wavePeaks } from "../wavepeaks";
import { save, saved } from "../state";

/** Draws the waveform of the sound in the dock; a click on it jumps to that place. */
export function drawWave(ui: Ui, wav: ArrayBuffer): void {
  let cv = ui.dock.querySelector<HTMLCanvasElement>("canvas.dock-wave");
  if (!cv) {
    cv = h("canvas", { class: "dock-wave", attrs: { height: "48", width: "600", "aria-label": ui.tr("waveLabel") } });
    cv.addEventListener("click", (e: MouseEvent) => {
      const d = ui.dockAudio.duration;
      if (Number.isFinite(d) && d > 0) ui.dockAudio.currentTime = (e.offsetX / cv!.clientWidth) * d;
    });
    // The wave takes a row of its own under the controls; the box switches it off (and the choice is kept).
    const on = h("input", { attrs: { type: "checkbox", "aria-label": ui.tr("waveToggle") } });
    on.checked = saved("adv.dockWave") !== "0";
    const canvas = cv;
    const apply = (): void => { canvas.hidden = !on.checked; };
    on.addEventListener("change", () => { save("adv.dockWave", on.checked ? "1" : "0"); apply(); });
    apply();
    ui.dock.append(h("label", { class: "dock-wave-toggle", attrs: { title: ui.tr("waveToggle") } }, on, ui.tr("waveToggle")), cv);
  }
  if (cv.hidden) return;
  const ctx = cv.getContext("2d");
  if (!ctx) return;
  ctx.clearRect(0, 0, cv.width, cv.height);
  const mid = cv.height / 2;
  ctx.fillStyle = getComputedStyle(cv).color || "#888";
  for (const [i, [lo, hi]] of wavePeaks(wav, cv.width).entries()) {
    const y1 = mid - (hi / 32768) * mid;
    const y2 = mid - (lo / 32768) * mid;
    ctx.fillRect(i, y1, 1, Math.max(1, y2 - y1));
  }
}

/** The list of the streams of a sound bank with play and save buttons. */
export function audioPane(ui: Ui, path: string, streams: { name: string; seconds: number | null; frequency: number | null; channels: number }[]): HTMLElement {
  const box = h("div", {}, h("p", { text: tf(ui.lang, "audioInfo", { count: streams.length }) }), h("div", { class: "toolbar" }, exportBankButton(ui, path, "wav"), exportBankButton(ui, path, "mp3"), exportBankButton(ui, path, "ogg")));
  rememberBank(path, streams.map((s, i) => s.name || tf(ui.lang, "unnamedStream", { n: i + 1 })));
  const row = ({ s, i }: { s: (typeof streams)[number]; i: number }): HTMLElement => {
    const name = s.name || tf(ui.lang, "unnamedStream", { n: i + 1 });
    const info = [
      s.seconds !== null ? formatDuration(s.seconds) : "",
      s.frequency !== null ? `${s.frequency} ${ui.tr("hertz")}` : "",
      `${s.channels} ${ui.tr("channels")}`,
    ]
      .filter((x) => x !== "")
      .join(", ");
    const btn = h("button", { class: "btn", text: ui.tr("play"), attrs: { type: "button" } });
    btn.addEventListener("click", () => void ui.play(path, i, name));
    const saveBtn = saveButton(ui, "saveWav", "filterWav", "wav", "wav", path, { index: i, name });
    const mp3Btn = saveButton(ui, "saveMp3", "filterMp3", "mp3", "mp3", path, { index: i, name });
    // a button label is never cut: the full text is also the tooltip
    for (const b of [btn, saveBtn, mp3Btn]) b.title = b.textContent ?? "";
    return h(
      "div",
      { class: "stream" },
      btn,
      saveBtn,
      mp3Btn,
      h("span", { class: "name", text: name, attrs: { title: name } }),
      h("span", { class: "meta", text: info }),
    );
  };
  // A sound bank can hold thousands of streams: they come a page at a time.
  pageRows(box, streams.map((s, i) => ({ s, i })), PAGE_SIZE, row, (n) => tf(ui.lang, "moreRows", { n }));
  return box;
}

/** Plays one stream in the bottom dock. */
export async function playStream(ui: Ui, path: string, index: number, name: string): Promise<void> {
  if (!ui.api) return;
  ui.clearError();
  rememberStream(path, index);
  ui.dockTitle.textContent = name;
  ui.dockTitle.setAttribute("title", name);
  ui.dock.removeAttribute("hidden");
  ui.dockSpinner.removeAttribute("hidden");
  try {
    const wav = await ui.api.audio(path, index);
    ui.dockAudio.src = ui.blobUrl(wav, soundMime(wav));
    drawWave(ui, wav);
    await ui.dockAudio.play();
  } catch (e) {
    ui.showError(toAppError(e));
  } finally {
    ui.dockSpinner.setAttribute("hidden", "");
  }
}
