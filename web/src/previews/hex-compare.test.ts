// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import { addRuns, hexComparePanel, COMPARE_PAGE } from "./hex-compare";

const tr = (k: string): string => k;
const flush = async (): Promise<void> => {
  for (let i = 0; i < 12; i++) await new Promise((r) => setTimeout(r, 0));
};

function fakes(runs: [number, number][], size: number) {
  const calls: number[] = [];
  const left = {
    readBinaryWindow: async (_p: string, offset: number, length: number) => ({ offset, total_size: size, bytes: new Array<number>(Math.min(length, size - offset)).fill(1) }),
    hexDiff: async (_p: string, _q: string, offset: number) => {
      calls.push(offset);
      return { runs: runs.filter(([o]) => o >= offset), next_offset: size, complete: true, a_size: size, b_size: size };
    },
  };
  const right = { readBinaryWindow: left.readBinaryWindow };
  return { left, right, calls };
}

const buttons = (el: HTMLElement): HTMLButtonElement[] => Array.from(el.querySelectorAll("button"));

describe("addRuns", () => {
  it("joins runs that touch or overlap and keeps the order", () => {
    const list: [number, number][] = [[0, 4]];
    addRuns(list, [[4, 2], [10, 1]]);
    expect(list).toEqual([[0, 6], [10, 1]]);
  });
});

describe("hexComparePanel", () => {
  it("jumps to the first, next and previous difference and says when there are no more", async () => {
    const f = fakes([[5, 2], [COMPARE_PAGE + 9, 1]], COMPARE_PAGE * 2);
    const el = hexComparePanel({ left: { api: f.left as never, path: "a.bin" }, right: { api: f.right as never, path: "b.bin", side: "b" }, tr: tr as never });
    document.body.append(el);
    await flush();
    const status = (): string => el.querySelector("[role=status]")?.textContent ?? "";
    expect(status()).toContain("1/2");
    expect(f.calls).toEqual([0]);
    const [, prev, next] = buttons(el);
    next?.click();
    await flush();
    expect(status()).toContain("2/2");
    expect(status()).toContain(`0x${COMPARE_PAGE.toString(16).toUpperCase().padStart(8, "0")}`);
    next?.click();
    await flush();
    expect(status()).toBe("hexCmpNoMore");
    prev?.click();
    await flush();
    expect(status()).toContain("1/2");
    // the grids colour the run: both sides have a marked byte at offset 5
    expect(el.querySelectorAll(".hx-b.mk").length).toBeGreaterThan(0);
  });

  it("reports identical files", async () => {
    const f = fakes([], 16);
    const el = hexComparePanel({ left: { api: f.left as never, path: "a" }, right: { api: f.right as never, path: "b", side: "b" }, tr: tr as never });
    await flush();
    expect(el.querySelector("[role=status]")?.textContent).toBe("hexCmpNone");
  });
});
