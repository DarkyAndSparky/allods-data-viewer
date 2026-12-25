// @vitest-environment jsdom
import { describe, expect, it } from "vitest";
import type { Api } from "../api";
import {
  formatHexByte,
  formatOffset,
  inspectBytes,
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
});
