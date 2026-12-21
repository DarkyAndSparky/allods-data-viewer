import { describe, expect, it } from "vitest";
import { buildTree, toCsv, total, type DiffEntry } from "./difftree";

const E: DiffEntry[] = [
  { path: "data/Packs/A.pak/x/a.txt", kind: "changed" },
  { path: "data/Packs/A.pak/x/b.txt", kind: "added" },
  { path: "data/Packs/B.pak/c.txt", kind: "removed" },
  { path: "top.txt", kind: "added" },
];

describe("tree of differences", () => {
  it("counts the differing files of every folder", () => {
    const t = buildTree(E);
    expect([t.added, t.removed, t.changed, total(t)]).toEqual([2, 1, 1, 4]);
    const packs = t.kids.get("data")?.kids.get("Packs");
    expect(packs && total(packs)).toBe(3);
    const x = packs?.kids.get("A.pak")?.kids.get("x");
    expect([x?.added, x?.changed, x?.files.length, x?.path]).toEqual([1, 1, 2, "data/Packs/A.pak/x"]);
    expect(t.files.map((f) => f.path)).toEqual(["top.txt"]);
  });
  it("writes a quoted CSV", () => {
    expect(toCsv([{ path: 'a"b,c', kind: "changed" }])).toBe('kind,path\nchanged,"a""b,c"\n');
  });
});
