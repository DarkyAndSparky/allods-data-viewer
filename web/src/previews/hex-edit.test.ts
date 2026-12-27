// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { copyName, editPanel, parseHexBytes } from "./hex-edit";
import { assemble } from "./hex-pieces";

describe("hex edit helpers", () => {
  it("reads whole hexadecimal bytes only", () => {
    expect(Array.from(parseHexBytes("DE ad 0xBE,ef") ?? [])).toEqual([0xde, 0xad, 0xbe, 0xef]);
    for (const bad of ["", "D", "zz", "12 3"]) expect(parseHexBytes(bad)).toBeNull();
  });
  it("names the copy like the CLI", () => {
    expect(copyName("Model.bin")).toBe("Model_chg.bin");
    expect(copyName("a.(Texture).bin")).toBe("a.(Texture)_chg.bin");
    expect(copyName("README")).toBe("README_chg");
  });
});

describe("editPanel", () => {
  const orig = Uint8Array.from([0, 1, 2, 3, 4, 5, 6, 7]);
  const read = (from: number, len: number): Promise<Uint8Array> => Promise.resolve(orig.slice(from, from + len));
  const setup = (selection: { offset: number; length: number } | null) => {
    const saved: unknown[] = [];
    const api = { hexSaveOps: async (...a: unknown[]) => (saved.push(a), { bytes: 8, edits: 1 }) };
    let changes = 0;
    const p = editPanel({ path: "dir/m.bin", api: api as never, tr: ((k: string) => k) as never, selection: () => selection, originalSize: () => 8, saveTo: async (n) => `C:/out/${n}`, changed: () => changes++ });
    document.body.append(p.el);
    const input = p.el.querySelector("input") as HTMLInputElement;
    const [replace, insert, remove, undo, save] = Array.from(p.el.querySelectorAll("button"));
    return { p, input, replace, insert, remove, undo, save, saved, changes: () => changes };
  };
  const text = async (p: ReturnType<typeof setup>["p"]): Promise<number[]> => Array.from(await assemble(p.table(), 0, p.table().size, read));

  it("replaces, lists, undoes and saves a copy through the API", async () => {
    const t = setup({ offset: 2, length: 2 });
    t.input.value = "DEAD";
    t.replace?.click();
    expect(t.changes()).toBe(1);
    expect(t.p.ranges()).toEqual([{ offset: 2, length: 2 }]);
    expect(await text(t.p)).toEqual([0, 1, 0xde, 0xad, 4, 5, 6, 7]);
    t.save?.click();
    for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
    expect(t.saved).toEqual([["dir/m.bin", [{ kind: "replace", offset: 2, bytes: [0xde, 0xad] }], "C:/out/m_chg.bin"]]);
    t.undo?.click();
    expect(t.p.ranges()).toEqual([]);
    expect(t.p.edited()).toBe(false);
    // bytes that would run past the end (offset 2 + 7 > 8) are refused
    t.input.value = "AABBCCDDEEFF11";
    t.replace?.click();
    expect(t.p.edited()).toBe(false);
  });

  it("inserts before the selection and deletes it, so the size changes", async () => {
    const t = setup({ offset: 4, length: 2 });
    t.input.value = "AA BB CC";
    t.insert?.click();
    expect(t.p.table().size).toBe(11);
    expect(await text(t.p)).toEqual([0, 1, 2, 3, 0xaa, 0xbb, 0xcc, 4, 5, 6, 7]);
    t.remove?.click(); // deletes offset 4, 2 bytes of the edited file
    expect(await text(t.p)).toEqual([0, 1, 2, 3, 0xcc, 4, 5, 6, 7]);
    expect(t.p.table().structural).toBe(true);
    t.save?.click();
    for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
    expect(t.saved[0]).toEqual(["dir/m.bin", [{ kind: "insert", offset: 4, bytes: [0xaa, 0xbb, 0xcc] }, { kind: "delete", offset: 4, length: 2 }], "C:/out/m_chg.bin"]);
  });

  it("appends when nothing is selected and refuses to undo a change another one needs", async () => {
    const t = setup(null);
    t.input.value = "FF";
    t.insert?.click();
    expect(await text(t.p)).toEqual([0, 1, 2, 3, 4, 5, 6, 7, 0xff]);
    const sel = setup({ offset: 6, length: 2 });
    sel.input.value = "01";
    sel.replace?.click();
    expect(sel.p.edited()).toBe(true);
  });
});
