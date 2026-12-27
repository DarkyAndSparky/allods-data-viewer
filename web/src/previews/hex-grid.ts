import { h } from "../dom";
import { classOf, formatHexByte, formatOffset, toAscii } from "./hex-core";

/** Height of one row in pixels; rows are drawn only while they are in view. */
export const ROW_PX = 22;
const OVERSCAN = 6;
const GROUP = 8;

/** The selected byte range of the page (both ends included, in page indexes). */
/** A drawn byte range; `colour` is 0-7 for the palette of marks and template fields, 8 for edits. */
export interface HexRange {
  offset: number;
  length: number;
  colour?: number;
}

export interface Range {
  from: number;
  to: number;
}

/** The hex table of one page: offsets, bytes coloured by class, text column, a selectable range. */
export interface HexGrid {
  /** The scrolling element to put into the layout. */
  el: HTMLElement;
  /** Shows a page of bytes that starts at the absolute `offset`. */
  show(offset: number, bytes: Uint8Array): void;
  /** Replaces the bytes of the page on screen; the scroll position and the selection stay. */
  update(bytes: Uint8Array): void;
  /** Selects bytes (page indexes) and scrolls them into view. */
  select(from: number, to: number): void;
  /** Draws saved marks (absolute offsets) behind the bytes; they stay while pages change. */
  setRanges(ranges: HexRange[]): void;
  /** Marks a search match that starts at the selection. */
  mark(length: number): void;
  /** The current selection, if any. */
  selection(): Range | null;
  /** Changes the number of bytes per row (the page is redrawn). */
  setWidth(width: number): void;
  /** Turns the colouring of bytes by class on or off. */
  setColours(on: boolean): void;
  /** Called when the selection changes. */
  onSelect(listener: (range: Range | null) => void): void;
  /** Called when the keyboard asks for another page (-1, +1). */
  onPage(listener: (step: -1 | 1) => void): void;
  /** Called for Ctrl+C. */
  onCopy(listener: () => void): void;
}

/** Builds the grid; `label` names the table for screen readers, `columnLabel` the byte header. */
export function makeGrid(label: string): HexGrid {
  let bytes: Uint8Array = new Uint8Array();
  let base = 0;
  let width = 16;
  let sel: Range | null = null;
  let anchor = 0;
  let focus = 0;
  let matchLen = 0;
  let ranges: HexRange[] = [];
  let dragging = false;
  let selectListener: (r: Range | null) => void = () => undefined;
  let pageListener: (s: -1 | 1) => void = () => undefined;
  let copyListener: () => void = () => undefined;

  const head = h("div", { class: "hx-head" });
  const inner = h("div", { class: "hx-inner" });
  const layer = h("div", { class: "hx-layer" });
  inner.append(layer);
  const el = h("div", { class: "hx-grid colours", attrs: { tabindex: "0", role: "application", "aria-label": label } }, head, inner);

  const drawHead = (): void => {
    head.replaceChildren(h("span", { class: "hx-off", text: "" }));
    const cols = h("div", { class: "hx-bytes" });
    for (let i = 0; i < width; i++) cols.append(h("span", { class: `hx-col${i % GROUP === 0 && i > 0 ? " g" : ""}`, text: formatHexByte(i) }));
    head.append(cols);
  };

  const rows = (): number => Math.ceil(bytes.length / width);

  const draw = (): void => {
    const total = rows();
    inner.style.height = `${total * ROW_PX}px`;
    const view = Math.max(el.clientHeight - ROW_PX, ROW_PX) || 320;
    const first = Math.max(0, Math.floor(el.scrollTop / ROW_PX) - OVERSCAN);
    const last = Math.min(total, first + Math.ceil(view / ROW_PX) + OVERSCAN * 2);
    layer.style.top = `${first * ROW_PX}px`;
    const frag = document.createDocumentFragment();
    for (let r = first; r < last; r++) {
      const row = h("div", { class: "hx-row" });
      row.append(h("span", { class: "hx-off", text: formatOffset(base + r * width) }));
      const hex = h("div", { class: "hx-bytes" });
      const text = h("div", { class: "hx-text" });
      for (let i = r * width; i < Math.min(bytes.length, (r + 1) * width); i++) {
        const v = bytes[i] ?? 0;
        const abs = base + i;
        const hit = ranges.find((m) => abs >= m.offset && abs < m.offset + Math.max(1, m.length));
        const state = `${hit ? ` mk mc${hit.colour ?? 0}` : ""}${sel && i >= sel.from && i <= sel.to ? " sel" : ""}${matchLen > 0 && sel && i >= sel.from && i < sel.from + matchLen ? " hit" : ""}`;
        const cls = `c-${classOf(v)}${state}`;
        const b = h("span", { class: `hx-b ${cls}${i % width % GROUP === 0 && i % width > 0 ? " g" : ""}`, text: formatHexByte(v), attrs: { "data-i": String(i) } });
        hex.append(b);
        text.append(h("span", { class: `hx-t ${cls}`, text: toAscii(v), attrs: { "data-i": String(i) } }));
      }
      row.append(hex, text);
      frag.append(row);
    }
    layer.replaceChildren(frag);
  };

  const pick = (e: Event): number | null => {
    const t = e.target;
    if (!(t instanceof HTMLElement)) return null;
    const cell = t.closest<HTMLElement>("[data-i]");
    const i = cell ? Number(cell.dataset.i) : NaN;
    return Number.isInteger(i) && i >= 0 && i < bytes.length ? i : null;
  };
  /** Selects from the anchor `from` to the moving end `to` (page indexes, clamped to the page). */
  const set = (from: number, to: number, reveal: boolean): void => {
    if (bytes.length === 0) return;
    const clamp = (n: number): number => Math.max(0, Math.min(bytes.length - 1, n));
    anchor = clamp(from);
    focus = clamp(to);
    sel = { from: Math.min(anchor, focus), to: Math.max(anchor, focus) };
    if (reveal) {
      const top = Math.floor(focus / width) * ROW_PX;
      const room = el.clientHeight - ROW_PX * 2;
      if (top < el.scrollTop) el.scrollTop = top;
      else if (top + ROW_PX > el.scrollTop + room) el.scrollTop = top + ROW_PX - room;
    }
    draw();
    selectListener(sel);
  };

  el.addEventListener("scroll", draw, { passive: true });
  el.addEventListener("mousedown", (e) => {
    const i = pick(e);
    if (i === null) return;
    dragging = true;
    matchLen = 0;
    set(e.shiftKey && sel ? anchor : i, i, false);
    el.focus();
  });
  el.addEventListener("mouseover", (e) => {
    const i = pick(e);
    if (dragging && i !== null) set(anchor, i, false);
  });
  document.addEventListener("mouseup", () => (dragging = false));
  el.addEventListener("keydown", (e) => {
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key.toLowerCase() === "c" && sel) return void (e.preventDefault(), copyListener());
    if (mod && e.key.toLowerCase() === "a") {
      e.preventDefault();
      matchLen = 0;
      return set(0, bytes.length - 1, false);
    }
    const move = (to: number): void => {
      e.preventDefault();
      matchLen = 0;
      set(e.shiftKey ? anchor : to, to, true);
    };
    switch (e.key) {
      case "ArrowRight": return move(focus + 1);
      case "ArrowLeft": return move(focus - 1);
      case "ArrowDown": return move(focus + width);
      case "ArrowUp": return move(focus - width);
      case "Home": return move(focus - (focus % width));
      case "End": return move(focus - (focus % width) + width - 1);
      case "PageDown": return void (e.preventDefault(), pageListener(1));
      case "PageUp": return void (e.preventDefault(), pageListener(-1));
    }
  });

  drawHead();
  return {
    el,
    update(data) {
      bytes = data;
      draw();
    },
    show(offset, data) {
      base = offset;
      bytes = data;
      sel = null;
      matchLen = 0;
      el.scrollTop = 0;
      draw();
      selectListener(null);
    },
    select(from, to) {
      set(from, to, true);
    },
    setRanges(next) {
      ranges = next;
      draw();
    },
    mark(length) {
      matchLen = length;
      draw();
    },
    selection: () => sel,
    setWidth(w) {
      width = w;
      el.style.setProperty("--hx-cols", String(w));
      drawHead();
      draw();
      if (sel) set(anchor, focus, true);
    },
    setColours(on) {
      el.classList.toggle("colours", on);
    },
    onSelect(l) {
      selectListener = l;
    },
    onPage(l) {
      pageListener = l;
    },
    onCopy(l) {
      copyListener = l;
    },
  };
}
