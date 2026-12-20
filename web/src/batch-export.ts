import { showNotice } from "./notice";
import { toAppError } from "./api";
import { h } from "./dom";
import { tf } from "./i18n";
import { joinPath } from "./paths";
import type { Ui } from "./ctx";

/** Most files one batch export writes. */
export const BATCH_LIMIT = 5000;

/** How long the "click again to confirm" state lasts. */
const CONFIRM_MS = 10_000;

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
  let armed: { dir: string; timer: ReturnType<typeof setTimeout> } | null = null;
  const disarm = (): void => {
    if (armed) clearTimeout(armed.timer);
    armed = null;
    btn.textContent = ui.tr("batchExport");
  };
  btn.addEventListener("click", async () => {
    if (running) {
      stop = true;
      return;
    }
    if (!ui.api || !ui.dialogs) return;
    if (!armed) {
      // Step 1: choose the folder. Step 2 (a second click) confirms, because files with the same names are replaced.
      const picked = await ui.dialogs.pickFolder();
      if (!picked) return;
      btn.textContent = tf(ui.lang, "batchConfirm", { count: usable.length, path: picked });
      armed = { dir: picked, timer: setTimeout(disarm, CONFIRM_MS) };
      return;
    }
    const dir = armed.dir;
    disarm();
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
      showNotice(ui.notice, tf(ui.lang, stop ? "batchStopped" : "batchDone", { count: done, path: dir }), ui.tr("close"));
    } catch (e) {
      ui.showError(toAppError(e));
    } finally {
      running = false;
      btn.textContent = ui.tr("batchExport");
    }
  });
  return btn;
}
