import { toAppError, type Api, type HexField, type HexTemplateInfo } from "../api";
import { h } from "../dom";
import type { HexRange } from "./hex-grid";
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
  changed(ranges: HexRange[]): void;
}

const PAGE = 100;
const KEY = (path: string): string => `hex.template:${path}`;

/** The byte ranges a field list covers (records and array headers have no bytes of their own). */
export function fieldRanges(fields: HexField[]): HexRange[] {
  // neighbouring fields get different colours of the palette of 8
  return fields.filter((f) => f.len > 0).slice(0, 2000).map((f, i) => ({ offset: f.offset, length: f.len, colour: i % 8 }));
}

/** Lays a JSON template over the start of the file (in Rust) and lists the named fields. */
export function mapPanel(env: MapEnv): HTMLElement {
  const { tr } = env;
  const box = h("textarea", { attrs: { "aria-label": tr("hexMapTemplate"), spellcheck: "false", placeholder: tr("hexMapTemplate") } });
  box.value = saved(KEY(env.path)) ?? "";
  const apply = h("button", { class: "btn", text: tr("hexMapApply"), attrs: { type: "button" } });
  // Templates for the formats of docs/formats, kept in Rust; the list is optional decoration.
  const library = h("select", { attrs: { "aria-label": tr("hexMapLibraryHint"), title: tr("hexMapLibraryHint") } });
  let builtins: HexTemplateInfo[] = [];
  const first = h("option", { text: tr("hexMapLibrary") });
  first.value = "";
  library.append(first);
  Promise.resolve()
    .then(() => env.api.hexTemplates())
    .then((list) => {
      builtins = list;
      for (const t of list) {
        const o = h("option", { text: t.name });
        o.value = t.name;
        library.append(o);
      }
    })
    .catch(() => undefined);
  // Templates whose rules (magic bytes, file name, exact fit) match this file, found in Rust.
  const suggested = h("div", { class: "hx-search-bar" });
  suggested.hidden = true;
  Promise.all([Promise.resolve().then(() => env.api.hexTemplates()), Promise.resolve().then(() => env.api.hexTemplateSuggest(env.path))])
    .then(([all, fits]) => {
      if (fits.length === 0) return;
      suggested.append(h("span", { class: "muted", text: `${tr("hexMapSuggested")}:` }));
      for (const f of fits) {
        const text = all.find((x) => x.name === f.name)?.text;
        if (text === undefined) continue;
        const b = h("button", { class: "btn", text: f.name, attrs: { type: "button", title: `${f.title} \u2014 ${f.why}` } });
        b.addEventListener("click", () => {
          box.value = text;
          apply.click();
        });
        suggested.append(b);
      }
      suggested.hidden = suggested.childElementCount < 2;
    })
    .catch(() => undefined);
  library.addEventListener("change", () => {
    const t = builtins.find((x) => x.name === library.value);
    if (t) box.value = t.text;
    library.value = "";
  });
  const clear = h("button", { class: "btn", text: tr("hexMapClear"), attrs: { type: "button" } });
  const status = h("p", { class: "muted" });
  const list = h("div", {});
  let fields: HexField[] = [];
  let shown = PAGE;
  let ticket = 0;

  const render = (): void => {
    // the same colours the grid draws (see fieldRanges)
    const colours = new Map(fields.filter((f) => f.len > 0).slice(0, 2000).map((f, i) => [f, i % 8] as const));
    const rows = fields.slice(0, shown).map((f) => {
      const b = h("button", {
        class: "btn hx-mark-text",
        text: `0x${formatOffset(f.offset)} +${f.len}  ${f.path} = ${f.value}`,
        attrs: { type: "button", title: `${f.type_name} ${f.path}` },
      });
      b.addEventListener("click", () => env.jump(f.offset, Math.max(1, f.len)));
      const c = colours.get(f);
      if (c !== undefined) b.classList.add(`hx-mark-c${c}`);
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
        status.textContent = `${r.name ? `${r.name}: ` : ""}${r.fields.length} ${tr("hexMapFields")}${r.truncated ? ` (${tr("hexMapTruncated")})` : ""}${r.inflated ? ` \u2014 ${tr("hexMapInflated")}` : ""}${r.error ? ` \u2014 ${r.error}` : ""}`;
        // inflated offsets are not offsets of the bytes on screen, so nothing is drawn there
        env.changed(r.inflated ? [] : fieldRanges(fields));
        render();
      })
      .catch((e: unknown) => {
        if (mine !== ticket) return;
        status.textContent = String(toAppError(e).detail);
      });
  });
  clear.addEventListener("click", () => {
    ++ticket;
    fields = [];
    status.textContent = "";
    env.changed([]);
    render();
  });
  render();
  return h("div", { class: "hx-marks" }, suggested, box, h("div", { class: "hx-search-bar" }, apply, library, clear), status, list);
}
