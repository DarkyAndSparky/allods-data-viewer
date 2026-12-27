import { toAppError, type Api, type BinaryWindow } from "../api";
import { h } from "../dom";
import type { Key } from "../i18n";
import { formatOffset } from "./hex-core";
import { makeGrid } from "./hex-grid";

/** One side of the comparison: the client's API and the path of the resource on it. */
export interface HexSide {
  api: Api;
  path: string;
}

export interface HexCompareEnv {
  left: HexSide;
  /** `side` is the client name (`"b"`) the Rust command reads the right resource from. */
  right: HexSide & { side?: string };
  tr: (key: Key) => string;
}

/** Bytes shown per page; the differing runs of the whole resource come from Rust. */
export const COMPARE_PAGE = 2048;
const WIDTH = 8;

/** Merges a run into a list that is sorted by offset, joining runs that touch. */
export function addRuns(into: [number, number][], more: [number, number][]): void {
  for (const [o, l] of more) {
    const last = into[into.length - 1];
    if (last && last[0] + last[1] >= o) last[1] = Math.max(last[1], o + l - last[0]);
    else into.push([o, l]);
  }
}

/**
 * Two files side by side in the HEX grid with the differing bytes coloured, and buttons for the
 * next and previous difference. Reading, comparing and merging the runs is done in Rust
 * (`hex_diff`); this only pages through them.
 */
export function hexComparePanel(env: HexCompareEnv): HTMLElement {
  const { tr } = env;
  const gridL = makeGrid(tr("hexDiffLeft"));
  const gridR = makeGrid(tr("hexDiffRight"));
  gridL.setWidth(WIDTH);
  gridR.setWidth(WIDTH);
  const runs: [number, number][] = [];
  let complete = false;
  let nextOffset = 0;
  let sizes: [number, number] = [0, 0];
  let cursor = -1;
  let ticket = 0;
  const status = h("p", { class: "muted", attrs: { role: "status", "aria-live": "polite" } });
  const btn = (text: string, on: () => void): HTMLButtonElement => {
    const b = h("button", { class: "btn", text, attrs: { type: "button" } });
    b.addEventListener("click", on);
    return b;
  };

  const fail = (e: unknown): void => {
    status.textContent = `${tr("hexReadFailed")}: ${toAppError(e).detail}`;
  };

  /** Asks Rust for the next page of runs; false when there is nothing more. */
  const fetchMore = async (): Promise<boolean> => {
    if (complete) return false;
    const d = await env.left.api.hexDiff(env.left.path, env.right.path, nextOffset, 2000, env.right.side ?? null);
    addRuns(runs, d.runs);
    complete = d.complete;
    nextOffset = d.next_offset;
    sizes = [d.a_size, d.b_size];
    return d.runs.length > 0 || !d.complete;
  };

  const show = async (offset: number, length: number): Promise<void> => {
    const mine = ++ticket;
    const start = Math.floor(offset / COMPARE_PAGE) * COMPARE_PAGE;
    let wl: BinaryWindow;
    let wr: BinaryWindow;
    try {
      [wl, wr] = await Promise.all([env.left.api.readBinaryWindow(env.left.path, start, COMPARE_PAGE), env.right.api.readBinaryWindow(env.right.path, start, COMPARE_PAGE)]);
    } catch (e) {
      return fail(e);
    }
    if (mine !== ticket) return;
    gridL.show(wl.offset, Uint8Array.from(wl.bytes));
    gridR.show(wr.offset, Uint8Array.from(wr.bytes));
    const here = runs.filter(([o, l]) => o < start + COMPARE_PAGE && o + l > start).map(([o, l]) => ({ offset: o, length: l }));
    gridL.setRanges(here);
    gridR.setRanges(here);
    const i = offset - start;
    const n = Math.max(1, Math.min(length, COMPARE_PAGE - i));
    if (wl.bytes.length > i) gridL.select(i, Math.min(wl.bytes.length - 1, i + n - 1));
    if (wr.bytes.length > i) gridR.select(i, Math.min(wr.bytes.length - 1, i + n - 1));
    const index = runs.findIndex(([o]) => o === cursor);
    status.textContent = `${index >= 0 ? `${index + 1}/` : ""}${runs.length}${complete ? "" : "+"} ${tr("hexCmpRuns")} \u00b7 0x${formatOffset(start)} \u00b7 ${sizes[0].toLocaleString()} B / ${sizes[1].toLocaleString()} B`;
  };

  const go = async (step: 1 | -1): Promise<void> => {
    try {
      let target: [number, number] | undefined;
      for (;;) {
        target = step === 1 ? runs.find(([o]) => o > cursor) : [...runs].reverse().find(([o]) => o < cursor);
        if (target || step === -1 || complete) break;
        status.textContent = tr("hexCmpScanning");
        await fetchMore();
      }
      if (!target) {
        status.textContent = runs.length === 0 && complete ? tr("hexCmpNone") : tr("hexCmpNoMore");
        return;
      }
      cursor = target[0];
      await show(target[0], target[1]);
    } catch (e) {
      fail(e);
    }
  };

  const bar = h("div", { class: "hx-search-bar" }, btn(tr("hexCmpFirst"), () => ((cursor = -1), void go(1))), btn(tr("hexCmpPrev"), () => void go(-1)), btn(tr("hexCmpNext"), () => void go(1)));
  const root = h(
    "section",
    { class: "hx-compare" },
    bar,
    status,
    h("div", { class: "hx-compare-grids" }, h("div", {}, h("strong", { text: tr("hexDiffLeft") }), gridL.el), h("div", {}, h("strong", { text: tr("hexDiffRight") }), gridR.el)),
  );
  // the first page, and the first difference found in the background
  void show(0, 0).then(() => go(1));
  return root;
}
