import { toAppError, type Api } from "../api";
import { h } from "../dom";
import type { Key } from "../i18n";
import { formatOffset } from "./hex-core";

/** One replacement: `bytes` are written from `offset`; the size of the file never changes. */
export interface ByteEdit {
  offset: number;
  bytes: Uint8Array;
}

export interface EditEnv {
  path: string;
  api: Api;
  tr: (key: Key) => string;
  /** The selected bytes as an absolute range, if any. */
  selection(): { offset: number; length: number } | null;
  /** Size of the whole resource. */
  size(): number;
  /** Where to save the copy (a save dialog); absent outside the app. */
  saveTo?: (defaultName: string) => Promise<string | null>;
  /** Called after the list of edits changed. */
  changed(): void;
}

/** `DE AD be ef` or `0xDEADBEEF` as bytes; null for anything that is not whole hexadecimal bytes. */
export function parseHexBytes(text: string): Uint8Array | null {
  const digits = text.replace(/0x/gi, "").replace(/[\s,:-]/g, "");
  if (digits === "" || digits.length % 2 !== 0 || !/^[0-9a-fA-F]+$/.test(digits)) return null;
  const out = new Uint8Array(digits.length / 2);
  for (let i = 0; i < out.length; i++) out[i] = parseInt(digits.slice(i * 2, i * 2 + 2), 16);
  return out;
}

/** `Name.ext` becomes `Name_chg.ext`; a name without an extension gets `_chg` (as `adv hex patch`). */
export function copyName(name: string): string {
  const dot = name.lastIndexOf(".");
  return dot > 0 ? `${name.slice(0, dot)}_chg${name.slice(dot)}` : `${name}_chg`;
}

/** The bytes of a page with the edits applied, in the order they were made. */
export function patchPage(edits: ByteEdit[], pageOffset: number, page: Uint8Array): Uint8Array {
  const out = Uint8Array.from(page);
  for (const e of edits) {
    for (let i = 0; i < e.bytes.length; i++) {
      const at = e.offset + i - pageOffset;
      if (at >= 0 && at < out.length) out[at] = e.bytes[i] ?? 0;
    }
  }
  return out;
}

/** The "Edit" tab: replace bytes, see the list of changes, undo, and save a copy (never the original). */
export function editPanel(env: EditEnv): { el: HTMLElement; patch(offset: number, page: Uint8Array): Uint8Array; ranges(): { offset: number; length: number }[] } {
  const { tr } = env;
  const edits: ByteEdit[] = [];
  const input = h("input", { attrs: { type: "text", placeholder: tr("hexEditBytes"), "aria-label": tr("hexEditBytes"), spellcheck: "false", autocomplete: "off" } });
  const replace = h("button", { class: "btn", text: tr("hexEditReplace"), attrs: { type: "button" } });
  const undo = h("button", { class: "btn", text: tr("hexEditUndo"), attrs: { type: "button" } });
  const save = h("button", { class: "btn", text: tr("hexEditSave"), attrs: { type: "button" } });
  const status = h("p", { class: "muted", attrs: { role: "status", "aria-live": "polite" } });
  const list = h("div", { class: "hx-edit-list" });
  const note = h("p", { class: "muted", text: tr("hexEditNote") });

  const render = (): void => {
    list.replaceChildren(
      ...edits.map((e, i) => {
        const drop = h("button", { class: "btn", text: "\u21b6", attrs: { type: "button", title: tr("hexEditUndo"), "aria-label": tr("hexEditUndo") } });
        drop.addEventListener("click", () => {
          edits.splice(i, 1);
          render();
          env.changed();
        });
        const bytes = Array.from(e.bytes.slice(0, 16), (b) => b.toString(16).toUpperCase().padStart(2, "0")).join(" ");
        return h("div", { class: "hx-edit-row" }, h("code", { text: `0x${formatOffset(e.offset)} +${e.bytes.length}  ${bytes}${e.bytes.length > 16 ? " \u2026" : ""}` }), drop);
      }),
    );
    undo.disabled = save.disabled = edits.length === 0;
    save.hidden = env.saveTo === undefined;
  };

  replace.addEventListener("click", () => {
    const bytes = parseHexBytes(input.value);
    if (!bytes) return void (status.textContent = tr("hexEditBadBytes"));
    const sel = env.selection();
    if (!sel) return void (status.textContent = tr("hexSelectionNone"));
    if (sel.offset + bytes.length > env.size()) return void (status.textContent = tr("hexEditPastEnd"));
    edits.push({ offset: sel.offset, bytes });
    status.textContent = `${edits.length} ${tr("hexEditCount")}`;
    render();
    env.changed();
  });
  undo.addEventListener("click", () => {
    edits.pop();
    status.textContent = `${edits.length} ${tr("hexEditCount")}`;
    render();
    env.changed();
  });
  save.addEventListener("click", () => {
    const saveTo = env.saveTo;
    if (!saveTo || edits.length === 0) return;
    const name = env.path.split(/[\\/]/).pop() ?? env.path;
    void saveTo(copyName(name)).then(async (dest) => {
      if (dest === null) return;
      try {
        status.textContent = tr("hexEditSaving");
        const r = await env.api.hexSaveCopy(env.path, edits.map((e) => [e.offset, Array.from(e.bytes)]), dest);
        status.textContent = `${tr("hexEditSaved")}: ${dest} (${r.bytes.toLocaleString()} B, ${r.edits})`;
      } catch (e) {
        status.textContent = `${tr("hexEditFailed")}: ${toAppError(e).detail}`;
      }
    });
  });
  render();
  const fields = h("div", { class: "hx-fields" }, h("label", { class: "hx-fld" }, h("span", { text: tr("hexEditBytes") }), input));
  const el = h("div", { class: "hx-marks" }, note, fields, h("div", { class: "hx-search-bar" }, replace, undo, save), status, list);
  return {
    el,
    patch: (offset, page) => patchPage(edits, offset, page),
    ranges: () => edits.map((e) => ({ offset: e.offset, length: e.bytes.length })),
  };
}
