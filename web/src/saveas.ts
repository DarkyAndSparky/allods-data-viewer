import { showNotice } from "./notice";
import { toAppError } from "./api";
import { withExtension } from "./dialogs";
import { h } from "./dom";
import { tf, type Key } from "./i18n";
import { baseName } from "./paths";
import { inWorkDir, workDir } from "./workdir";
import type { Api, BankExport } from "./api";
import type { Ui } from "./ctx";

/** A "Save as…" button; the dialog and the export both run through the app commands. */
export function saveButton(
  ctx: Ui,
  label: Key,
  filter: Key,
  ext: string,
  format: "raw" | "png" | "wav" | "mp3" | "obj" | "glb" | "avi" | "txt" | "html" | "xml" | "csv",
  path: string,
  extra: { textureIndex?: number; index?: number; name?: string } = {},
): HTMLElement {
  const btn = h("button", { class: "btn", text: ctx.tr(label), attrs: { type: "button", title: ctx.tr(label) } });
  btn.disabled = !ctx.dialogs;
  btn.addEventListener("click", async () => {
    if (!ctx.api || !ctx.dialogs) return;
    const name = format === "raw" ? baseName(path) : withExtension(extra.name ?? baseName(path), ext);
    const filters = [{ name: ctx.tr(filter), extensions: [ext] }];
    const dest = await ctx.dialogs.saveTo(inWorkDir(name), filters);
    if (!dest) return;
    ctx.clearError();
    try {
      await ctx.api.saveAs({ path, format, dest, ...extra });
      showNotice(ctx.notice, tf(ctx.lang, "saved", { path: dest }), ctx.tr("close"));
    } catch (e) {
      ctx.showError(toAppError(e));
    }
  });
  return btn;
}

/** Saves one file unchanged under a name the person picks; `api` is the client the path belongs to. */
export async function saveRaw(ctx: Ui, path: string, api: Pick<Api, "saveAs"> | null = ctx.api): Promise<void> {
  if (!api || !ctx.dialogs) return void showNotice(ctx.notice, ctx.tr("ctxSaveUnavailable"), ctx.tr("close"));
  const dest = await ctx.dialogs.saveTo(inWorkDir(baseName(path)), [{ name: ctx.tr("filterAll"), extensions: ["*"] }]);
  if (!dest) return;
  ctx.clearError();
  try {
    await api.saveAs({ path, format: "raw", dest });
    showNotice(ctx.notice, tf(ctx.lang, "saved", { path: dest }), ctx.tr("close"));
  } catch (e) {
    ctx.showError(toAppError(e));
  }
}

/** "Copy to work folder": the file as it is stored goes into the folder chosen in Settings (numbered, never replacing). */
export function workCopyButton(ctx: Ui, path: string): HTMLElement {
  const btn = h("button", { class: "btn", text: ctx.tr("workCopy"), attrs: { type: "button", title: ctx.tr("workCopyTip") } });
  btn.addEventListener("click", async () => {
    const dir = workDir();
    if (dir === "") return showNotice(ctx.notice, ctx.tr("workNeed"), ctx.tr("close"));
    if (!ctx.api) return;
    ctx.clearError();
    try {
      const to = await ctx.api.copyToFolder(path, dir);
      showNotice(ctx.notice, tf(ctx.lang, "workCopied", { path: to }), ctx.tr("close"));
    } catch (e) {
      ctx.showError(toAppError(e));
    }
  });
  return btn;
}

/** "Save all streams as WAV/MP3": a new folder in the work folder (or one the person picks) with a file per stream. */
function exportButton(ctx: Ui, label: Key, tip: Key, run: (api: NonNullable<Ui["api"]>, dir: string) => Promise<BankExport>): HTMLElement {
  const btn = h("button", { class: "btn", text: ctx.tr(label), attrs: { type: "button", title: ctx.tr(tip) } });
  btn.disabled = !ctx.dialogs && workDir() === "";
  btn.addEventListener("click", async () => {
    const dir = workDir() || (await ctx.dialogs?.pickFolder()) || "";
    if (dir === "" || !ctx.api) return;
    ctx.clearError();
    btn.disabled = true;
    try {
      const r = await run(ctx.api, dir);
      const failed = r.failed.length > 0 ? ` ${tf(ctx.lang, "exportFailedSome", { n: r.failed.length, first: r.failed[0] ?? "" })}` : "";
      showNotice(ctx.notice, tf(ctx.lang, "exportDone", { n: r.written, path: r.folder }) + failed, ctx.tr("close"));
    } catch (e) {
      ctx.showError(toAppError(e));
    } finally {
      btn.disabled = false;
    }
  });
  return btn;
}

/** "Save all streams as …" for a sound bank. */
export function exportBankButton(ctx: Ui, path: string, format: "wav" | "mp3" | "ogg"): HTMLElement {
  const label = format === "wav" ? "exportAllWav" : format === "mp3" ? "exportAllMp3" : "exportAllOgg";
  return exportButton(ctx, label, "exportAllTip", (api, dir) => api.exportBank(path, dir, format));
}

/** "Export folder with sub-folders" (files as stored) or "All textures as PNG" for the folder on screen. */
export function exportFolderButton(ctx: Ui, path: string, mode: "raw" | "png" | "dds" | "glb" | "obj" | "video" | "avi"): HTMLElement {
  const key = { raw: "exportTree", png: "exportTreePng", dds: "exportTreeDds", glb: "exportTreeGlb", obj: "exportTreeObj", video: "exportTreeVideo", avi: "exportTreeAvi" } as const;
  return exportButton(ctx, key[mode], "exportTreeTip", (api, dir) => api.exportFolder(path, dir, mode));
}
