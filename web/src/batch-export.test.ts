import { describe, expect, it } from "vitest";
import { destPath, planBatch, safeName } from "./batch-export";

describe("batch export names", () => {
  it("rejects names that could leave the folder", () => {
    for (const n of ["", ".", "..", "a/b", "a\\b", "C:x", "a\0b"]) expect(safeName(n)).toBe(false);
    expect(safeName("Ship (Geometry).bin")).toBe(true);
  });
  it("joins with the separator of the chosen folder", () => {
    expect(destPath("C:\\out", "a.bin")).toBe("C:\\out\\a.bin");
    expect(destPath("C:\\out\\", "a.bin")).toBe("C:\\out\\a.bin");
    expect(destPath("/home/x", "a.bin")).toBe("/home/x/a.bin");
  });
  it("plans every file: nothing is dropped without being counted", () => {
    const names = [...Array.from({ length: 7000 }, (_, i) => `f${i}.bin`), "..", "a/b"];
    const plan = planBatch(names);
    expect(plan.items.length + plan.unsafe.length).toBe(names.length);
    expect(plan.unsafe).toEqual(["..", "a/b"]);
    expect(plan.renamed).toBe(0);
  });
  it("numbers names that clash apart from letter case", () => {
    const plan = planBatch(["A.bin", "a.bin", "a.BIN", "noext", "NOEXT"]);
    expect(plan.items.map((i) => i.dest)).toEqual(["A.bin", "a (2).bin", "a.BIN".replace("a.BIN", "a (3).BIN"), "noext", "NOEXT (2)"]);
    expect(plan.renamed).toBe(3);
  });
});
