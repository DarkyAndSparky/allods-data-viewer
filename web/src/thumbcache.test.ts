import { beforeEach, describe, expect, it } from "vitest";
import { cachedThumb, clearThumbs, rememberThumb } from "./thumbcache";

describe("thumbnail memory", () => {
  beforeEach(clearThumbs);
  it("gives back what was kept", () => {
    rememberThumb("a", new ArrayBuffer(4), "image/png");
    expect(cachedThumb("a")?.mime).toBe("image/png");
    expect(cachedThumb("b")).toBeUndefined();
  });
  it("keeps only small pictures and at most 400, oldest out first", () => {
    rememberThumb("big", new ArrayBuffer(400_000), "image/png");
    expect(cachedThumb("big")).toBeUndefined();
    for (let i = 0; i < 401; i++) rememberThumb(`k${i}`, new ArrayBuffer(1), "image/png");
    expect(cachedThumb("k0")).toBeUndefined();
    expect(cachedThumb("k400")).toBeDefined();
  });
  it("reading a picture keeps it young", () => {
    for (let i = 0; i < 400; i++) rememberThumb(`k${i}`, new ArrayBuffer(1), "image/png");
    cachedThumb("k0");
    rememberThumb("new", new ArrayBuffer(1), "image/png");
    expect(cachedThumb("k0")).toBeDefined();
    expect(cachedThumb("k1")).toBeUndefined();
  });
});
