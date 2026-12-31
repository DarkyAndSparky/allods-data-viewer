// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { diffLines, foldContext, lineDiff, markedForCompare, markForCompare, type DiffLine } from "./compare";
import { nextZoom, ZOOM_MAX, ZOOM_MIN, wireCtrlWheelZoom, wirePanZoom } from "./previews/panzoom";

function rebuild(lines: DiffLine[], side: "a" | "b"): string[] {
  return lines.filter((l) => l.op === "same" || l.op === (side === "a" ? "del" : "add")).map((l) => l.text);
}

function lcs(a: string[], b: string[]): number {
  const t = Array.from({ length: a.length + 1 }, () => new Array<number>(b.length + 1).fill(0));
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--) (t[i] as number[])[j] = a[i] === b[j] ? ((t[i + 1] as number[])[j + 1] as number) + 1 : Math.max((t[i + 1] as number[])[j] as number, (t[i] as number[])[j + 1] as number);
  return (t[0] as number[])[0] as number;
}

describe("lineDiff", () => {
  it("marks added and removed lines", () => {
    const d = lineDiff(["a", "b", "c"], ["a", "x", "c", "d"]);
    expect(d?.map((l) => l.op + ":" + l.text)).toEqual(["same:a", "del:b", "add:x", "same:c", "add:d"]);
  });
  it("is all same for equal texts and handles empty sides", () => {
    expect(lineDiff(["a"], ["a"])?.every((l) => l.op === "same")).toBe(true);
    expect(lineDiff([], ["a"])).toEqual([{ op: "add", text: "a" }]);
    expect(lineDiff(["a"], [])).toEqual([{ op: "del", text: "a" }]);
  });
  it("compares big files with few edits at once", () => {
    const a = Array.from({ length: 200_000 }, (_, i) => `line ${i}`);
    const b = [...a];
    b[100] = "changed";
    b.splice(150_000, 0, "inserted");
    b.splice(199_000, 1);
    const t0 = Date.now();
    const { lines, coarse } = diffLines(a, b);
    expect(Date.now() - t0).toBeLessThan(3000);
    expect(coarse).toBe(false);
    expect(lines.filter((l) => l.op === "add").length).toBe(2);
    expect(lines.filter((l) => l.op === "del").length).toBe(2);
    expect(rebuild(lines, "a")).toEqual(a);
    expect(rebuild(lines, "b")).toEqual(b);
  });
  it("still answers for files that share nothing, as one block", () => {
    const a = Array.from({ length: 6000 }, (_, i) => `a${i}`);
    const b = Array.from({ length: 6000 }, (_, i) => `b${i}`);
    const { lines, coarse } = diffLines(a, b);
    expect(rebuild(lines, "a")).toEqual(a);
    expect(rebuild(lines, "b")).toEqual(b);
    expect(coarse || lines.filter((l) => l.op === "same").length === 0).toBe(true);
  });
  it("finds a shortest edit script (checked against the longest common subsequence)", () => {
    let seed = 7;
    const rnd = (n: number): number => (seed = (seed * 1103515245 + 12345) % 2147483648) % n;
    for (let t = 0; t < 300; t++) {
      const a = Array.from({ length: rnd(14) }, () => "xyz"[rnd(3)] as string);
      const b = Array.from({ length: rnd(14) }, () => "xyz"[rnd(3)] as string);
      const { lines } = diffLines(a, b);
      expect(rebuild(lines, "a")).toEqual(a);
      expect(rebuild(lines, "b")).toEqual(b);
      const edits = lines.filter((l) => l.op !== "same").length;
      expect(edits).toBe(a.length + b.length - 2 * lcs(a, b));
    }
  });
  it("folds long unchanged runs and keeps three lines around a change", () => {
    const lines: DiffLine[] = [
      ...Array.from({ length: 10 }, (_, i): DiffLine => ({ op: "same", text: `s${i}` })),
      { op: "add", text: "x" },
      ...Array.from({ length: 4 }, (_, i): DiffLine => ({ op: "same", text: `t${i}` })),
    ];
    const rows = foldContext(lines, 3);
    expect(rows.map((r) => (r.op === "fold" ? `fold${r.count}` : r.text))).toEqual(["fold7", "s7", "s8", "s9", "x", "t0", "t1", "t2", "t3"]);
  });
  it("remembers the marked file", () => {
    markForCompare({ name: "b.txt", source: "Allods 8.0", side: { kind: "text", text: "x", cut: false } });
    expect(markedForCompare()?.source).toBe("Allods 8.0");
    markForCompare(null);
    expect(markedForCompare()).toBeNull();
  });
});

describe("picture zoom", () => {
  it("zooms in and out in steps and stays in range", () => {
    expect(nextZoom(100, -1)).toBe(120);
    expect(nextZoom(120, 1)).toBe(100);
    expect(nextZoom(0, -1)).toBe(120);
    expect(nextZoom(ZOOM_MAX, -1)).toBe(ZOOM_MAX);
    expect(nextZoom(ZOOM_MIN, 1)).toBe(ZOOM_MIN);
  });
  it("shares Ctrl + wheel zoom behavior with document viewers", async () => {
    const wrap = document.createElement("div");
    const content = document.createElement("div");
    wrap.append(content);
    let z = 100;
    wireCtrlWheelZoom(wrap, () => content, () => z, (n) => { z = n; });
    const plain = new WheelEvent("wheel", { deltaY: -100, cancelable: true });
    wrap.dispatchEvent(plain);
    expect(z).toBe(100);
    expect(plain.defaultPrevented).toBe(false);
    const ctrl = new WheelEvent("wheel", { deltaY: -100, cancelable: true, ctrlKey: true });
    wrap.dispatchEvent(ctrl);
    expect(z).toBe(120);
    expect(ctrl.defaultPrevented).toBe(true);
    await Promise.resolve();
  });
  it("only Ctrl + wheel zooms; the plain wheel is left to scroll", () => {
    const wrap = document.createElement("div");
    const img = document.createElement("img");
    wrap.append(img);
    let z = 100;
    wirePanZoom(wrap, img, () => z, (n) => (z = n));
    const plain = new WheelEvent("wheel", { deltaY: -100, cancelable: true });
    wrap.dispatchEvent(plain);
    expect(z).toBe(100);
    expect(plain.defaultPrevented).toBe(false);
    const e = new WheelEvent("wheel", { deltaY: -100, cancelable: true, ctrlKey: true });
    wrap.dispatchEvent(e);
    expect(z).toBe(120);
    expect(e.defaultPrevented).toBe(true);
  });
});

describe("marking keeps the content", () => {
  it("keeps the text and where it came from after another folder is opened", async () => {
    const { captureMark } = await import("./compare");
    const ui = { rootLabel: "Allods 8.0", api: { preview: async () => ({ kind: "text", text: "hello", truncated: false }) } };
    const m = await captureMark(ui as never, "d/a.txt");
    expect(m?.source).toBe("Allods 8.0");
    ui.rootLabel = "Allods 5.0";
    expect(markedForCompare()?.side).toEqual({ kind: "text", text: "hello", cut: false });
    expect(markedForCompare()?.source).toBe("Allods 8.0");
  });
  it("captures a bounded raw window for formats without a dedicated visual diff", async () => {
    const { captureMark } = await import("./compare");
    const ui = {
      rootLabel: "x",
      api: {
        preview: async () => ({ kind: "model", vertices: 1, triangles: 1, stride: 1 }),
        readBinaryWindow: async () => ({ offset: 0, total_size: 4, bytes: [1, 2, 3, 4] }),
      },
    };
    expect(await captureMark(ui as never, "d/m.bin")).toEqual({
      name: "m.bin",
      source: "x",
      side: { kind: "binary", bytes: [1, 2, 3, 4], size: 4 },
      // kept so the compare window can checksum the left file later
      path: "d/m.bin",
      api: ui.api,
    });
  });
});

import { sideRows } from "./compare";
describe("sideRows", () => {
  it("pairs removed and added lines on one row", () => {
    const rows = sideRows([
      { op: "same", text: "a" },
      { op: "del", text: "b" },
      { op: "del", text: "c" },
      { op: "add", text: "B" },
      { op: "same", text: "d" },
    ] as never);
    expect(rows).toEqual([
      { l: "a", r: "a", kind: "same" },
      { l: "b", r: "B", kind: "change" },
      { l: "c", r: null, kind: "change" },
      { l: "d", r: "d", kind: "same" },
    ]);
  });
});
