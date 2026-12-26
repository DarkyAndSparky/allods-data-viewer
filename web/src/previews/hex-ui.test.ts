// @vitest-environment jsdom
import { describe, expect, it, vi } from "vitest";
import type { Api } from "../api";
import { mountHexViewer } from "./hex";

const flush = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));
const patterned = (offset: number, length: number, total: number): number[] =>
  Array.from({ length: Math.max(0, Math.min(length, total - offset)) }, (_, i) => (offset + i) & 0xff);

async function mount(api: Partial<Api>): Promise<HTMLElement> {
  localStorage.clear(); // preferences persist between viewers
  const container = document.createElement("div");
  mountHexViewer(container, "sample.bin", api as Api, (key) => key);
  await flush();
  return container;
}
const button = (root: HTMLElement, text: string): HTMLButtonElement => {
  const found = [...root.querySelectorAll("button")].find((b) => b.textContent === text || b.title === text);
  if (!found) throw new Error(`no button ${text}`);
  return found;
};
const input = (root: HTMLElement, cls: string): HTMLInputElement => root.querySelector<HTMLInputElement>(cls) as HTMLInputElement;
const cell = (root: HTMLElement, i: number): HTMLElement => root.querySelector<HTMLElement>(`.hx-b[data-i="${i}"]`) as HTMLElement;
const press = (el: Element, type = "mousedown", init: MouseEventInit = {}): void => void el.dispatchEvent(new MouseEvent(type, { bubbles: true, ...init }));
const pageSelect = (root: HTMLElement, value: string): void => {
  const s = root.querySelector<HTMLSelectElement>('select[aria-label="hexPageSize"]') as HTMLSelectElement;
  s.value = value;
  s.dispatchEvent(new Event("change"));
};

describe("Hex workspace", () => {
  it("loads a bounded page, selects a byte and advances to the next page", async () => {
    const requested: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        requested.push(offset);
        return { offset, total_size: 40000, bytes: patterned(offset, Math.min(length, 32), 40000) };
      },
    });
    expect(requested).toEqual([0]);
    expect(root.querySelectorAll(".hx-row")).toHaveLength(2);
    press(cell(root, 1));
    expect(root.querySelector(".hx-summary")?.textContent).toContain("00000001");
    button(root, "hexNext").click();
    await flush();
    expect(requested).toEqual([0, 16384]);
    expect(root.querySelector(".hx-row .hx-off")?.textContent).toBe("00004000");
  });

  it("uses bounded pages and never asks for more than 64 KiB", async () => {
    const requests: { offset: number; length: number }[] = [];
    const total = 20 * 1024 * 1024;
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        requests.push({ offset, length });
        return { offset, total_size: total, bytes: patterned(offset, length, total) };
      },
    });
    expect(requests[0]).toEqual({ offset: 0, length: 16384 });
    pageSelect(root, "65536");
    await flush();
    button(root, "hexNext").click();
    await flush();
    expect(requests.slice(-2)).toEqual([{ offset: 0, length: 65536 }, { offset: 65536, length: 65536 }]);
    expect(requests.every((r) => r.length <= 65536)).toBe(true);
    expect(root.querySelector(".hx-pages")?.textContent).toBe("/ 320");
  });

  it("navigates by page number", async () => {
    const requests: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        requests.push(offset);
        return { offset, total_size: 40 * 1024, bytes: patterned(offset, length, 40 * 1024) };
      },
    });
    expect(root.querySelector(".hx-pages")?.textContent).toBe("/ 3");
    const page = input(root, ".hx-num");
    page.value = "3";
    page.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter" }));
    await flush();
    expect(requests).toEqual([0, 32768]);
    expect(page.value).toBe("3");
  });

  it("jumps to an offset inside its page and selects that byte", async () => {
    const requests: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        requests.push(offset);
        return { offset, total_size: 20 * 1024, bytes: patterned(offset, length, 20 * 1024) };
      },
    });
    input(root, ".hx-offset").value = "100";
    button(root, "hexGo").click();
    await flush();
    expect(requests).toEqual([0, 0]);
    expect(root.querySelector(".hx-summary")?.textContent).toContain("00000064");
    expect(root.querySelector(".hx-b.sel")?.textContent).toBe("64");
  });

  it("clamps an offset beyond the end to the last real page", async () => {
    const requests: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        requests.push(offset);
        return { offset, total_size: 5000, bytes: patterned(offset, length, 5000) };
      },
    });
    pageSelect(root, "4096");
    await flush();
    input(root, ".hx-offset").value = "999999";
    button(root, "hexGo").click();
    await flush();
    expect(requests).toEqual([0, 0, 4096]);
    expect(root.querySelector(".hx-pages")?.textContent).toBe("/ 2");
    expect(root.querySelector(".hx-summary")?.textContent).toContain("00001387");
  });

  it("draws only the visible rows of a 64 KiB page", async () => {
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => ({ offset, total_size: 65536, bytes: patterned(offset, length, 65536) }),
    });
    pageSelect(root, "65536");
    await flush();
    expect(root.querySelectorAll(".hx-b").length).toBeLessThan(1000);
    expect(Number((root.querySelector(".hx-inner") as HTMLElement).style.height.replace("px", ""))).toBeGreaterThan(1000 * 22);
  });

  it("colours bytes by class and can switch colours and row width", async () => {
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0) => ({ offset, total_size: 5, bytes: [0, 0x20, 0x41, 0x01, 0xff] }),
    });
    expect([...root.querySelectorAll(".hx-b")].map((b) => [...b.classList].find((c) => c.startsWith("c-")))).toEqual(["c-null", "c-ws", "c-print", "c-ctl", "c-high"]);
    const grid = root.querySelector(".hx-grid") as HTMLElement;
    expect(grid.classList.contains("colours")).toBe(true);
    const colours = root.querySelector<HTMLInputElement>('input[type="checkbox"]') as HTMLInputElement;
    colours.checked = false;
    colours.dispatchEvent(new Event("change"));
    expect(grid.classList.contains("colours")).toBe(false);
    const width = root.querySelector<HTMLSelectElement>('select[aria-label="hexRowsWidth"]') as HTMLSelectElement;
    width.value = "8";
    width.dispatchEvent(new Event("change"));
    expect(root.querySelectorAll(".hx-head .hx-col")).toHaveLength(8);
  });

  it("selects a range with the mouse and the keyboard, and copies it", async () => {
    const writeText = vi.fn(async () => undefined);
    Object.defineProperty(navigator, "clipboard", { value: { writeText }, configurable: true });
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0) => ({ offset, total_size: 8, bytes: [1, 2, 3, 4, 0x41, 0x42, 6, 7] }),
    });
    press(cell(root, 1));
    press(cell(root, 3), "mouseover");
    press(document.body, "mouseup");
    expect(root.querySelectorAll(".hx-b.sel")).toHaveLength(3);
    expect(root.querySelector(".hx-selinfo")?.textContent).toContain("3 B");
    const grid = root.querySelector(".hx-grid") as HTMLElement;
    grid.dispatchEvent(new KeyboardEvent("keydown", { key: "ArrowRight", shiftKey: true, bubbles: true }));
    expect(root.querySelectorAll(".hx-b.sel")).toHaveLength(4);
    const copy = root.querySelector<HTMLSelectElement>('select[aria-label="hexCopy"]') as HTMLSelectElement;
    copy.value = "hex";
    copy.dispatchEvent(new Event("change"));
    await flush();
    expect(writeText).toHaveBeenCalledWith("02 03 04 41");
    expect(copy.value).toBe("");
    grid.dispatchEvent(new KeyboardEvent("keydown", { key: "a", ctrlKey: true, bubbles: true }));
    expect(root.querySelectorAll(".hx-b.sel")).toHaveLength(8);
  });

  it("shows a failed read in the workspace and retries", async () => {
    let fail = true;
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0) => {
        if (fail) throw new Error("denied");
        return { offset, total_size: 2, bytes: [1, 2] };
      },
    });
    const error = root.querySelector<HTMLElement>(".hx-error") as HTMLElement;
    expect(error.hidden).toBe(false);
    expect(error.textContent).toContain("hexReadFailed");
    fail = false;
    button(root, "hexRetry").click();
    await flush();
    expect(error.hidden).toBe(true);
    expect(root.querySelectorAll(".hx-b")).toHaveLength(2);
  });

  it("shows paged search results and jumps to a match", async () => {
    const reads: number[] = [];
    const searches: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        reads.push(offset);
        return { offset, total_size: 4096, bytes: patterned(offset, length, 4096) };
      },
      searchBinary: async (_p, _pattern, _mask, offset = 0) => {
        searches.push(offset);
        return offset === 0
          ? { matches: [10, 300], next_offset: 301, scanned_bytes: 301, complete: false, total_size: 4096 }
          : { matches: [900], next_offset: 4096, scanned_bytes: 3795, complete: true, total_size: 4096 };
      },
    });
    input(root, ".hx-search-input").value = "DE AD ?? EF";
    button(root, "hexSearchGo").click();
    await flush();
    expect(searches).toEqual([0]);
    expect(root.querySelectorAll(".hx-search .hx-hit")).toHaveLength(2);
    button(root, "hexSearchMore").click();
    await flush();
    expect(searches).toEqual([0, 301]);
    expect(root.querySelectorAll(".hx-search .hx-hit")).toHaveLength(3);
    (root.querySelector(".hx-search .hx-hit") as HTMLButtonElement).click();
    await flush();
    expect(reads.at(-1)).toBe(0);
    expect(root.querySelector(".hx-b.sel")?.textContent).toBe("0A");
    expect(root.querySelectorAll(".hx-b.hit").length).toBeGreaterThan(0);
  });

  it("sends UTF-16LE bytes and invalidates a stale continuation", async () => {
    let captured: number[] = [];
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => ({ offset, total_size: 4096, bytes: patterned(offset, length, 4096) }),
      searchBinary: async (_p, pattern) => {
        captured = pattern;
        return { matches: [16], next_offset: 17, scanned_bytes: 17, complete: false, total_size: 4096 };
      },
    });
    const mode = root.querySelector<HTMLSelectElement>(".hx-search-mode") as HTMLSelectElement;
    mode.value = "utf16le";
    mode.dispatchEvent(new Event("change"));
    const text = input(root, ".hx-search-input");
    text.value = "Allods";
    button(root, "hexSearchGo").click();
    await flush();
    expect(captured).toEqual([65, 0, 108, 0, 108, 0, 111, 0, 100, 0, 115, 0]);
    const more = button(root, "hexSearchMore");
    expect(more.disabled).toBe(false);
    text.value = "Changed";
    text.dispatchEvent(new Event("input"));
    expect(more.disabled).toBe(true);
  });

  it("continues a search whose first scan page had no matches", async () => {
    const offsets: number[] = [];
    const total = 20 * 1024 * 1024;
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => ({ offset, total_size: total, bytes: Array.from({ length }, () => 0x11) }),
      searchBinary: async (_p, _pattern, _mask, offset = 0) => {
        offsets.push(offset);
        return offset === 0
          ? { matches: [], next_offset: 8 * 1024 * 1024, scanned_bytes: 8 * 1024 * 1024, complete: false, total_size: total }
          : { matches: [9 * 1024 * 1024], next_offset: 9 * 1024 * 1024 + 1, scanned_bytes: 1024 * 1024, complete: false, total_size: total };
      },
    });
    input(root, ".hx-search-input").value = "DE AD BE EF";
    button(root, "hexSearchGo").click();
    await flush();
    const more = button(root, "hexSearchMore");
    expect(more.disabled).toBe(false);
    more.click();
    await flush();
    expect(offsets).toEqual([0, 8 * 1024 * 1024]);
    expect(root.querySelectorAll(".hx-search .hx-hit")).toHaveLength(1);
  });

  it("caps accumulated search results at 2000", async () => {
    let next = 0;
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => ({ offset, total_size: 10 * 1024 * 1024, bytes: Array.from({ length }, () => 0x11) }),
      searchBinary: async () => {
        const matches = Array.from({ length: 100 }, (_, i) => next + i);
        next += 100;
        return { matches, next_offset: next, scanned_bytes: 100, complete: false, total_size: 10 * 1024 * 1024 };
      },
    });
    input(root, ".hx-search-input").value = "00";
    button(root, "hexSearchGo").click();
    await flush();
    const more = button(root, "hexSearchMore");
    for (let page = 1; page < 20; page++) {
      more.click();
      await flush();
    }
    expect(root.querySelectorAll(".hx-search .hx-hit")).toHaveLength(2000);
    expect(more.disabled).toBe(true);
    expect(root.querySelector(".hx-search-status")?.textContent).toContain("hexSearchLimitReached");
  });

  it("asks the backend for the analysis only when its tab is opened and shows the result", async () => {
    const reads: number[] = [];
    let analyses = 0;
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0, length = 4096) => {
        reads.push(length);
        return { offset, total_size: 20 * 1024 * 1024, bytes: patterned(offset, length, 20 * 1024 * 1024) };
      },
      hexAnalysis: async () => {
        analyses++;
        return {
          sample_bytes: 65536, total_size: 20 * 1024 * 1024, signature: "DDS texture", entropy: 6.2,
          printable_percent: 40, zero_percent: 10, classes: [10, 20, 30, 5, 35], blocks: [1, 4, 8],
          strings: [{ offset: 8, encoding: "ASCII", text: "DDS texture payload" }],
          markers: [{ offset: 512, name: "PNG image" }],
          header_words: [{ offset: 0, hex: "44 44 53 20", u32_le: 0x20534444, u32_be: 0x44445320, ascii: "DDS " }],
          common: [[0, 100], [65, 7]],
          notes: ["Viewer kind: texture", "DDS texture: 8x4, 3 mip level(s), format DXT5"],
          structure: [{ offset: 0, len: 128, label: "DDS header" }],
        };
      },
    });
    expect(analyses).toBe(0);
    button(root, "hexTabAnalysis").click();
    await flush();
    expect(analyses).toBe(1);
    expect(reads).toEqual([16384]);
    const text = root.querySelector(".hx-analysis")?.textContent ?? "";
    expect(text).toContain("DDS texture payload");
    expect(text).toContain("PNG image");
    expect(text).toContain("DDS texture: 8x4");
    expect(root.querySelectorAll(".hx-classbar span")).toHaveLength(5);
    expect(root.querySelectorAll(".hx-eblock")).toHaveLength(3);
    button(root, "hexTabInspector").click();
    button(root, "hexTabAnalysis").click();
    await flush();
    expect(analyses).toBe(1);
  });

  it("shows both byte orders in the inspector", async () => {
    const root = await mount({
      readBinaryWindow: async (_p, offset = 0) => ({ offset, total_size: 4, bytes: [1, 2, 3, 4] }),
    });
    press(cell(root, 0));
    const row = [...root.querySelectorAll(".hx-values tbody tr")].find((r) => r.querySelector("th")?.textContent === "U32") as HTMLElement;
    expect([...row.querySelectorAll("td")].map((d) => d.textContent)).toEqual(["67305985", "16909060"]);
  });
});
