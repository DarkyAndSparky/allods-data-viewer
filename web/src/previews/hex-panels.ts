import { toAppError, type Api, type HexAnalysis } from "../api";
import { h } from "../dom";
import { carvePanel } from "./hex-carve";
import type { Key } from "../i18n";
import {
  copyText,
  formatHexByte,
  formatOffset,
  inspectBytes,
  parseEncodedTextPattern,
  parseHexPattern,
  type ByteClass,
  type ParsedBytePattern,
  type TextSearchEncoding,
} from "./hex-core";
import type { Range } from "./hex-grid";

type Tr = (key: Key) => string;

/** What the panels need from the workspace: the resource, the backend, the words and a way to show an offset. */
export interface PanelEnv {
  path: string;
  api: Api;
  tr: Tr;
  /** Shows the page that holds `offset` and selects `length` bytes from it. */
  jump(offset: number, length: number): void;
  saveTo?: (defaultName: string) => Promise<string | null>;
}

const PAGE_HITS = 100;
const MAX_HITS = 2000;
const ENTROPY_BLOCK = 1024;
const CLASS_LABELS: [ByteClass, Key][] = [
  ["null", "hexClassNull"],
  ["ws", "hexClassSpace"],
  ["print", "hexClassPrint"],
  ["ctl", "hexClassControl"],
  ["high", "hexClassHigh"],
]; // same order as `HexAnalysis.classes`

const hexOf = (n: number): string => `0x${formatOffset(n)}`;

/** The data inspector: the selection and the values that start at it, both byte orders side by side. */
export function inspectorPanel(tr: Tr): { el: HTMLElement; update(page: Uint8Array, base: number, range: Range | null): void } {
  const summary = h("p", { class: "hx-summary" });
  const table = h("table", { class: "hx-values" });
  const preview = h("p", { class: "hx-preview muted" });
  const el = h("div", { class: "hx-inspector" }, summary, table, preview);
  return {
    el,
    update(page, base, range) {
      table.replaceChildren();
      preview.textContent = "";
      if (!range) {
        summary.textContent = tr("hexSelectionNone");
        return;
      }
      const count = range.to - range.from + 1;
      summary.textContent = `${hexOf(base + range.from)}${count > 1 ? ` – ${hexOf(base + range.to)}` : ""} · ${count.toLocaleString()} B`;
      if (count > 1) preview.textContent = copyText(page.subarray(range.from, Math.min(range.to + 1, range.from + 48)), "text");
      const little = inspectBytes(page, range.from, true);
      const big = inspectBytes(page, range.from, false);
      table.append(h("thead", {}, h("tr", {}, h("th", { text: "" }), h("th", { text: tr("hexLittleEndian") }), h("th", { text: tr("hexBigEndian") }))));
      const body = h("tbody");
      for (const key of ["u8", "i8", "u16", "i16", "u32", "i32", "u64", "i64", "f32", "f64"] as const) {
        const single = key === "u8" || key === "i8";
        body.append(h("tr", {}, h("th", { text: key.toUpperCase() }), h("td", { text: little[key] }), h("td", { text: single ? "" : big[key] })));
      }
      table.append(body);
    },
  };
}

/** Byte search: hex with wildcards or text in four encodings; the backend scans in bounded pages. */
export function searchPanel(env: PanelEnv): HTMLElement {
  const { tr } = env;
  let pattern: ParsedBytePattern | null = null;
  let next = 0;
  let complete = true;
  let hits = 0;
  let scanned = 0;
  let running = false;
  let query = "";
  let activeMode = "hex";
  const modes: [string, Key][] = [["hex", "hexSearchHex"], ["ascii", "hexSearchAscii"], ["utf8", "hexSearchUtf8"], ["utf16le", "hexSearchUtf16LE"], ["utf16be", "hexSearchUtf16BE"], ["regex", "hexSearchRegex"]];
  const mode = h("select", { class: "hx-search-mode", attrs: { "aria-label": tr("hexSearchTitle") } });
  for (const [value, key] of modes) {
    const o = h("option", { text: tr(key) });
    o.value = value;
    mode.append(o);
  }
  const input = h("input", { class: "hx-search-input", attrs: { type: "text", placeholder: "DE AD ?? EF", "aria-label": tr("hexSearchPattern") } });
  const ignoreCase = h("input", { attrs: { type: "checkbox", "aria-label": tr("hexSearchIgnoreCase"), title: tr("hexSearchIgnoreCase") } });
  const go = h("button", { class: "btn", text: tr("hexSearchGo"), attrs: { type: "button" } });
  const more = h("button", { class: "btn", text: tr("hexSearchMore"), attrs: { type: "button" } });
  more.disabled = true;
  const status = h("p", { class: "muted hx-search-status", attrs: { role: "status", "aria-live": "polite" } });
  const results = h("div", { class: "hx-hits" });
  let activeCase = false;
  const stale = (): boolean => input.value !== query || mode.value !== activeMode || ignoreCase.checked !== activeCase;
  const disableStale = (): void => {
    if (pattern && stale()) more.disabled = true;
  };
  input.addEventListener("input", disableStale);
  mode.addEventListener("change", () => {
    input.placeholder = mode.value === "regex" ? String.raw`ID=\d{3}|\xDE\xAD.{2}` : "DE AD ?? EF";
    ignoreCase.hidden = mode.value !== "regex";
    disableStale();
  });
  ignoreCase.hidden = true;
  ignoreCase.addEventListener("change", disableStale);

  async function run(append: boolean): Promise<void> {
    if (running) return;
    if (append && stale()) {
      more.disabled = true;
      status.textContent = tr("hexSearchChanged");
      return;
    }
    const regex = mode.value === "regex";
    const parsed = regex ? { bytes: [], mask: [] } : mode.value === "hex" ? parseHexPattern(input.value) : parseEncodedTextPattern(input.value, mode.value as TextSearchEncoding);
    if (!parsed) {
      status.textContent = tr(mode.value === "hex" ? "hexSearchInvalidHex" : "hexSearchInvalidText");
      return;
    }
    if (!append) {
      pattern = parsed;
      query = input.value;
      activeMode = mode.value;
      activeCase = ignoreCase.checked;
      next = 0;
      hits = 0;
      scanned = 0;
      complete = false;
      results.replaceChildren();
    }
    if (!pattern || complete) return;
    running = true;
    go.disabled = more.disabled = true;
    status.textContent = tr("hexSearchRunning");
    try {
      let page: { found: [number, number][]; total: number };
      if (regex) {
        const r = await env.api.searchRegex(env.path, query, activeCase, next, PAGE_HITS);
        scanned += Math.max(0, r.next_offset - next);
        next = r.next_offset;
        complete = r.complete;
        page = { found: r.matches, total: r.total_size };
      } else {
        const r = await env.api.searchBinary(env.path, pattern.bytes, pattern.mask, next, PAGE_HITS);
        scanned += r.scanned_bytes;
        next = r.next_offset;
        complete = r.complete;
        page = { found: r.matches.map((o): [number, number] => [o, pattern?.bytes.length ?? 1]), total: r.total_size };
      }
      const accepted = page.found.slice(0, Math.max(0, MAX_HITS - hits));
      hits += accepted.length;
      const r = { total_size: page.total };
      for (const [offset, length] of accepted) {
        const b = h("button", { class: "btn hx-hit", text: `${hexOf(offset)}${regex ? ` +${length}` : ""}`, attrs: { type: "button", title: `${tr("hexSearchJump")}: ${hexOf(offset)}` } });
        b.addEventListener("click", () => env.jump(offset, length));
        results.append(b);
      }
      const changed = stale();
      const limit = hits >= MAX_HITS;
      const tail = changed ? "hexSearchChanged" : complete ? "hexSearchComplete" : limit ? "hexSearchLimitReached" : "hexSearchMoreAvailable";
      status.textContent = `${tr("hexSearchFound")}: ${hits}. ${tr("hexSearchScanned")}: ${scanned.toLocaleString()} / ${r.total_size.toLocaleString()}. ${tr(tail)}`;
      // an earlier page without hits does not end the search: sparse signatures may come later
      more.disabled = complete || changed || limit;
    } catch (e) {
      status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
      complete = true;
    } finally {
      running = false;
      go.disabled = false;
    }
  }
  go.addEventListener("click", () => void run(false));
  more.addEventListener("click", () => void run(true));
  input.addEventListener("keydown", (e) => {
    if (e.key === "Enter") go.click();
  });
  return h("div", { class: "hx-search" }, h("div", { class: "hx-search-bar" }, mode, input, ignoreCase, go, more), status, results);
}

/** The heuristic overview of the first 64 KiB: signature, entropy map, classes, strings, markers. */
export function analysisPanel(env: PanelEnv): { el: HTMLElement; load(): void } {
  const { tr } = env;
  const status = h("p", { class: "muted" });
  const body = h("div", { class: "hx-analysis" });
  let loaded = false;

  const list = (title: Key, rows: [string, number][], empty: Key): HTMLElement => {
    const box = h("div", { class: "hx-hits" });
    for (const [text, offset] of rows) {
      const b = h("button", { class: "btn hx-hit", text, attrs: { type: "button", title: `${tr("hexSearchJump")}: ${hexOf(offset)}` } });
      b.addEventListener("click", () => env.jump(offset, 0));
      box.append(b);
    }
    if (rows.length === 0) box.append(h("span", { class: "muted", text: tr(empty) }));
    return h("section", {}, h("h4", { text: tr(title) }), box);
  };

  const render = (a: HexAnalysis): void => {
    const level = a.entropy >= 7.5 ? "hexEntropyHigh" : a.entropy >= 5 ? "hexEntropyMedium" : "hexEntropyLow";
    const stats = h("div", { class: "hx-stats" });
    for (const [k, v] of [
      [tr("hexDetectedSignature"), a.signature],
      [tr("hexEntropy"), `${a.entropy.toFixed(3)} / 8 (${tr(level)})`],
      [tr("hexAnalysisSample"), `${a.sample_bytes.toLocaleString()} / ${a.total_size.toLocaleString()} B`],
    ] as const) stats.append(h("div", { class: "hx-stat" }, h("span", { class: "muted", text: k }), h("strong", { text: v })));

    const bar = h("div", { class: "hx-classbar", attrs: { role: "img", "aria-label": tr("hexClassesTitle") } });
    const legend = h("div", { class: "hx-legend" });
    for (const [i, [cls, key]] of CLASS_LABELS.entries()) {
      const share = a.sample_bytes ? ((a.classes[i] ?? 0) * 100) / a.sample_bytes : 0;
      const part = h("span", { class: `c-${cls}`, attrs: { title: `${tr(key)}: ${share.toFixed(1)}%` } });
      part.style.width = `${share}%`;
      bar.append(part);
      legend.append(h("span", { class: "hx-key" }, h("i", { class: `c-${cls}` }), `${tr(key)} ${share.toFixed(1)}%`));
    }

    const map = h("div", { class: "hx-entropy", attrs: { role: "group", "aria-label": tr("hexEntropyMap") } });
    a.blocks.forEach((bits, i) => {
      const cell = h("button", { class: "hx-eblock", attrs: { type: "button", title: `${hexOf(i * ENTROPY_BLOCK)}: ${bits.toFixed(2)} / 8` } });
      cell.style.height = `${Math.max(4, (bits / 8) * 100)}%`;
      cell.style.opacity = String(0.35 + (bits / 8) * 0.65);
      cell.addEventListener("click", () => env.jump(i * ENTROPY_BLOCK, 0));
      map.append(cell);
    });

    body.replaceChildren(
      stats,
      h("section", {}, h("h4", { text: tr("hexNotes") }), ...a.notes.map((n) => h("p", { class: "hx-note", text: n }))),
      h("section", {}, h("h4", { text: tr("hexClassesTitle") }), bar, legend),
      h("section", {}, h("h4", { text: tr("hexEntropyMap") }), map),
      list("hexExtractedStrings", a.strings.map((s) => [`${hexOf(s.offset)}  ${s.encoding}  ${s.text}`, s.offset]), "hexNoStrings"),
      list("hexStructure", a.structure.map((m) => [`${hexOf(m.offset)}  +${m.len.toLocaleString()}  ${m.label}`, m.offset]), "hexNoStructure"),
      list("hexEmbeddedMarkers", a.markers.map((m) => [`${hexOf(m.offset)}  ${m.name}`, m.offset]), "hexNoMarkers"),
      carvePanel(env),
      h("section", {}, h("h4", { text: tr("hexHeaderWords") }), h("div", { class: "hx-words" }, ...a.header_words.map((w) => h("div", { text: `${hexOf(w.offset)}  ${w.hex}  LE ${w.u32_le.toLocaleString()}  BE ${w.u32_be.toLocaleString()}  ${w.ascii}` })))),
      h("section", {}, h("h4", { text: tr("hexCommonBytes") }), h("p", { class: "hx-words", text: a.common.map(([byte, count]) => `${formatHexByte(byte)}: ${count}`).join(" · ") })),
    );
  };

  return {
    el: h("div", {}, status, body),
    load() {
      if (loaded) return;
      loaded = true;
      status.textContent = tr("hexStructureLoading");
      env.api
        .hexAnalysis(env.path)
        .then((r) => {
          render(r);
          status.textContent = tr("hexStructureHeuristicNotice");
        })
        .catch((e: unknown) => {
          loaded = false;
          status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
        });
    },
  };
}
