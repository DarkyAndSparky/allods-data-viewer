import { showNotice } from "./notice";
import { toAppError } from "./api";
import { h } from "./dom";
import { tf } from "./i18n";
import { joinPath } from "./paths";
import type { Ui } from "./ctx";

/** How long the "click again to confirm" state lasts. */
const CONFIRM_MS = 10_000;

/** True for a file name that is safe to create inside the chosen folder (no separators, no `..`). */
export function safeName(name: string): boolean {
  return name !== "" && name !== "." && name !== ".." && !/[\\/:\0]/.test(name);
}

/** One file of a batch: its name in the folder, and the name it is written under. */
export interface BatchItem {
  name: string;
  dest: string;
}

/** What a batch export will do with the files of a folder. Nothing is dropped without being counted. */
export interface BatchPlan {
  /** Files that will be written, with the names they get. */
  items: BatchItem[];
  /** Names that cannot be written to a folder (separators, `..`). */
  unsafe: string[];
  /** Files written under another name because a name differing only in letter case is already taken. */
  renamed: number;
}

/** `stem (2).ext` for the n-th clash of `name`. */
function numbered(name: string, n: number): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? `${name.slice(0, dot)} (${n})${name.slice(dot)}` : `${name} (${n})`;
}

/**
 * Plans the export of every file of a folder. There is no upper limit. Names that differ only in
 * letter case would overwrite each other on Windows, so the later one gets a number.
 */
export function planBatch(files: string[]): BatchPlan {
  const items: BatchItem[] = [];
  const unsafe: string[] = [];
  const taken = new Set<string>();
  let renamed = 0;
  for (const name of files) {
    if (!safeName(name)) {
      unsafe.push(name);
      continue;
    }
    let dest = name;
    for (let n = 2; taken.has(dest.toLowerCase()); n++) dest = numbered(name, n);
    if (dest !== name) renamed++;
    taken.add(dest.toLowerCase());
    items.push({ name, dest });
  }
  return { items, unsafe, renamed };
}

/** Failures after which a batch stops instead of trying the rest (a full disk fails every file). */
const MAX_FAILURES = 25;

/** The path of `name` inside the folder the person picked, with that folder's own separator. */
export function destPath(dir: string, name: string): string {
  const sep = dir.includes("\\") && !dir.includes("/") ? "\\" : "/";
  return dir.endsWith(sep) ? `${dir}${name}` : `${dir}${sep}${name}`;
}

/**
 * "Save all files…" for the folder on screen: asks for a folder and writes every file of this
 * folder (not its subfolders) there, byte for byte, one after another. A second click cancels.
 * A file that fails does not stop the rest; the result says how many were saved, failed and skipped.
 */
export function batchExportButton(ui: Ui, folder: string, files: string[]): HTMLElement {
  const btn = h("button", { class: "btn", text: ui.tr("batchExport"), attrs: { type: "button", title: ui.tr("batchExportTip") } });
  const plan = planBatch(files);
  btn.disabled = !ui.dialogs || plan.items.length === 0;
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
      const extra = plan.unsafe.length + plan.renamed > 0 ? ` ${tf(ui.lang, "batchConfirmExtra", { unsafe: plan.unsafe.length, renamed: plan.renamed })}` : "";
      btn.textContent = tf(ui.lang, "batchConfirm", { count: plan.items.length, path: picked }) + extra;
      armed = { dir: picked, timer: setTimeout(disarm, CONFIRM_MS) };
      return;
    }
    const dir = armed.dir;
    disarm();
    running = true;
    stop = false;
    ui.clearError();
    let done = 0;
    const failed: string[] = [];
    let firstError: unknown = null;
    try {
      for (const item of plan.items) {
        if (stop || failed.length >= MAX_FAILURES) break;
        btn.textContent = `${ui.tr("batchCancel")} (${done + failed.length}/${plan.items.length})`;
        try {
          await ui.api.saveAs({ path: joinPath(folder, item.name), format: "raw", dest: destPath(dir, item.dest) });
          done++;
        } catch (e) {
          failed.push(item.name);
          firstError ??= e;
        }
      }
      const left = plan.items.length - done - failed.length;
      const problem = failed.length > 0 || plan.unsafe.length > 0 || left > 0;
      showNotice(ui.notice, tf(ui.lang, "batchResult", { done, total: files.length, path: dir, failed: failed.length, unsafe: plan.unsafe.length, left: stop || failed.length >= MAX_FAILURES ? left : 0, renamed: plan.renamed }), ui.tr("close"), problem);
      if (firstError !== null) ui.showError(toAppError(firstError));
    } finally {
      running = false;
      btn.textContent = ui.tr("batchExport");
    }
  });
  return btn;
}
