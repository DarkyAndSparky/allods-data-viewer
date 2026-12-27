import { h } from "./dom";
import type { Ui } from "./ctx";
import { setWorkDir, workDir } from "./workdir";

/** The "work folder" rows of the settings: the path, Choose, Clear and what the folder is for. */
export function workSection(ui: Pick<Ui, "tr"> & { dialogs?: Ui["dialogs"] }): HTMLElement[] {
  const path = h("code", { class: "work-path" });
  const show = (): void => {
    path.textContent = workDir() || ui.tr("workFolderNone");
    path.title = path.textContent;
  };
  const choose = h("button", { class: "btn", text: ui.tr("workFolderChoose"), attrs: { type: "button" } });
  choose.disabled = !ui.dialogs;
  choose.addEventListener("click", () => {
    void ui.dialogs?.pickFolder().then((dir) => {
      if (dir) setWorkDir(dir);
      show();
    });
  });
  const clear = h("button", { class: "btn", text: ui.tr("workFolderClear"), attrs: { type: "button" } });
  clear.addEventListener("click", () => {
    setWorkDir("");
    show();
  });
  show();
  return [h("h3", { text: ui.tr("workFolder") }), h("div", { class: "tool-row" }, path, choose, clear), h("p", { class: "muted", text: ui.tr("workFolderHint") })];
}
