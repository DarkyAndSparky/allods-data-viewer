import { describe, expect, it } from "vitest";
import { PieceTable, assemble } from "./hex-pieces";

const orig = Uint8Array.from([0, 1, 2, 3, 4, 5, 6, 7]);
const read = (from: number, len: number): Promise<Uint8Array> => Promise.resolve(orig.slice(from, from + len));
const bytes = (t: PieceTable): Promise<number[]> => assemble(t, 0, t.size, read).then((b) => Array.from(b));

describe("piece table", () => {
  it("applies delete, insert and replace in order, as the CLI does", async () => {
    const t = new PieceTable(8, [
      { kind: "delete", offset: 2, length: 2 },
      { kind: "insert", offset: 2, bytes: [9, 9, 9] },
      { kind: "replace", offset: 1, bytes: [8, 8] },
      { kind: "insert", offset: 9, bytes: [0xaa] },
    ]);
    expect(t.size).toBe(10);
    expect(await bytes(t)).toEqual([0, 8, 8, 9, 9, 4, 5, 6, 7, 0xaa]);
    expect(t.structural).toBe(true);
    expect(t.changed()).toEqual([{ offset: 1, length: 4 }, { offset: 9, length: 1 }]);
  });

  it("builds a page from a window of the edited file", async () => {
    const t = new PieceTable(8, [{ kind: "insert", offset: 4, bytes: [0xff, 0xfe] }]);
    expect(Array.from(await assemble(t, 3, 4, read))).toEqual([3, 0xff, 0xfe, 4]);
    expect(Array.from(await assemble(t, 8, 10, read))).toEqual([6, 7]);
  });

  it("refuses a change that does not fit and keeps a replace-only file unstructural", () => {
    expect(() => new PieceTable(8, [{ kind: "delete", offset: 6, length: 3 }])).toThrow();
    expect(() => new PieceTable(8, [{ kind: "insert", offset: 9, bytes: [1] }])).toThrow();
    expect(() => new PieceTable(8, [{ kind: "replace", offset: 7, bytes: [1, 2] }])).toThrow();
    expect(new PieceTable(8, [{ kind: "replace", offset: 0, bytes: [1] }]).structural).toBe(false);
    expect(new PieceTable(0, [{ kind: "insert", offset: 0, bytes: [5] }]).size).toBe(1);
  });
});
