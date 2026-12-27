// @vitest-environment jsdom
import { beforeEach, describe, expect, it, vi } from "vitest";
import type { Api, HexSums } from "../api";
import { compareRows } from "../compare-sums";
import { cleanMarks, exportMarks, importMarks, loadMarks, storeMarks } from "./hex-marks-store";
import { matchSum, sumRows, sumsPanel } from "./hex-sums";

const sums: HexSums = {
  bytes: 3,
  crc32: "352441C2",
  adler32: "024D0127",
  md5: "900150983cd24fb0d6963f7d28e17f72",
  sha256: "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad",
};

describe("checksum comparison", () => {
  it("names the sum a pasted value is, ignoring case, spaces and 0x", () => {
    expect(matchSum(" 0x352441c2 ", sums)).toBe("CRC-32");
    expect(matchSum("90 01 50 98 3C D2 4F B0 D6 96 3F 7D 28 E1 7F 72", sums)).toBe("MD5");
    expect(matchSum("BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD", sums)).toBe("SHA-256");
    expect(matchSum("deadbeef", sums)).toBeNull();
    expect(matchSum("not hex", sums)).toBeNull();
  });

  it("lists the four sums in a fixed order", () => {
    expect(sumRows(sums).map(([n]) => n)).toEqual(["MD5", "SHA-256", "CRC-32", "Adler-32"]);
  });

  it("marks the rows of two files that agree and the ones that differ", () => {
    const rows = compareRows(sums, { ...sums, md5: "0".repeat(32), sha256: "1".repeat(64) });
    expect(rows.map((r) => r.same)).toEqual([false, false, true, true]);
  });

  it("asks the backend for the chosen range and shows the verdict for a pasted sum", async () => {
    const hexSums = vi.fn().mockResolvedValue(sums);
    const tr = (k: string): string => k;
    const el = sumsPanel({
      path: "a.bin",
      api: { hexSums } as unknown as Api,
      tr: tr as never,
      selection: () => ({ offset: 4, length: 2 }),
      page: () => ({ offset: 0, length: 16 }),
    });
    document.body.append(el);
    const scope = el.querySelector("select") as HTMLSelectElement;
    scope.value = "selection";
    el.querySelector<HTMLButtonElement>("button")?.click();
    await vi.waitFor(() => expect(el.querySelectorAll(".hx-sums-row").length).toBe(4));
    expect(hexSums).toHaveBeenCalledWith("a.bin", 4, 2);
    const input = el.querySelector("input") as HTMLInputElement;
    input.value = sums.crc32;
    input.dispatchEvent(new Event("input"));
    expect(el.querySelector(".hx-sums-verdict.ok")).not.toBeNull();
    input.value = "00";
    input.dispatchEvent(new Event("input"));
    expect(el.querySelector(".hx-sums-verdict.bad")).not.toBeNull();
    el.remove();
  });
});

describe("marks", () => {
  beforeEach(() => localStorage.clear());

  it("drops bad entries, sorts and limits the text", () => {
    const marks = cleanMarks([{ offset: 9, length: 1, label: "b" }, { offset: -1, length: 1 }, "x", { offset: 2, length: 0 }, { offset: 1, length: 4, label: "a".repeat(500), comment: 7 }]);
    expect(marks.map((m) => m.offset)).toEqual([1, 9]);
    expect(marks[0]?.label.length).toBe(120);
    expect(marks[0]?.comment).toBe("");
  });

  it("keeps the marks of each file apart and survives an export and import", () => {
    storeMarks("a.bin", [{ offset: 0, length: 4, label: "magic", comment: "header", colour: 2 }]);
    storeMarks("b.bin", [{ offset: 8, length: 2, label: "x", comment: "", colour: 0 }]);
    expect(loadMarks("a.bin")).toHaveLength(1);
    expect(loadMarks("b.bin")[0]?.offset).toBe(8);
    expect(importMarks(exportMarks("a.bin", loadMarks("a.bin")))).toEqual(loadMarks("a.bin"));
    storeMarks("a.bin", []);
    expect(loadMarks("a.bin")).toEqual([]);
  });

  it("keys marks by path and size, takes over old bare-path marks and drops bad colours", () => {
    storeMarks("c.bin", [{ offset: 1, length: 1, label: "old", comment: "", colour: 0 }]);
    expect(loadMarks("c.bin", 100)).toHaveLength(1); // stored before sizes were kept
    storeMarks("c.bin", [{ offset: 2, length: 2, label: "new", comment: "", colour: 5 }], 100);
    expect(loadMarks("c.bin", 100)[0]?.colour).toBe(5);
    expect(loadMarks("c.bin", 200)).toEqual([]); // a replaced file of another size: no stale marks
    expect(loadMarks("c.bin")).toEqual([]); // the bare entry was dropped
    expect(cleanMarks([{ offset: 0, length: 1, colour: 99 }])[0]?.colour).toBe(0);
  });

  it("refuses text that is not an export of the viewer", () => {
    expect(importMarks("{}")).toBeNull();
    expect(importMarks("nope")).toBeNull();
    expect(importMarks('{"format":"other","marks":[]}')).toBeNull();
  });
});
