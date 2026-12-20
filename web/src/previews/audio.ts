import { toAppError } from "../api";
import { soundMime } from "../audiomime";
import { h } from "../dom";
import { formatDuration } from "../paths";
import { tf, type Key } from "../i18n";
import type { Ui } from "../ctx";
import { saveButton } from "../saveas";
import { rememberBank, rememberStream } from "../mediakeys";

/** The list of the streams of a sound bank with play and save buttons. */
export function audioPane(ui: Ui, path: string, streams: { name: string; seconds: number | null; frequency: number | null; channels: number }[]): HTMLElement {
  const box = h("div", {}, h("p", { text: tf(ui.lang, "audioInfo", { count: streams.length }) }));
  rememberBank(path, streams.map((s, i) => s.name || tf(ui.lang, "unnamedStream", { n: i + 1 })));
  streams.forEach((s, i) => {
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
    box.append(
      h(
        "div",
        { class: "stream" },
        btn,
        saveBtn,
        mp3Btn,
        h("span", { class: "name", text: name, attrs: { title: name } }),
        h("span", { class: "meta", text: info }),
      ),
    );
  });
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
