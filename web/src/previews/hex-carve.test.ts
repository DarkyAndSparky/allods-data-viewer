// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Api } from "../api";
import { carveName, carvePanel } from "./hex-carve";

const piece = { offset: 0x40, len: 100, name: "PNG image", ext: "png", exact: true };
const tr = ((k: string): string => k) as never;
const flush = (): Promise<void> => new Promise((r) => setTimeout(r, 0));

describe("carve panel", () => {
  it("names a piece after the entry and the offset", () => {
    expect(carveName("a/b/Pack.pak", piece)).toBe("Pack_40.png");
    expect(carveName("x", { ...piece, ext: "" })).toBe("x_40.bin");
  });

  it("lists pieces, jumps and saves one through the dialog", async () => {
    const api = { hexCarve: vi.fn().mockResolvedValue([piece]), hexSaveRange: vi.fn().mockResolvedValue(100) } as unknown as Api;
    const jump = vi.fn();
    const saveTo = vi.fn().mockResolvedValue("/out/Pack_40.png");
    const el = carvePanel({ path: "Pack.pak", api, tr, jump, saveTo });
    el.querySelector<HTMLButtonElement>("button")?.click();
    await flush();
    const [open, save] = Array.from(el.querySelectorAll<HTMLButtonElement>(".hx-carve-row button"));
    open?.click();
    expect(jump).toHaveBeenCalledWith(0x40, 100);
    save?.click();
    await flush();
    expect(saveTo).toHaveBeenCalledWith("Pack_40.png");
    expect(api.hexSaveRange).toHaveBeenCalledWith("Pack.pak", 0x40, 100, "/out/Pack_40.png");
  });

  it("does nothing when the dialog is cancelled and disables saving without a dialog", async () => {
    const api = { hexCarve: vi.fn().mockResolvedValue([piece]), hexSaveRange: vi.fn() } as unknown as Api;
    const el = carvePanel({ path: "p", api, tr, jump: vi.fn(), saveTo: () => Promise.resolve(null) });
    el.querySelector<HTMLButtonElement>("button")?.click();
    await flush();
    el.querySelectorAll<HTMLButtonElement>(".hx-carve-row button")[1]?.click();
    await flush();
    expect(api.hexSaveRange).not.toHaveBeenCalled();
    const plain = carvePanel({ path: "p", api, tr, jump: vi.fn() });
    plain.querySelector<HTMLButtonElement>("button")?.click();
    await flush();
    expect(plain.querySelectorAll<HTMLButtonElement>(".hx-carve-row button")[1]?.disabled).toBe(true);
  });
});
