// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { Api } from "../api";
import {
  analyzeBinarySample,
  formatHexByte,
  formatOffset,
  inspectBytes,
  mountHexViewer,
  parseHexOffset,
  parseHexPattern,
  parseEncodedTextPattern,
  parseTextPattern,
  toAscii,
} from "./hex";

describe("Hex Viewer helpers", () => {
  it("formats bytes and offsets consistently", () => {
    expect(formatHexByte(0)).toBe("00");
    expect(formatHexByte(255)).toBe("FF");
    expect(formatOffset(0x2a)).toBe("0000002A");
    expect(toAscii(0x41)).toBe("A");
    expect(toAscii(0)).toBe(".");
  });

  it("accepts decimal and hexadecimal offsets but rejects unsafe values", () => {
    expect(parseHexOffset("128")).toBe(128);
    expect(parseHexOffset("0x80")).toBe(128);
    expect(parseHexOffset("-1")).toBeNull();
    expect(parseHexOffset("1.5")).toBeNull();
    expect(parseHexOffset("0xG1")).toBeNull();
    expect(parseHexOffset("9007199254740992")).toBeNull();
  });

  it("parses exact and wildcard hex patterns", () => {
    expect(parseHexPattern("DE AD ?? EF")).toEqual({
      bytes: [0xde, 0xad, 0, 0xef],
      mask: [0xff, 0xff, 0, 0xff],
    });
    expect(parseHexPattern("DEAD??EF")).toEqual({
      bytes: [0xde, 0xad, 0, 0xef],
      mask: [0xff, 0xff, 0, 0xff],
    });
    expect(parseHexPattern("ABC")).toBeNull();
    expect(parseHexPattern("GG")).toBeNull();
  });

  it("encodes UTF-8 search strings and enforces the pattern limit", () => {
    expect(parseTextPattern("Allods")?.bytes).toEqual([65, 108, 108, 111, 100, 115]);
    expect(parseTextPattern("")).toBeNull();
    expect(parseTextPattern("x".repeat(257))).toBeNull();
  });

  it("encodes ASCII and UTF-16 text search in the selected byte order", () => {
    expect(parseEncodedTextPattern("Allods", "ascii")?.bytes).toEqual([65, 108, 108, 111, 100, 115]);
    expect(parseEncodedTextPattern("AΩ", "ascii")).toBeNull();
    expect(parseEncodedTextPattern("AΩ", "utf16le")?.bytes).toEqual([0x41, 0x00, 0xa9, 0x03]);
    expect(parseEncodedTextPattern("AΩ", "utf16be")?.bytes).toEqual([0x00, 0x41, 0x03, 0xa9]);
    expect(parseEncodedTextPattern("x".repeat(129), "utf16le")).toBeNull();
  });

  it("analyzes a bounded sample without claiming to parse an unknown format", () => {
    const sample = Uint8Array.from([
      0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a,
      ...new TextEncoder().encode("AllodsResource"),
      0, 0, 0, 0,
    ]);
    const analysis = analyzeBinarySample(sample, 20 * 1024 * 1024);
    expect(analysis.signature).toBe("PNG image");
    expect(analysis.sampleBytes).toBe(sample.length);
    expect(analysis.strings.some((hit) => hit.text === "AllodsResource")).toBe(true);
    expect(analysis.headerWords.length).toBeGreaterThan(0);
    expect(analysis.entropy).toBeGreaterThan(0);
    expect(analysis.entropy).toBeLessThanOrEqual(8);
  });

  it("extracts printable UTF-16LE strings with their byte offsets", () => {
    const sample = Uint8Array.from([0xff, 0xfe, 0x41, 0, 0x6c, 0, 0x6c, 0, 0x6f, 0, 0x64, 0, 0x73, 0, 0]);
    const analysis = analyzeBinarySample(sample, sample.length);
    expect(analysis.signature).toBe("UTF-16 little-endian text");
    expect(analysis.strings.some((hit) => hit.text === "Allods" && hit.encoding === "UTF-16LE" && hit.offset === 2)).toBe(true);
  });

  it("inspects integer values in both byte orders", () => {
    const bytes = Uint8Array.from([1, 2, 3, 4, 5, 6, 7, 8]);
    const little = inspectBytes(bytes, 0, true);
    const big = inspectBytes(bytes, 0, false);
    expect(little.u16).toBe("513");
    expect(big.u16).toBe("258");
    expect(little.u32).toBe("67305985");
    expect(big.u32).toBe("16909060");
    expect(little.u64).not.toBe("—");
    expect(little.ascii).toBe(".");
  });

  it("does not read beyond the available bytes", () => {
    const values = inspectBytes(Uint8Array.from([0xaa, 0xbb]), 1, true);
    expect(values.u8).toBe("187");
    expect(values.u16).toBe("—");
    expect(values.u32).toBe("—");
    expect(values.u64).toBe("—");
  });

  it("loads a bounded window, selects a byte and advances to the next window", async () => {
    const requested: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, _length: number) => {
        requested.push(offset);
        const bytes = Array.from({ length: Math.min(32, 8192 - offset) }, (_, index) => (offset + index) & 0xff);
        return { offset, total_size: 8192, bytes };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "sample.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));

    expect(requested).toEqual([0]);
    expect(container.querySelectorAll(".adv-hex-row")).toHaveLength(2);
    const secondByte = container.querySelector<HTMLButtonElement>('button[data-byte-index="1"]');
    expect(secondByte).not.toBeNull();
    secondByte?.click();
    expect(container.querySelector(".adv-hex-inspector strong")?.textContent).toContain("00000001");

    const next = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexNext");
    next?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requested).toEqual([0, 4096]);
    expect(container.querySelector(".adv-hex-row-offset")?.textContent).toBe("00001000");
  });

  it("uses selectable pages rather than loading a large file at once", async () => {
    const requests: { offset: number; length: number }[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        requests.push({ offset, length });
        const total = 20 * 1024 * 1024;
        return {
          offset,
          total_size: total,
          bytes: Array.from({ length: Math.min(length, total - offset) }, (_, index) => (offset + index) & 0xff),
        };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "large.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests[0]).toEqual({ offset: 0, length: 4096 });

    const pageSize = container.querySelector<HTMLSelectElement>(".adv-hex-page-size");
    expect(pageSize).not.toBeNull();
    if (pageSize) {
      pageSize.value = "65536";
      pageSize.dispatchEvent(new Event("change"));
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    const next = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexNext");
    next?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests.slice(-2)).toEqual([
      { offset: 0, length: 65536 },
      { offset: 65536, length: 65536 },
    ]);
    expect(requests.every((request) => request.length <= 65536)).toBe(true);
    expect(container.querySelector(".adv-hex-page-info")?.textContent).toContain("hexPageOf");
  });

  it("supports direct navigation by page number", async () => {
    const requests: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        requests.push(offset);
        const total = 40 * 1024;
        return { offset, total_size: total, bytes: Array.from({ length: Math.min(length, total - offset) }, () => 0x33) };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "pages.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(container.querySelector(".adv-hex-page-info")?.textContent).toBe("1hexPageOf10");

    const page = container.querySelector<HTMLInputElement>(".adv-hex-page-input");
    const go = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexGoPage");
    if (page) page.value = "3";
    go?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests).toEqual([0, 8192]);
    expect(container.querySelector(".adv-hex-page-info")?.textContent).toBe("3hexPageOf10");
  });

  it("aligns arbitrary offset jumps to a page and selects the requested byte", async () => {
    const requests: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        requests.push(offset);
        const total = 20 * 1024;
        return {
          offset, total_size: total,
          bytes: Array.from({ length: Math.min(length, total - offset) }, (_, index) => (offset + index) & 0xff),
        };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "offset-page.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const offsetInput = container.querySelector<HTMLInputElement>(".adv-hex-offset-input");
    const go = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexGo");
    if (offsetInput) offsetInput.value = "100";
    go?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests).toEqual([0, 0]);
    expect(container.querySelector(".adv-hex-inspector strong")?.textContent).toContain("00000064");
    expect(container.querySelector(".adv-hex-page-info")?.textContent).toBe("1hexPageOf5");
  });

  it("clamps an offset beyond EOF to the last real page", async () => {
    const requests: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        requests.push(offset);
        const total = 5000;
        const actualOffset = Math.min(offset, total);
        return {
          offset: actualOffset,
          total_size: total,
          bytes: Array.from({ length: Math.min(length, total - actualOffset) }, () => 0x44),
        };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "offset.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const offsetInput = container.querySelector<HTMLInputElement>(".adv-hex-offset-input");
    const go = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexGo");
    if (offsetInput) offsetInput.value = "999999";
    go?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests).toEqual([0, 4096]);
    expect(container.querySelector(".adv-hex-page-info")?.textContent).toBe("2hexPageOf2");
  });

  it("virtualizes rows so a 64 KiB page does not create 65 thousand byte buttons", async () => {
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => ({
        offset,
        total_size: 64 * 1024,
        bytes: Array.from({ length: Math.min(length, 64 * 1024 - offset) }, (_, index) => index & 0xff),
      }),
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "large.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const pageSize = container.querySelector<HTMLSelectElement>(".adv-hex-page-size");
    if (pageSize) {
      pageSize.value = "65536";
      pageSize.dispatchEvent(new Event("change"));
    }
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(container.querySelectorAll(".adv-hex-byte").length).toBeLessThan(1000);
    expect(Number(container.querySelector<HTMLElement>(".adv-hex-dump-inner")?.style.height.replace("px", "")))
      .toBeGreaterThan(1000 * 24);
  });

  it("shows paged binary search results and jumps to a match", async () => {
    const reads: number[] = [];
    const searches: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        reads.push(offset);
        return { offset, total_size: 4096, bytes: Array.from({ length: Math.min(length, 4096 - offset) }, (_, i) => i & 0xff) };
      },
      searchBinary: async (_path: string, _pattern: number[], _mask: number[], offset: number) => {
        searches.push(offset);
        return offset === 0
          ? { matches: [10, 300], next_offset: 301, scanned_bytes: 301, complete: false, total_size: 4096 }
          : { matches: [900], next_offset: 4096, scanned_bytes: 3795, complete: true, total_size: 4096 };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "sample.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const details = container.querySelector<HTMLDetailsElement>(".adv-hex-search");
    if (details) details.open = true;
    const input = container.querySelector<HTMLInputElement>(".adv-hex-search-input");
    if (input) input.value = "DE AD ?? EF";
    const search = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchGo");
    search?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(searches).toEqual([0]);
    expect(container.querySelectorAll(".adv-hex-search-hit")).toHaveLength(2);
    const more = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchMore");
    more?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(searches).toEqual([0, 301]);
    expect(container.querySelectorAll(".adv-hex-search-hit")).toHaveLength(3);
    (container.querySelector(".adv-hex-search-hit") as HTMLButtonElement).click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(reads.at(-1)).toBe(0);
  });

  it("sends UTF-16LE search bytes to the backend and invalidates stale continuation", async () => {
    let captured: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => ({
        offset, total_size: 4096, bytes: Array.from({ length: Math.min(length, 4096 - offset) }, () => 0x11),
      }),
      searchBinary: async (_path: string, pattern: number[]) => {
        captured = pattern;
        return { matches: [16], next_offset: 17, scanned_bytes: 17, complete: false, total_size: 4096 };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "utf16.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const mode = container.querySelector<HTMLSelectElement>(".adv-hex-search-mode");
    const input = container.querySelector<HTMLInputElement>(".adv-hex-search-input");
    if (mode) mode.value = "utf16le";
    mode?.dispatchEvent(new Event("change"));
    if (input) input.value = "Allods";
    const search = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchGo");
    search?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(captured).toEqual([65, 0, 108, 0, 108, 0, 111, 0, 100, 0, 115, 0]);
    const more = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchMore") as HTMLButtonElement;
    expect(more.disabled).toBe(false);
    if (input) input.value = "Changed";
    input?.dispatchEvent(new Event("input"));
    expect(more.disabled).toBe(true);
  });

  it("allows search continuation when an earlier scan page has no matches", async () => {
    const offsets: number[] = [];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => ({
        offset, total_size: 20 * 1024 * 1024, bytes: Array.from({ length }, () => 0x11),
      }),
      searchBinary: async (_path: string, _pattern: number[], _mask: number[], offset: number) => {
        offsets.push(offset);
        return offset === 0
          ? { matches: [], next_offset: 8 * 1024 * 1024, scanned_bytes: 8 * 1024 * 1024, complete: false, total_size: 20 * 1024 * 1024 }
          : { matches: [9 * 1024 * 1024], next_offset: 9 * 1024 * 1024 + 1, scanned_bytes: 1024 * 1024, complete: false, total_size: 20 * 1024 * 1024 };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "large.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const input = container.querySelector<HTMLInputElement>(".adv-hex-search-input");
    if (input) input.value = "DE AD BE EF";
    const search = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchGo");
    search?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    const more = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchMore") as HTMLButtonElement;
    expect(more.disabled).toBe(false);
    more.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(offsets).toEqual([0, 8 * 1024 * 1024]);
    expect(container.querySelectorAll(".adv-hex-search-hit")).toHaveLength(1);
  });

  it("caps accumulated search results to keep the result panel bounded", async () => {
    let next = 0;
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => ({
        offset, total_size: 10 * 1024 * 1024, bytes: Array.from({ length }, () => 0x11),
      }),
      searchBinary: async () => {
        const matches = Array.from({ length: 100 }, (_, index) => next + index);
        next += 100;
        return {
          matches,
          next_offset: next,
          scanned_bytes: 100,
          complete: false,
          total_size: 10 * 1024 * 1024,
        };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "many-hits.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    const input = container.querySelector<HTMLInputElement>(".adv-hex-search-input");
    if (input) input.value = "00";
    const search = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchGo");
    search?.click();
    await new Promise((resolve) => setTimeout(resolve, 0));
    const more = [...container.querySelectorAll("button")].find((button) => button.textContent === "hexSearchMore") as HTMLButtonElement;
    for (let page = 1; page < 20; page++) {
      more.click();
      await new Promise((resolve) => setTimeout(resolve, 0));
    }
    expect(container.querySelectorAll(".adv-hex-search-hit")).toHaveLength(2000);
    expect(more.disabled).toBe(true);
    expect(container.querySelector(".adv-hex-search-status")?.textContent).toContain("hexSearchLimitReached");
  });

  it("loads structure analysis only when the section is opened", async () => {
    const requests: { offset: number; length: number }[] = [];
    const sample = [0x44, 0x44, 0x53, 0x20, ...new TextEncoder().encode("DDS texture payload")];
    const api = {
      readBinaryWindow: async (_path: string, offset: number, length: number) => {
        requests.push({ offset, length });
        return { offset, total_size: 20 * 1024 * 1024, bytes: sample.slice(offset, offset + length) };
      },
    } as unknown as Api;
    const container = document.createElement("div");
    mountHexViewer(container, "large.bin", api, (key) => key);
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests).toEqual([{ offset: 0, length: 4096 }]);
    const details = container.querySelector<HTMLDetailsElement>(".adv-hex-structure");
    if (details) details.open = true;
    await new Promise((resolve) => setTimeout(resolve, 0));
    expect(requests).toEqual([{ offset: 0, length: 4096 }, { offset: 0, length: 65536 }]);
    expect(container.querySelector(".adv-hex-structure-body")?.textContent).toContain("DDS texture");
  });

});
