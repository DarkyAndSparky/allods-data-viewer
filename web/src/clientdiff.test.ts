import { describe, expect, it } from "vitest";
import { filterDiff, parseDiff } from "./clientdiff";

const SAMPLE = [
  "A: C:\\a (144 archive(s))",
  "B: C:\\b (207 archive(s))",
  "~ data/Packs/Creatures.pak  (+2 -1 ~3)",
  "    + Creatures/New.bin",
  "    - Creatures/Old.bin",
  "    ... more files differ; raise --limit (0 shows all)",
  "~ data/Packs/Maps.pak  (+0 -0 ~1)",
  "Archives only in A: 1",
  "- data/Packs/BaseLoceng.pak",
  "Archives only in B: 2",
  "+ data/Packs/BaseLocrus.pak",
  "+ data/Packs/World_Kirah.pak",
  "Archives changed: 2",
  "Files in changed archives: +2 -1 ~4",
  "",
].join("\n");

describe("parseDiff", () => {
  it("reads the report of `adv diff`", () => {
    const d = parseDiff(SAMPLE);
    expect(d.rows.map((r) => [r.name, r.added, r.removed, r.changed])).toEqual([["data/Packs/Creatures.pak", 2, 1, 3], ["data/Packs/Maps.pak", 0, 0, 1]]);
    expect(d.rows[0]?.files).toEqual([{ sign: "+", path: "Creatures/New.bin" }, { sign: "-", path: "Creatures/Old.bin" }]);
    expect(d.rows[0]?.more).toBe(true);
    expect(d.onlyA).toEqual(["data/Packs/BaseLoceng.pak"]);
    expect(d.onlyB).toEqual(["data/Packs/BaseLocrus.pak", "data/Packs/World_Kirah.pak"]);
    expect([d.archivesChanged, d.added, d.removed, d.changed]).toEqual([2, 2, 1, 4]);
  });
  it("copes with an empty or unknown text", () => {
    expect(parseDiff("").rows).toEqual([]);
    expect(parseDiff("garbage\nmore garbage").onlyA).toEqual([]);
  });
  it("lists archives that could not be read", () => {
    expect(parseDiff("Archives that could not be read: 1\n! x.pak: damaged").unreadable).toEqual(["x.pak: damaged"]);
  });
});

describe("filterDiff", () => {
  it("keeps what matches the name of an archive or a file", () => {
    const d = parseDiff(SAMPLE);
    expect(filterDiff(d, "maps").rows.map((r) => r.name)).toEqual(["data/Packs/Maps.pak"]);
    const byFile = filterDiff(d, "new.bin");
    expect(byFile.rows.map((r) => r.name)).toEqual(["data/Packs/Creatures.pak"]);
    expect(byFile.rows[0]?.files).toEqual([{ sign: "+", path: "Creatures/New.bin" }]);
    expect(filterDiff(d, "kirah").onlyB).toEqual(["data/Packs/World_Kirah.pak"]);
    expect(filterDiff(d, "  ")).toBe(d);
  });
});
