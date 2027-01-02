import { h } from "./dom";
import type { Dialogs } from "./dialogs";
import type { Key } from "./i18n";

/** What a path box takes: a folder, an archive file, either of them, or a new archive to be written. */
export type PickMode = "folder" | "pak" | "either" | "newpak" | "image" | "bin" | "newbin";

/**
 * A path box with buttons that open the system file dialogs, so a path can be chosen in Explorer
 * instead of typed. Without dialogs (a plain browser) the box is returned alone.
 */
export function withBrowse(input: HTMLInputElement, mode: PickMode, dialogs: Dialogs | null, tr: (key: Key) => string): HTMLElement {
  const row = h("span", { class: "pathrow" }, input);
  if (!dialogs) return row;
  const d = dialogs;
  const filters = [{ name: tr("filterPak"), extensions: ["pak", "zip"] }];
  const add = (label: Key, tip: Key, pick: () => Promise<string | null>): void => {
    const b = h("button", { class: "btn", text: tr(label), attrs: { type: "button", title: tr(tip) } });
    b.addEventListener("click", () => {
      void pick().then((p) => {
        if (p === null || p === "") return;
        input.value = p;
        input.dispatchEvent(new Event("input", { bubbles: true }));
      });
    });
    row.append(b);
  };
  if (mode === "folder" || mode === "either") add("browseFolder", "browseFolderTip", () => d.pickFolder());
  if (mode === "pak" || mode === "either") add("browseFile", "browseFileTip", () => d.pickFile(filters));
  if (mode === "newpak") add("browseSave", "browseSaveTip", () => d.saveTo(input.value.split(/[\\/]/).pop() || "new.pak", filters));
  const pictures = [{ name: "PNG, DDS", extensions: ["png", "dds"] }];
  const bins = [{ name: "BIN", extensions: ["bin"] }];
  if (mode === "image") add("browseFile", "browseFileTip", () => d.pickFile(pictures));
  if (mode === "bin") add("browseFile", "browseFileTip", () => d.pickFile(bins));
  if (mode === "newbin") add("browseSave", "browseSaveTip", () => d.saveTo(input.value.split(/[\\/]/).pop() || "new.(Texture).bin", bins));
  return row;
}
