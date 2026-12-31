import { describe, expect, it } from "vitest";
import { applyChannel, drawGrid, imageMime } from "./channels";

describe("applyChannel", () => {
  const px = () => new Uint8ClampedArray([10, 20, 30, 40, 1, 2, 3, 4]);
  it("rgb makes the picture opaque", () => {
    const p = px();
    applyChannel(p, "rgb");
    expect([...p]).toEqual([10, 20, 30, 255, 1, 2, 3, 255]);
  });
  it("alpha and single channels become grey", () => {
    const a = px();
    applyChannel(a, "a");
    expect([...a]).toEqual([40, 40, 40, 255, 4, 4, 4, 255]);
    const g = px();
    applyChannel(g, "g");
    expect([...g.slice(0, 4)]).toEqual([20, 20, 20, 255]);
  });
  it("rgba and a cut-off tail change nothing harmful", () => {
    const p = new Uint8ClampedArray([1, 2, 3, 4, 9, 9]);
    applyChannel(p, "r");
    expect([...p]).toEqual([1, 1, 1, 255, 9, 9]);
  });
});

describe("drawGrid", () => {
  it("draws the cell borders in red and leaves the inside alone", () => {
    const px = new Uint8ClampedArray(4 * 4 * 4);
    drawGrid(px, 4, 4, 2, 2);
    const at = (x: number, y: number): number[] => [...px.slice((y * 4 + x) * 4, (y * 4 + x) * 4 + 4)];
    expect(at(0, 0)).toEqual([255, 64, 64, 255]);
    expect(at(2, 1)).toEqual([255, 64, 64, 255]);
    expect(at(1, 1)).toEqual([0, 0, 0, 0]);
    expect(at(3, 3)).toEqual([255, 64, 64, 255]);
  });
});


describe("imageMime", () => {
  it("uses the source MIME for pass-through raster formats", () => {
    expect(imageMime("JPEG")).toBe("image/jpeg");
    expect(imageMime("JPG")).toBe("image/jpeg");
    expect(imageMime("GIF")).toBe("image/gif");
    expect(imageMime("BMP")).toBe("image/bmp");
  });
  it("keeps generated and game texture images as PNG", () => {
    expect(imageMime("PNG")).toBe("image/png");
    expect(imageMime("DXT5")).toBe("image/png");
    expect(imageMime("RGB565")).toBe("image/png");
  });
});
