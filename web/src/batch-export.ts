import { toAppError } from "./api";
import { h } from "./dom";
import { tf } from "./i18n";
import { joinPath } from "./paths";
import type { Ui } from "./ctx";

/** Most files one batch export writes. */
export const BATCH_LIMIT = 5000;

/** True for a file name that is safe to create inside the chosen folder (no separators, no `..`). */
export function safeName(name: string): boolean {
  return name !== "" && name !== "." && name !== ".." && !/[\\/:\0]/.test(name);
}

/** The path of `name` inside the folder the person picked, with that folder's own separator. */
export function destPath(dir: string, name: string): string {
  const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.endsWith(sep) ? `${dir}${name}` : `${dir}${sep}${name}`;
}

/**
 * "Save all files…" for the folder on screen: asks for a folder and writes every file of this
 * folder (not its subfolders) there, byte for byte, one after another. A second click cancels.
 */
export function batchExportButton(ui: Ui, folder: string, files: string[]): HTMLElement {
  const btn = h("button", { class: "btn", text: ui.tr("batchExport"), attrs: { type: "button", title: ui.tr("batchExportTip") } });
  const usable = files.filter(safeName).slice(0, BATCH_LIMIT);
  btn.disabled = !ui.dialogs || usable.length === 0;
  let running = false;
  let stop = false;
  btn.addEventListener("click", async () => {
    if (running) {
      stop = true;
      return;
    }
    if (!ui.api || !ui.dialogs) return;
    const dir = await ui.dialogs.pickFolder();
    if (!dir) return;
    running = true;
    stop = false;
    ui.clearError();
    let done = 0;
    try {
      for (const name of usable) {
        if (stop) break;
        btn.textContent = `${ui.tr("batchCancel")} (${done}/${usable.length})`;
        await ui.api.saveAs({ path: joinPath(folder, name), format: "raw", dest: destPath(dir, name) });
        done++;
      }
      ui.notice.textContent = tf(ui.lang, stop ? "batchStopped" : "batchDone", { count: done, path: dir });
      ui.notice.hidden = false;
    } catch (e) {
      ui.showError(toAppError(e));
    } finally {
      running = false;
      btn.textContent = ui.tr("batchExport");
    }
  });
  return btn;
}
