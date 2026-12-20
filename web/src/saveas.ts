import { showNotice } from "./notice";
import { toAppError } from "./api";
import { withExtension } from "./dialogs";
import { h } from "./dom";
import { tf, type Key } from "./i18n";
import { baseName } from "./paths";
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
