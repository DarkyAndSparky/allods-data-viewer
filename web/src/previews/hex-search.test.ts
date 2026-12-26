// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Api } from "../api";
import { searchPanel } from "./hex-panels";

const tr = ((k: string) => k) as never;

describe("regular-expression search", () => {
  it("sends the pattern and the case flag to the backend and jumps to a match with its length", async () => {
    const searchRegex = vi.fn().mockResolvedValue({ matches: [[16, 6], [300, 4]], next_offset: 400, complete: true, total_size: 400 });
    const searchBinary = vi.fn();
    const jump = vi.fn();
    const el = searchPanel({ path: "a.bin", api: { searchRegex, searchBinary } as unknown as Api, tr, jump });
    const mode = el.querySelector("select") as HTMLSelectElement;
    mode.value = "regex";
    mode.dispatchEvent(new Event("change"));
    const box = el.querySelector<HTMLInputElement>('input[type="checkbox"]');
    expect(box?.hidden).toBe(false);
    box?.click();
    (el.querySelector(".hx-search-input") as HTMLInputElement).value = String.raw`ID=\d+`;
    el.querySelector<HTMLButtonElement>(".hx-search-bar > .btn")?.click();
    await vi.waitFor(() => expect(el.querySelectorAll(".hx-hit").length).toBe(2));
    expect(searchRegex).toHaveBeenCalledWith("a.bin", String.raw`ID=\d+`, true, 0, 100);
    expect(searchBinary).not.toHaveBeenCalled();
    el.querySelectorAll<HTMLButtonElement>(".hx-hit")[0]?.click();
    expect(jump).toHaveBeenCalledWith(16, 6);
  });

  it("shows the reason when the pattern is refused", async () => {
    const searchRegex = vi.fn().mockRejectedValue({ code: "failed", detail: "regex parse error" });
    const el = searchPanel({ path: "a.bin", api: { searchRegex } as unknown as Api, tr, jump: vi.fn() });
    const mode = el.querySelector("select") as HTMLSelectElement;
    mode.value = "regex";
    mode.dispatchEvent(new Event("change"));
    (el.querySelector(".hx-search-input") as HTMLInputElement).value = "(";
    el.querySelector<HTMLButtonElement>(".hx-search-bar > .btn")?.click();
    await vi.waitFor(() => expect(el.textContent).toContain("regex parse error"));
  });
});
