// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import { captureView, rememberFolder, restoreView } from "./relang";
import { showNotice } from "./notice";

describe("language switch keeps the view", () => {
  it("reopens the search, then the file", async () => {
    const host = document.createElement("div");
    host.innerHTML = '<input class="search">';
    const calls: string[] = [];
    const ui = {
      host,
      runSearch: async (q: string) => void calls.push(`search:${q}`),
      select: async (p: string) => void calls.push(`select:${p}`),
      showFolder: async (p: string) => void calls.push(`folder:${p}`),
    };
    const state = captureView({ selected: "data/a.bin", query: "ab" });
    await restoreView(ui as never, state);
    expect(calls).toEqual(["search:ab", "select:data/a.bin"]);
    expect(host.querySelector<HTMLInputElement>("input.search")?.value).toBe("ab");
  });

  it("reopens the folder when no file was open", async () => {
    rememberFolder("data/Packs");
    const calls: string[] = [];
    const ui = {
      host: document.createElement("div"),
      runSearch: async () => {},
      select: async () => {},
      showFolder: async (p: string) => void calls.push(p),
    };
    await restoreView(ui as never, captureView({ selected: "", query: "" }));
    expect(calls).toEqual(["data/Packs"]);
  });
});

describe("notice", () => {
  it("has a close button and hides itself", () => {
    vi.useFakeTimers();
    const box = document.createElement("div");
    showNotice(box, "Cleared", "Close");
    expect(box.hidden).toBe(false);
    box.querySelector("button")?.click();
    expect(box.hidden).toBe(true);
    showNotice(box, "Again", "Close");
    vi.advanceTimersByTime(10_000);
    expect(box.hidden).toBe(true);
    vi.useRealTimers();
  });
});
