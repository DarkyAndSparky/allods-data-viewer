// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { DIFF_MAX_LINES, lineDiff, markedForCompare, markForCompare } from "./compare";
import { nextZoom, ZOOM_MAX, ZOOM_MIN, wirePanZoom } from "./previews/panzoom";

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
  it("refuses very long texts", () => {
    expect(lineDiff(new Array(DIFF_MAX_LINES + 1).fill("x"), ["x"])).toBeNull();
  });
  it("remembers the marked file", () => {
    markForCompare({ name: "b.txt", source: "Allods 8.0", side: { kind: "text", text: "x" } });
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
    expect(markedForCompare()?.side).toEqual({ kind: "text", text: "hello" });
    expect(markedForCompare()?.source).toBe("Allods 8.0");
  });
  it("refuses kinds that cannot be compared", async () => {
    const { captureMark } = await import("./compare");
    const ui = { rootLabel: "x", api: { preview: async () => ({ kind: "model", vertices: 1, triangles: 1, stride: 1 }) } };
    expect(await captureMark(ui as never, "d/m.bin")).toBeNull();
  });
});
