import { describe, expect, it } from "vitest";
import { destPath, safeName } from "./batch-export";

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
});
