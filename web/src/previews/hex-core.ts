/** Pure helpers of the Hex workspace: formatting, patterns, the byte inspector, copy formats and the
 * heuristic analysis of a sample. The same analysis exists in Rust (`adv_core::hexlab`, `adv hex`);
 * these functions work on the bytes the workspace already holds. */

export interface DataInspectorValues {
  u8: string;
  i8: string;
  u16: string;
  i16: string;
  u32: string;
  i32: string;
  u64: string;
  i64: string;
  f32: string;
  f64: string;
  ascii: string;
}

export function formatHexByte(value: number): string {
  return (value & 0xff).toString(16).toUpperCase().padStart(2, "0");
}

export function formatOffset(offset: number): string {
  return Math.max(0, Math.trunc(offset)).toString(16).toUpperCase().padStart(8, "0");
}

export function toAscii(value: number): string {
  return value >= 0x20 && value <= 0x7e ? String.fromCharCode(value) : ".";
}

/** Parse decimal or 0x-prefixed offsets without accepting negative, fractional or unsafe values. */
export function parseHexOffset(raw: string): number | null {
  const value = raw.trim();
  if (!value) return null;
  const parsed = /^0x[0-9a-f]+$/i.test(value)
    ? Number.parseInt(value.slice(2), 16)
    : /^\d+$/.test(value)
      ? Number.parseInt(value, 10)
      : Number.NaN;
  return Number.isSafeInteger(parsed) && parsed >= 0 ? parsed : null;
}

export interface ParsedBytePattern {
  bytes: number[];
  mask: number[];
}

/** Parses `DE AD ?? EF` (also compact `DEAD??EF`) with `??` wildcard bytes. */
export function parseHexPattern(raw: string): ParsedBytePattern | null {
  const compact = raw.trim().replace(/[\s,:_-]+/g, "");
  if (!compact || compact.length % 2 !== 0 || compact.length > 512 || !/^(?:[0-9a-f]{2}|\?\?)+$/i.test(compact)) {
    return null;
  }
  const bytes: number[] = [];
  const mask: number[] = [];
  for (let i = 0; i < compact.length; i += 2) {
    const token = compact.slice(i, i + 2);
    if (token === "??") {
      bytes.push(0);
      mask.push(0);
    } else {
      bytes.push(Number.parseInt(token, 16));
      mask.push(0xff);
    }
  }
  return bytes.length > 0 && bytes.length <= 256 ? { bytes, mask } : null;
}

export type TextSearchEncoding = "ascii" | "utf8" | "utf16le" | "utf16be";

/** Encodes a literal text pattern in the selected byte encoding, with a 256-byte cap. */
export function parseEncodedTextPattern(raw: string, encoding: TextSearchEncoding): ParsedBytePattern | null {
  let bytes: number[];
  if (encoding === "ascii") {
    const codepoints = Array.from(raw, (char) => char.codePointAt(0) ?? 0);
    if (codepoints.some((code) => code > 0x7f)) return null;
    bytes = codepoints;
  } else if (encoding === "utf8") {
    bytes = Array.from(new TextEncoder().encode(raw));
  } else {
    bytes = [];
    for (let index = 0; index < raw.length; index++) {
      const code = raw.charCodeAt(index);
      if (encoding === "utf16le") bytes.push(code & 0xff, code >>> 8);
      else bytes.push(code >>> 8, code & 0xff);
    }
  }
  return bytes.length > 0 && bytes.length <= 256 ? { bytes, mask: bytes.map(() => 0xff) } : null;
}

/** Backward-compatible UTF-8 text pattern helper. */
export function parseTextPattern(raw: string): ParsedBytePattern | null {
  return parseEncodedTextPattern(raw, "utf8");
}

export function inspectBytes(bytes: Uint8Array, position: number, littleEndian: boolean): DataInspectorValues {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  const has = (length: number): boolean => position >= 0 && position + length <= bytes.length;
  const number = (value: number, digits = 8): string => Number.isFinite(value) ? value.toPrecision(digits) : String(value);
  return {
    u8: has(1) ? String(view.getUint8(position)) : "—",
    i8: has(1) ? String(view.getInt8(position)) : "—",
    u16: has(2) ? String(view.getUint16(position, littleEndian)) : "—",
    i16: has(2) ? String(view.getInt16(position, littleEndian)) : "—",
    u32: has(4) ? String(view.getUint32(position, littleEndian)) : "—",
    i32: has(4) ? String(view.getInt32(position, littleEndian)) : "—",
    u64: has(8) ? view.getBigUint64(position, littleEndian).toString() : "—",
    i64: has(8) ? view.getBigInt64(position, littleEndian).toString() : "—",
    f32: has(4) ? number(view.getFloat32(position, littleEndian), 7) : "—",
    f64: has(8) ? number(view.getFloat64(position, littleEndian), 12) : "—",
    ascii: has(1) ? toAscii(bytes[position] ?? 0) : "—",
  };
}

/** The class of a byte; the grid colours bytes by it. */
export type ByteClass = "null" | "ws" | "print" | "ctl" | "high";

/** Which class a byte belongs to (the same rule as `adv_core::hexlab::class_of`). */
export function classOf(byte: number): ByteClass {
  if (byte === 0) return "null";
  if (byte === 0x09 || byte === 0x0a || byte === 0x0d || byte === 0x20) return "ws";
  if (byte >= 0x21 && byte <= 0x7e) return "print";
  if (byte >= 0x80) return "high";
  return "ctl";
}

/** The ways a selection can be copied. */
export type CopyFormat = "hex" | "text" | "c" | "dump";

/** A selection as text: hex bytes, ASCII, a C array or a classic dump (`offset` is the first byte's offset). */
export function copyText(bytes: Uint8Array, format: CopyFormat, offset = 0, width = 16): string {
  const hex = Array.from(bytes, formatHexByte);
  if (format === "hex") return hex.join(" ");
  if (format === "text") return Array.from(bytes, toAscii).join("");
  if (format === "c") return `unsigned char data[${bytes.length}] = {\n${chunk(hex.map((b) => `0x${b}`), 12).map((row) => `  ${row.join(", ")}`).join(",\n")}\n};`;
  return chunk(Array.from(bytes), width)
    .map((row, i) => `${formatOffset(offset + i * width)}  ${row.map(formatHexByte).join(" ").padEnd(width * 3 - 1)}  ${row.map(toAscii).join("")}`)
    .join("\n");
}

function chunk<T>(items: T[], size: number): T[][] {
  const out: T[][] = [];
  for (let i = 0; i < items.length; i += size) out.push(items.slice(i, i + size));
  return out;
}
