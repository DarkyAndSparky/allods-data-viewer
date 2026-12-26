import { toAppError, type Api, type HexField } from "../api";
import { h } from "../dom";
import type { Key } from "../i18n";
import { save, saved } from "../state";
import { formatOffset } from "./hex-core";

/** What the Data map panel needs from the workspace. */
export interface MapEnv {
  path: string;
  api: Api;
  tr: (key: Key) => string;
  jump(offset: number, length: number): void;
  /** Called with the byte ranges of the fields found (empty when cleared), to draw them in the grid. */
  changed(ranges: { offset: number; length: number }[]): void;
}

const PAGE = 100;
const KEY = (path: string): string => `hex.template:${path}`;

/** A small template that shows the format; it is a starting point to edit, not a format of the game. */
export const EXAMPLE_TEMPLATE = `{
  "name": "Example header",
  "endian": "little",
  "fields": [
    { "name": "magic", "type": "string", "len": 4 },
    { "name": "version", "type": "u32" },
    { "name": "count", "type": "u16" },
    { "name": "items", "type": "array", "count": "count",
      "fields": [ { "name": "id", "type": "u16" }, { "name": "size", "type": "u32" } ] }
  ]
}
`;

/** The byte ranges a field list covers (records and array headers have no bytes of their own). */
export function fieldRanges(fields: HexField[]): { offset: number; length: number }[] {
  return fields.filter((f) => f.len > 0).slice(0, 2000).map((f) => ({ offset: f.offset, length: f.len }));
}

/** Lays a JSON template over the start of the file (in Rust) and lists the named fields. */
export function mapPanel(env: MapEnv): HTMLElement {
  const { tr } = env;
  const box = h("textarea", { attrs: { "aria-label": tr("hexMapTemplate"), spellcheck: "false", placeholder: tr("hexMapTemplate") } });
  box.value = saved(KEY(env.path)) ?? "";
  const apply = h("button", { class: "btn", text: tr("hexMapApply"), attrs: { type: "button" } });
  const example = h("button", { class: "btn", text: tr("hexMapExample"), attrs: { type: "button" } });
  const clear = h("button", { class: "btn", text: tr("hexMapClear"), attrs: { type: "button" } });
  const status = h("p", { class: "muted" });
  const list = h("div", {});
  let fields: HexField[] = [];
  let shown = PAGE;
  let ticket = 0;

  const render = (): void => {
    const rows = fields.slice(0, shown).map((f) => {
      const b = h("button", {
        class: "btn hx-mark-text",
        text: `0x${formatOffset(f.offset)} +${f.len}  ${f.path} = ${f.value}`,
        attrs: { type: "button", title: `${f.type_name} ${f.path}` },
      });
      b.addEventListener("click", () => env.jump(f.offset, Math.max(1, f.len)));
      return b;
    });
    if (fields.length > shown) {
      const more = h("button", { class: "btn", text: `${tr("hexMapMore")} (${fields.length - shown})`, attrs: { type: "button" } });
      more.addEventListener("click", () => {
        shown += PAGE;
        render();
      });
      rows.push(more);
    }
    list.replaceChildren(...rows);
  };

  apply.addEventListener("click", () => {
    const mine = ++ticket;
    save(KEY(env.path), box.value);
    status.textContent = tr("hexMapRunning");
    env.api
      .hexTemplate(env.path, box.value)
      .then((r) => {
        if (mine !== ticket) return;
        fields = r.fields;
        shown = PAGE;
        status.textContent = `${r.name ? `${r.name}: ` : ""}${r.fields.length} ${tr("hexMapFields")}${r.truncated ? ` (${tr("hexMapTruncated")})` : ""}${r.error ? ` \u2014 ${r.error}` : ""}`;
        env.changed(fieldRanges(fields));
        render();
      })
      .catch((e: unknown) => {
        if (mine !== ticket) return;
        status.textContent = String(toAppError(e).detail);
      });
  });
  example.addEventListener("click", () => {
    box.value = EXAMPLE_TEMPLATE;
  });
  clear.addEventListener("click", () => {
    ++ticket;
    fields = [];
    status.textContent = "";
    env.changed([]);
    render();
  });
  render();
  return h("div", { class: "hx-marks" }, box, h("div", { class: "hx-search-bar" }, apply, example, clear), status, list);
}
