// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { copyName, editPanel, parseHexBytes, patchPage } from "./hex-edit";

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
  it("patches only the bytes on the page, later edits over earlier ones", () => {
    const page = Uint8Array.from([0, 0, 0, 0]);
    const out = patchPage([{ offset: 6, bytes: Uint8Array.from([1, 2, 3]) }, { offset: 7, bytes: Uint8Array.from([9]) }], 4, page);
    expect(Array.from(out)).toEqual([0, 0, 1, 9]);
    expect(Array.from(page)).toEqual([0, 0, 0, 0]);
  });
});

describe("editPanel", () => {
  it("lists changes, undoes them and saves a copy through the API", async () => {
    const saved: unknown[] = [];
    const api = { hexSaveCopy: async (...a: unknown[]) => (saved.push(a), { bytes: 8, edits: 1 }) };
    let changes = 0;
    const p = editPanel({ path: "dir/m.bin", api: api as never, tr: ((k: string) => k) as never, selection: () => ({ offset: 2, length: 2 }), size: () => 8, saveTo: async (n) => `C:/out/${n}`, changed: () => changes++ });
    document.body.append(p.el);
    const [input] = p.el.querySelectorAll("input");
    const buttons = Array.from(p.el.querySelectorAll("button"));
    (input as HTMLInputElement).value = "DEAD";
    buttons[0]?.click();
    expect(changes).toBe(1);
    expect(p.ranges()).toEqual([{ offset: 2, length: 2 }]);
    expect(Array.from(p.patch(0, new Uint8Array(4)))).toEqual([0, 0, 0xde, 0xad]);
    buttons[2]?.click(); // save
    for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0));
    expect(saved).toEqual([["dir/m.bin", [[2, [0xde, 0xad]]], "C:/out/m_chg.bin"]]);
    buttons[1]?.click(); // undo
    expect(p.ranges()).toEqual([]);
    // bytes that would run past the end (offset 2 + 7 > 8) are refused
    (input as HTMLInputElement).value = "AABBCCDDEEFF11";
    buttons[0]?.click();
    expect(p.ranges()).toEqual([]);
  });
});
