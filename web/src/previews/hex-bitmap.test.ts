import { describe, expect, it } from "vitest";
import { bitmapPixels } from "./hex-bitmap";

describe("bitmapPixels", () => {
  it("reads grayscale rows of the given width", () => {
    const p = bitmapPixels(Uint8Array.from([0, 128, 255, 7, 9]), "gray", 2, 0);
    expect([p.width, p.height]).toEqual([2, 3]);
    expect(Array.from(p.data.slice(4, 8))).toEqual([128, 128, 128, 255]);
    expect(p.data[3 * 4 + 3]).toBe(255);
    expect(p.data[5 * 4 + 3]).toBe(0); // the cut-short row stays transparent
  });
  it("swaps channels for BGRA and keeps its alpha, RGB is opaque", () => {
    const bgra = bitmapPixels(Uint8Array.from([1, 2, 3, 4]), "bgra", 1, 0);
    expect(Array.from(bgra.data)).toEqual([3, 2, 1, 4]);
    const rgb = bitmapPixels(Uint8Array.from([1, 2, 3]), "rgb", 1, 0);
    expect(Array.from(rgb.data)).toEqual([1, 2, 3, 255]);
  });
  it("skips bytes, clamps the width and copes with no data", () => {
    expect(bitmapPixels(Uint8Array.from([9, 9, 5]), "gray", 8, 2).data[0]).toBe(5);
    expect(bitmapPixels(new Uint8Array(0), "rgb", 0, 0).height).toBe(0);
    expect(bitmapPixels(new Uint8Array(10), "gray", 99999, 0).width).toBe(4096);
  });
});
