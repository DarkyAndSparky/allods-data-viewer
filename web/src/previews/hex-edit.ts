import { toAppError, type Api, type HexOp } from "../api";
import { PieceTable } from "./hex-pieces";
import { h } from "../dom";
import type { Key } from "../i18n";
import { formatOffset } from "./hex-core";

/** Re-exported for callers: one change of the edited copy. */
export type { HexOp } from "../api";

export interface EditEnv {
  path: string;
  api: Api;
  tr: (key: Key) => string;
  /** The selected bytes as an absolute range, if any. */
  selection(): { offset: number; length: number } | null;
  /** Size of the original resource (what the changes are made to). */
  originalSize(): number;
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

/** The "Edit" tab: replace, insert and delete bytes, see the list of changes, undo, and save a copy (never the original). */
export function editPanel(env: EditEnv): { el: HTMLElement; table(): PieceTable; edited(): boolean; ranges(): { offset: number; length: number }[] } {
  const { tr } = env;
  const ops: HexOp[] = [];
  let table = new PieceTable(env.originalSize(), ops);
  const input = h("input", { attrs: { type: "text", placeholder: tr("hexEditBytes"), "aria-label": tr("hexEditBytes"), spellcheck: "false", autocomplete: "off" } });
  const button = (key: Key): HTMLButtonElement => h("button", { class: "btn", text: tr(key), attrs: { type: "button" } });
  const replace = button("hexEditReplace");
  const insert = button("hexEditInsert");
  const remove = button("hexEditDelete");
  const undo = button("hexEditUndo");
  const save = button("hexEditSave");
  const status = h("p", { class: "muted", attrs: { role: "status", "aria-live": "polite" } });
  const list = h("div", { class: "hx-edit-list" });
  const note = h("p", { class: "muted", text: tr("hexEditNote") });

  /** Applies the change list again; a list that does not fit is refused and nothing changes. */
  const rebuild = (next: HexOp[]): boolean => {
    try {
      table = new PieceTable(env.originalSize(), next);
    } catch {
      return false;
    }
    ops.splice(0, ops.length, ...next);
    return true;
  };
  const label = (e: HexOp): string => {
    const bytes = Array.from((e.bytes ?? []).slice(0, 16), (b) => b.toString(16).toUpperCase().padStart(2, "0")).join(" ");
    const more = (e.bytes?.length ?? 0) > 16 ? " \u2026" : "";
    return e.kind === "delete" ? `${tr("hexEditKindDelete")} 0x${formatOffset(e.offset)} \u2212${e.length ?? 0}` : `${tr(e.kind === "insert" ? "hexEditKindInsert" : "hexEditKindReplace")} 0x${formatOffset(e.offset)} +${e.bytes?.length ?? 0}  ${bytes}${more}`;
  };
  const render = (): void => {
    list.replaceChildren(
      ...ops.map((e, i) => {
        // taking back a change in the middle replays the rest; it is refused when a later change no longer fits
        const drop = h("button", { class: "btn", text: "\u21b6", attrs: { type: "button", title: tr("hexEditUndo"), "aria-label": tr("hexEditUndo") } });
        drop.addEventListener("click", () => {
          if (!rebuild(ops.filter((_, j) => j !== i))) return void (status.textContent = tr("hexEditUndoBlocked"));
          after();
        });
        return h("div", { class: "hx-edit-row" }, h("code", { text: label(e) }), drop);
      }),
    );
    undo.disabled = save.disabled = ops.length === 0;
    save.hidden = env.saveTo === undefined;
  };
  const after = (): void => {
    status.textContent = `${ops.length} ${tr("hexEditCount")} \u00b7 ${table.size.toLocaleString()} B`;
    render();
    env.changed();
  };
  const add = (op: HexOp): void => {
    if (!rebuild([...ops, op])) return void (status.textContent = tr("hexEditPastEnd"));
    after();
  };
  const typed = (): Uint8Array | null => {
    const bytes = parseHexBytes(input.value);
    if (!bytes) status.textContent = tr("hexEditBadBytes");
    return bytes;
  };

  replace.addEventListener("click", () => {
    const bytes = typed();
    if (!bytes) return;
    const sel = env.selection();
    if (!sel) return void (status.textContent = tr("hexSelectionNone"));
    add({ kind: "replace", offset: sel.offset, bytes: Array.from(bytes) });
  });
  // with no selection the bytes are appended
  insert.addEventListener("click", () => {
    const bytes = typed();
    if (!bytes) return;
    add({ kind: "insert", offset: env.selection()?.offset ?? table.size, bytes: Array.from(bytes) });
  });
  remove.addEventListener("click", () => {
    const sel = env.selection();
    if (!sel) return void (status.textContent = tr("hexSelectionNone"));
    add({ kind: "delete", offset: sel.offset, length: sel.length });
  });
  undo.addEventListener("click", () => {
    if (rebuild(ops.slice(0, -1))) after();
  });
  save.addEventListener("click", () => {
    const saveTo = env.saveTo;
    if (!saveTo || ops.length === 0) return;
    const name = env.path.split(/[\\/]/).pop() ?? env.path;
    void saveTo(copyName(name)).then(async (dest) => {
      if (dest === null) return;
      try {
        status.textContent = tr("hexEditSaving");
        const r = await env.api.hexSaveOps(env.path, ops.map((o) => ({ ...o })), dest);
        status.textContent = `${tr("hexEditSaved")}: ${dest} (${r.bytes.toLocaleString()} B, ${r.edits})`;
      } catch (e) {
        status.textContent = `${tr("hexEditFailed")}: ${toAppError(e).detail}`;
      }
    });
  });
  render();
  const fields = h("div", { class: "hx-fields" }, h("label", { class: "hx-fld" }, h("span", { text: tr("hexEditBytes") }), input));
  const el = h("div", { class: "hx-marks" }, note, fields, h("div", { class: "hx-search-bar" }, replace, insert, remove, undo, save), status, list);
  return {
    el,
    table: () => table,
    edited: () => ops.length > 0,
    ranges: () => table.changed(),
  };
}
