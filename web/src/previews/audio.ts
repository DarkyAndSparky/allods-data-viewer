import { toAppError } from "../api";
import { soundMime } from "../audiomime";
import { h } from "../dom";
import { formatDuration } from "../paths";
import { tf, type Key } from "../i18n";
import type { Ui } from "../ctx";
import { exportBankButton, saveButton } from "../saveas";
import { rememberBank, rememberStream } from "../mediakeys";
import { PAGE_SIZE, pageRows } from "../paging";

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
    await ui.dockAudio.play();
  } catch (e) {
    ui.showError(toAppError(e));
  } finally {
    ui.dockSpinner.setAttribute("hidden", "");
  }
}
