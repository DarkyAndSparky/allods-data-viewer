import { describe, expect, it } from "vitest";
import { calculateByteDiff } from "./hex-diff";

describe("binary byte diff", () => {
  it("reports changed and added bytes with absolute offsets", () => {
    const differences = calculateByteDiff(
      { bytes: [0x10, 0x20, 0x30], size: 3 },
      { bytes: [0x10, 0x21, 0x30, 0x40], size: 4 },
    );
    expect(differences).toEqual([
      { offset: 1, left: 0x20, right: 0x21 },
      { offset: 3, left: null, right: 0x40 },
    ]);
  });

  it("returns an empty result for equal windows", () => {
    expect(calculateByteDiff({ bytes: [1, 2], size: 2 }, { bytes: [1, 2], size: 2 })).toEqual([]);
  });
});
