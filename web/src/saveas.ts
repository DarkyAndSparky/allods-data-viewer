import { showNotice } from "./notice";
import { toAppError } from "./api";
import { withExtension } from "./dialogs";
import { h } from "./dom";
import { tf, type Key } from "./i18n";
import { baseName } from "./paths";
import type { Api } from "./api";
import type { Ui } from "./ctx";

/** A "Save as…" button; the dialog and the export both run through the app commands. */
export function saveButton(
  ctx: Ui,
  label: Key,
  filter: Key,
  ext: string,
  format: "raw" | "png" | "wav" | "mp3" | "obj" | "glb" | "txt" | "html" | "xml",
  path: string,
  extra: { textureIndex?: number; index?: number; name?: string } = {},
): HTMLElement {
  const btn = h("button", { class: "btn", text: ctx.tr(label), attrs: { type: "button", title: ctx.tr(label) } });
  btn.disabled = !ctx.dialogs;
  btn.addEventListener("click", async () => {
    if (!ctx.api || !ctx.dialogs) return;
    const name = format === "raw" ? baseName(path) : withExtension(extra.name ?? baseName(path), ext);
    const filters = [{ name: ctx.tr(filter), extensions: [ext] }];
    const dest = await ctx.dialogs.saveTo(name, filters);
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
  const dest = await ctx.dialogs.saveTo(baseName(path), [{ name: ctx.tr("filterAll"), extensions: ["*"] }]);
  if (!dest) return;
  ctx.clearError();
  try {
    await api.saveAs({ path, format: "raw", dest });
    showNotice(ctx.notice, tf(ctx.lang, "saved", { path: dest }), ctx.tr("close"));
  } catch (e) {
    ctx.showError(toAppError(e));
  }
}
