/** Read-only, windowed binary inspector shared by all preview kinds. */

import { toAppError, type Api, type BinaryWindow } from "../api";
import type { Key } from "../i18n";

const DEFAULT_WINDOW_BYTES = 4096;
const MAX_SAMPLE_BYTES = 64 * 1024;
const SEARCH_PAGE_SIZE = 100;
const MAX_UI_SEARCH_HITS = 2000;
const ROW_BYTES = 16;
const ROW_HEIGHT_PX = 25;
const VIRTUAL_OVERSCAN_ROWS = 8;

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

export interface BinaryStringHit { offset: number; text: string; encoding: "ASCII" | "UTF-16LE" | "UTF-16BE" }
export interface BinaryHeaderWord { offset: number; hex: string; u32le: number; u32be: number; ascii: string }
export interface BinaryMarker { offset: number; name: string }
export interface BinaryAnalysis {
  sampleBytes: number;
  entropy: number;
  printablePercent: number;
  zeroPercent: number;
  signature: string;
  strings: BinaryStringHit[];
  headerWords: BinaryHeaderWord[];
  markers: BinaryMarker[];
  commonBytes: { byte: number; count: number }[];
}

const KNOWN_SIGNATURES: { name: string; bytes: number[] }[] = [
  { name: "PNG image", bytes: [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a] },
  { name: "JPEG image", bytes: [0xff, 0xd8, 0xff] },
  { name: "GIF image", bytes: [0x47, 0x49, 0x46, 0x38] },
  { name: "DDS texture", bytes: [0x44, 0x44, 0x53, 0x20] },
  { name: "ZIP archive", bytes: [0x50, 0x4b, 0x03, 0x04] },
  { name: "7-Zip archive", bytes: [0x37, 0x7a, 0xbc, 0xaf, 0x27, 0x1c] },
  { name: "GZIP stream", bytes: [0x1f, 0x8b] },
  { name: "XZ stream", bytes: [0xfd, 0x37, 0x7a, 0x58, 0x5a, 0x00] },
  { name: "Ogg container", bytes: [0x4f, 0x67, 0x67, 0x53] },
  { name: "RIFF container", bytes: [0x52, 0x49, 0x46, 0x46] },
  { name: "FMOD FSB5 bank", bytes: [0x46, 0x53, 0x42, 0x35] },
  { name: "Windows executable", bytes: [0x4d, 0x5a] },
  { name: "ELF executable", bytes: [0x7f, 0x45, 0x4c, 0x46] },
  { name: "SQLite database", bytes: [0x53, 0x51, 0x4c, 0x69, 0x74, 0x65] },
  { name: "BEV/FEV marker", bytes: [0x46, 0x45, 0x56, 0x31] },
];

function indexOfBytes(haystack: Uint8Array, needle: number[], from: number): number {
  outer: for (let i = Math.max(0, from); i <= haystack.length - needle.length; i++) {
    for (let j = 0; j < needle.length; j++) if (haystack[i + j] !== needle[j]) continue outer;
    return i;
  }
  return -1;
}

function extractPrintableStrings(sample: Uint8Array, maxStrings = 100): BinaryStringHit[] {
  const found: BinaryStringHit[] = [];
  const minLength = 4;

  // ASCII / UTF-8-compatible runs. Multibyte UTF-8 is deliberately left to text search.
  let runStart = -1;
  for (let i = 0; i <= sample.length; i++) {
    const byte = sample[i] ?? 0;
    const printable = i < sample.length && byte >= 0x20 && byte <= 0x7e;
    if (printable && runStart < 0) runStart = i;
    if ((!printable || i === sample.length) && runStart >= 0) {
      if (i - runStart >= minLength) {
        found.push({
          offset: runStart,
          text: Array.from(sample.subarray(runStart, i), (value) => String.fromCharCode(value)).join(""),
          encoding: "ASCII",
        });
      }
      runStart = -1;
    }
  }

  // Many Windows/game formats store labels as UTF-16. Keep this heuristic limited to printable
  // Basic Latin code units so random binary pairs do not turn into misleading strings.
  const scanUtf16 = (littleEndian: boolean, alignment: number): void => {
    let start = -1;
    let text = "";
    const flush = (end: number): void => {
      if (start >= 0 && text.length >= minLength) {
        found.push({ offset: start, text, encoding: littleEndian ? "UTF-16LE" : "UTF-16BE" });
      }
      start = -1;
      text = "";
    };
    for (let offset = alignment; offset + 1 < sample.length; offset += 2) {
      const a = sample[offset] ?? 0;
      const b = sample[offset + 1] ?? 0;
      const code = littleEndian ? a | (b << 8) : (a << 8) | b;
      const printable = code >= 0x20 && code <= 0x7e;
      if (printable) {
        if (start < 0) start = offset;
        text += String.fromCharCode(code);
      } else {
        flush(offset);
      }
    }
    flush(sample.length);
  };
  scanUtf16(true, 0);
  scanUtf16(true, 1);
  scanUtf16(false, 0);
  scanUtf16(false, 1);

  found.sort((a, b) => a.offset - b.offset);
  const filtered: BinaryStringHit[] = [];
  let coveredUntil = -1;
  for (const hit of found) {
    if (hit.offset < coveredUntil) continue;
    filtered.push(hit);
    coveredUntil = hit.offset + hit.text.length * (hit.encoding === "ASCII" ? 1 : 2);
    if (filtered.length >= maxStrings) break;
  }
  return filtered;
}

/** Heuristic-only overview based on a bounded sample; it never claims to parse an unknown format. */
export function analyzeBinarySample(sample: Uint8Array, totalSize: number): BinaryAnalysis {
  const counts = new Uint32Array(256);
  let printable = 0;
  let zeros = 0;
  for (const byte of sample) {
    counts[byte] = (counts[byte] ?? 0) + 1;
    if ((byte >= 0x20 && byte <= 0x7e) || byte === 0x09 || byte === 0x0a || byte === 0x0d) printable++;
    if (byte === 0) zeros++;
  }
  let entropy = 0;
  if (sample.length) {
    for (const count of counts) if (count) {
      const probability = count / sample.length;
      entropy -= probability * Math.log2(probability);
    }
  }
  let signature = KNOWN_SIGNATURES.find((item) => item.bytes.every((byte, i) => sample[i] === byte))?.name
    ?? "Unknown / no known header signature";
  if (sample.length >= 3 && sample[0] === 0xef && sample[1] === 0xbb && sample[2] === 0xbf) signature = "UTF-8 text (BOM)";
  else if (sample.length >= 2 && sample[0] === 0xff && sample[1] === 0xfe) signature = "UTF-16 little-endian text";
  else if (sample.length >= 2 && sample[0] === 0xfe && sample[1] === 0xff) signature = "UTF-16 big-endian text";
  else if (sample.length >= 2 && sample[0] === 0x78 && [0x01, 0x5e, 0x9c, 0xda].includes(sample[1] ?? 0)) signature = "Zlib stream";
  const strings = extractPrintableStrings(sample);
  const markers: BinaryMarker[] = [];
  for (const known of KNOWN_SIGNATURES) {
    let at = indexOfBytes(sample, known.bytes, 1);
    if (at >= 0) markers.push({ offset: at, name: known.name });
    if (markers.length >= 32) break;
  }
  const view = new DataView(sample.buffer, sample.byteOffset, sample.byteLength);
  const headerWords: BinaryHeaderWord[] = [];
  for (let offset = 0; offset + 4 <= Math.min(sample.length, 64); offset += 4) {
    const four = sample.subarray(offset, offset + 4);
    const ascii = Array.from(four, (b) => b >= 0x20 && b <= 0x7e ? String.fromCharCode(b) : ".").join("");
    headerWords.push({
      offset,
      hex: Array.from(four, formatHexByte).join(" "),
      u32le: view.getUint32(offset, true),
      u32be: view.getUint32(offset, false),
      ascii,
    });
  }
  const commonBytes = Array.from(counts, (count, byte) => ({ byte, count }))
    .filter((entry) => entry.count > 0)
    .sort((a, b) => b.count - a.count)
    .slice(0, 8);
  return {
    sampleBytes: sample.length,
    entropy,
    printablePercent: sample.length ? printable / sample.length * 100 : 0,
    zeroPercent: sample.length ? zeros / sample.length * 100 : 0,
    signature,
    strings,
    headerWords,
    markers,
    commonBytes,
  };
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

function element<K extends keyof HTMLElementTagNameMap>(tag: K, className?: string, text?: string): HTMLElementTagNameMap[K] {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

function makeButton(text: string, title: string, action: () => void): HTMLButtonElement {
  const button = element("button", "btn", text);
  button.type = "button";
  button.title = title;
  button.addEventListener("click", action);
  return button;
}

function selectedLabel(offset: number, value: number): string {
  return `0x${formatOffset(offset)} = 0x${formatHexByte(value)}`;
}

/** Mount a lazy, read-only Hex Workbench. All bytes are loaded in bounded windows. */
export function mountHexViewer(
  container: HTMLElement,
  path: string,
  api: Api,
  tr: (key: Key) => string,
): void {
  let current: BinaryWindow = { offset: 0, total_size: 0, bytes: [] };
  let selected = 0;
  let selectedMatchLength = 0;
  let littleEndian = true;
  let pageSize = DEFAULT_WINDOW_BYTES;
  let requestNo = 0;
  let searchPattern: ParsedBytePattern | null = null;
  let searchNextOffset = 0;
  let searchComplete = true;
  let searchHits: number[] = [];
  let searchScannedBytes = 0;
  let searchRunning = false;
  let activeSearchQuery = "";
  let activeSearchMode = "hex";

  const root = element("div", "adv-hex-viewer");
  const toolbar = element("div", "adv-hex-toolbar");
  const offsetLabel = element("label", "adv-hex-offset-label", `${tr("hexOffset")}: `);
  const offsetInput = element("input", "adv-hex-offset-input");
  offsetInput.type = "text";
  offsetInput.inputMode = "text";
  offsetInput.placeholder = "0x00000000";
  offsetInput.setAttribute("aria-label", tr("hexOffset"));
  offsetLabel.append(offsetInput);

  const go = makeButton(tr("hexGo"), tr("hexGo"), () => {
    const offset = parseHexOffset(offsetInput.value);
    if (offset === null) {
      status.textContent = tr("hexInvalidOffset");
      offsetInput.focus();
      return;
    }
    // Keep numbered pages non-overlapping: an arbitrary offset selects a byte within its
    // containing page instead of turning that offset into a misaligned page boundary.
    void load(Math.floor(offset / pageSize) * pageSize, 0, offset);
  });
  offsetInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") go.click();
  });

  const pageLabel = element("label", "adv-hex-page-label", `${tr("hexPage")}: `);
  const pageInput = element("input", "adv-hex-page-input");
  pageInput.type = "number";
  pageInput.min = "1";
  pageInput.step = "1";
  pageInput.value = "1";
  pageInput.setAttribute("aria-label", tr("hexPage"));
  pageLabel.append(pageInput);
  const pageInfo = element("span", "adv-hex-page-info");
  const pageGo = makeButton(tr("hexGoPage"), tr("hexGoPage"), () => {
    const page = Number(pageInput.value);
    const pageCount = Math.ceil(current.total_size / pageSize);
    if (!Number.isSafeInteger(page) || page < 1 || page > Math.max(1, pageCount)) {
      status.textContent = tr("hexInvalidPage");
      pageInput.focus();
      return;
    }
    void load((page - 1) * pageSize);
  });
  pageInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") pageGo.click();
  });
  const pageSizeLabel = element("label", "adv-hex-page-size-label", `${tr("hexPageSize")}: `);
  const pageSizeSelect = element("select", "adv-hex-page-size");
  for (const size of [4096, 16384, 65536]) {
    const option = element("option", undefined, `${size / 1024} KiB`);
    option.value = String(size);
    pageSizeSelect.append(option);
  }
  pageSizeSelect.value = String(pageSize);
  pageSizeSelect.addEventListener("change", () => {
    const oldPage = Math.floor(current.offset / pageSize);
    pageSize = Number(pageSizeSelect.value);
    void load(oldPage * pageSize);
  });
  pageSizeLabel.append(pageSizeSelect);

  const endianLabel = element("label", "adv-hex-endian-label", `${tr("hexEndian")}: `);
  const endian = element("select");
  endian.setAttribute("aria-label", tr("hexEndian"));
  const le = element("option", undefined, tr("hexLittleEndian"));
  le.value = "le";
  const be = element("option", undefined, tr("hexBigEndian"));
  be.value = "be";
  endian.append(le, be);
  endianLabel.append(endian);
  endian.addEventListener("change", () => {
    littleEndian = endian.value === "le";
    updateInspector();
  });

  const start = makeButton(tr("hexStart"), tr("hexStart"), () => void load(0));
  const previous = makeButton(tr("hexPrevious"), tr("hexPrevious"), () => {
    const page = Math.floor(current.offset / pageSize);
    void load(Math.max(0, page - 1) * pageSize);
  });
  const next = makeButton(tr("hexNext"), tr("hexNext"), () => {
    const page = Math.floor(current.offset / pageSize);
    void load((page + 1) * pageSize);
  });
  const end = makeButton(tr("hexEnd"), tr("hexEnd"), () => {
    const count = Math.ceil(current.total_size / pageSize);
    void load(Math.max(0, count - 1) * pageSize);
  });
  const refresh = makeButton(tr("hexRefresh"), tr("hexRefresh"), () => void load(current.offset));
  toolbar.append(start, previous, next, end, pageLabel, pageGo, pageInfo, pageSizeLabel, offsetLabel, go, endianLabel, refresh);

  const meta = element("p", "adv-hex-meta");
  const status = element("p", "adv-hex-status");
  status.setAttribute("role", "status");
  status.setAttribute("aria-live", "polite");
  const dump = element("div", "adv-hex-dump");
  const dumpInner = element("div", "adv-hex-dump-inner");
  dump.append(dumpInner);
  const inspector = element("div", "adv-hex-inspector");
  const inspectorTitle = element("strong", undefined, tr("hexInspector"));
  const inspectorValues = element("div", "adv-hex-inspector-values");
  inspector.append(inspectorTitle, inspectorValues);

  // Search is backend-paged. The browser never scans or receives the whole file.
  const searchSection = element("details", "adv-hex-search");
  const searchSummary = element("summary", undefined, tr("hexSearchTitle"));
  const searchControls = element("div", "adv-hex-search-controls");
  const searchMode = element("select", "adv-hex-search-mode");
  const searchModes: [string, Key][] = [
    ["hex", "hexSearchHex"],
    ["ascii", "hexSearchAscii"],
    ["utf8", "hexSearchUtf8"],
    ["utf16le", "hexSearchUtf16LE"],
    ["utf16be", "hexSearchUtf16BE"],
  ];
  for (const [value, key] of searchModes) {
    const option = element("option", undefined, tr(key));
    option.value = value;
    searchMode.append(option);
  }
  const searchInput = element("input", "adv-hex-search-input");
  searchInput.type = "text";
  searchInput.placeholder = "DE AD ?? EF";
  searchInput.setAttribute("aria-label", tr("hexSearchPattern"));
  const searchButton = makeButton(tr("hexSearchGo"), tr("hexSearchGo"), () => void runSearch(false));
  const searchMore = makeButton(tr("hexSearchMore"), tr("hexSearchMore"), () => void runSearch(true));
  searchMore.disabled = true;
  searchControls.append(searchMode, searchInput, searchButton, searchMore);
  const searchStatus = element("p", "adv-hex-search-status");
  const searchResults = element("div", "adv-hex-search-results");
  searchSection.append(searchSummary, searchControls, searchStatus, searchResults);
  searchInput.addEventListener("keydown", (event) => {
    if (event.key === "Enter") searchButton.click();
  });
  const disableStaleContinuation = (): void => {
    if (searchPattern && (searchInput.value !== activeSearchQuery || searchMode.value !== activeSearchMode)) {
      searchMore.disabled = true;
    }
  };
  searchInput.addEventListener("input", disableStaleContinuation);
  searchMode.addEventListener("change", disableStaleContinuation);

  // Structural overview is deliberately heuristic and based on a maximum 64 KiB sample.
  const structureSection = element("details", "adv-hex-structure");
  const structureSummary = element("summary", undefined, tr("hexStructureTitle"));
  const structureStatus = element("p", "adv-hex-structure-status");
  const structureBody = element("div", "adv-hex-structure-body");
  structureSection.append(structureSummary, structureStatus, structureBody);
  let structureLoaded = false;
  structureSection.addEventListener("toggle", () => {
    if (structureSection.open && !structureLoaded) void loadStructure();
  });

  root.append(toolbar, meta, status, dump, inspector, searchSection, structureSection);
  container.replaceChildren(root);

  const updateInspector = (): void => {
    const bytes = Uint8Array.from(current.bytes);
    const values = inspectBytes(bytes, selected, littleEndian);
    const absolute = current.offset + selected;
    const first = bytes[selected];
    inspectorTitle.textContent = first === undefined
      ? tr("hexInspector")
      : `${tr("hexInspector")}: ${selectedLabel(absolute, first)}`;
    inspectorValues.replaceChildren();
    for (const [label, value] of Object.entries(values)) {
      const item = element("div", "adv-hex-value");
      item.append(element("span", "adv-hex-value-label", label.toUpperCase()), element("code", undefined, value));
      inspectorValues.append(item);
    }
  };

  const renderDumpRows = (scrollTopOverride?: number): void => {
    const bytes = current.bytes;
    const rowCount = Math.ceil(bytes.length / ROW_BYTES);
    const viewportHeight = Math.max(dump.clientHeight || 360, ROW_HEIGHT_PX);
    const visibleRows = Math.ceil(viewportHeight / ROW_HEIGHT_PX) + VIRTUAL_OVERSCAN_ROWS * 2;
    const scrollTop = scrollTopOverride ?? dump.scrollTop;
    const firstRow = Math.max(0, Math.min(
      Math.max(0, rowCount - visibleRows),
      Math.floor(scrollTop / ROW_HEIGHT_PX) - VIRTUAL_OVERSCAN_ROWS,
    ));
    const lastRow = Math.min(rowCount, firstRow + visibleRows);

    // Keep the full scroll height but mount only visible rows. Replacing children of the inner
    // layer leaves the scroll container's scrollTop intact.
    dumpInner.style.height = `${rowCount * ROW_HEIGHT_PX}px`;
    dumpInner.replaceChildren();
    const rowsLayer = element("div", "adv-hex-rows-layer");
    rowsLayer.style.top = `${firstRow * ROW_HEIGHT_PX}px`;
    for (let rowIndex = firstRow; rowIndex < lastRow; rowIndex++) {
      const rowStart = rowIndex * ROW_BYTES;
      const row = element("div", "adv-hex-row");
      row.style.height = `${ROW_HEIGHT_PX - 1}px`;
      const absolute = current.offset + rowStart;
      row.append(element("span", "adv-hex-row-offset", formatOffset(absolute)));
      const hex = element("div", "adv-hex-row-bytes");
      const ascii = element("span", "adv-hex-row-ascii");
      const rowEnd = Math.min(rowStart + ROW_BYTES, bytes.length);
      for (let index = rowStart; index < rowEnd; index++) {
        const value = bytes[index] ?? 0;
        const cell = element("button", "adv-hex-byte", formatHexByte(value));
        cell.type = "button";
        cell.dataset.byteIndex = String(index);
        cell.title = selectedLabel(current.offset + index, value);
        cell.setAttribute("aria-label", `${tr("hexByte")} ${current.offset + index}: ${formatHexByte(value)}`);
        if (index === selected) cell.classList.add("selected");
        if (selectedMatchLength > 0 && index >= selected && index < selected + selectedMatchLength) cell.classList.add("match");
        hex.append(cell);
        ascii.append(element("span", "adv-hex-ascii-char", toAscii(value)));
      }
      row.append(hex, ascii);
      rowsLayer.append(row);
    }
    dumpInner.append(rowsLayer);
    if (scrollTopOverride !== undefined) dump.scrollTop = scrollTop;
  };

  const draw = (scrollTopOverride?: number): void => {
    renderDumpRows(scrollTopOverride);
    const pageCount = Math.ceil(current.total_size / pageSize);
    const pageNumber = current.total_size ? Math.floor(current.offset / pageSize) + 1 : 0;
    meta.textContent = `${tr("hexSize")}: ${current.total_size.toLocaleString()} B · ${tr("hexWindow")}: 0x${formatOffset(current.offset)} · ${current.bytes.length.toLocaleString()} B`;
    pageInput.value = String(Math.max(1, pageNumber));
    pageInput.max = String(Math.max(1, pageCount));
    pageInfo.textContent = `${pageNumber}${tr("hexPageOf")}${pageCount}`;
    offsetInput.value = `0x${formatOffset(current.offset)}`;
    previous.disabled = pageNumber <= 1;
    start.disabled = pageNumber <= 1;
    next.disabled = pageNumber === 0 || pageNumber >= pageCount;
    end.disabled = pageNumber === 0 || pageNumber >= pageCount;
    pageGo.disabled = pageCount === 0;
    pageInput.disabled = pageCount === 0;
    refresh.disabled = false;
    go.disabled = false;
    offsetInput.disabled = false;
    endian.disabled = false;
    updateInspector();
  };

  // Only visible rows are represented in the DOM, even when a 64 KiB page is selected.
  // Keep the DOM EventListener signature separate from renderDumpRows' optional
  // numeric scroll-position override. Scroll events must use the live scrollTop.
  const onDumpScroll = (): void => renderDumpRows();
  dump.addEventListener("scroll", onDumpScroll, { passive: true });

  dump.addEventListener("click", (event) => {
    const target = event.target;
    if (!(target instanceof HTMLElement)) return;
    const cell = target.closest<HTMLButtonElement>("button[data-byte-index]");
    if (!cell) return;
    const index = Number(cell.dataset.byteIndex);
    if (!Number.isInteger(index) || index < 0 || index >= current.bytes.length) return;
    selected = index;
    selectedMatchLength = 0;
    for (const old of dump.querySelectorAll(".adv-hex-byte.selected, .adv-hex-byte.match")) {
      old.classList.remove("selected", "match");
    }
    cell.classList.add("selected");
    updateInspector();
  });

  async function load(offset: number, matchLength = 0, absoluteSelection?: number): Promise<void> {
    if (!Number.isSafeInteger(offset) || offset < 0) {
      status.textContent = tr("hexInvalidOffset");
      return;
    }
    const sequence = ++requestNo;
    let succeeded = false;
    status.textContent = tr("hexLoading");
    for (const button of toolbar.querySelectorAll("button")) button.disabled = true;
    try {
      const boundedOffset = current.total_size > 0 && offset >= current.total_size
        ? Math.floor((current.total_size - 1) / pageSize) * pageSize
        : offset;
      let result = await api.readBinaryWindow(path, boundedOffset, pageSize);
      if (sequence !== requestNo) return;
      // On the first request (or after the file shrank), the previous total size may be unknown
      // or stale. If the backend clamps the request to EOF, show the final real page instead of
      // displaying an impossible page N+1 of N with an empty dump.
      if (result.total_size > 0 && result.offset >= result.total_size) {
        const lastPageOffset = Math.floor((result.total_size - 1) / pageSize) * pageSize;
        if (result.offset !== lastPageOffset) {
          result = await api.readBinaryWindow(path, lastPageOffset, pageSize);
        }
      }
      if (sequence !== requestNo) return;
      current = result;
      selected = absoluteSelection === undefined ? 0 : Math.max(0, Math.min(result.bytes.length - 1, absoluteSelection - result.offset));
      const selectedScrollTop = absoluteSelection === undefined
        ? 0
        : Math.max(0, Math.floor(selected / ROW_BYTES) * ROW_HEIGHT_PX - ROW_HEIGHT_PX * 4);
      selectedMatchLength = matchLength;
      status.textContent = result.total_size === 0 ? tr("hexEmpty") : "";
      draw(selectedScrollTop);
      succeeded = true;
    } catch (error) {
      if (sequence !== requestNo) return;
      const appError = toAppError(error);
      status.textContent = `${tr("hexReadFailed")}: ${appError.detail}`;
      dump.replaceChildren();
      inspectorValues.replaceChildren();
    } finally {
      if (sequence === requestNo && !succeeded) {
        previous.disabled = current.offset === 0;
        start.disabled = current.offset === 0;
        next.disabled = true;
        end.disabled = false;
        refresh.disabled = false;
        go.disabled = false;
        offsetInput.disabled = false;
        endian.disabled = false;
      }
    }
  }

  async function runSearch(append: boolean): Promise<void> {
    if (searchRunning) return;
    if (append && (searchInput.value !== activeSearchQuery || searchMode.value !== activeSearchMode)) {
      searchMore.disabled = true;
      searchStatus.textContent = tr("hexSearchChanged");
      return;
    }
    const mode = searchMode.value;
    const parsed = mode === "hex"
      ? parseHexPattern(searchInput.value)
      : parseEncodedTextPattern(searchInput.value, mode as TextSearchEncoding);
    if (!parsed) {
      searchStatus.textContent = tr(mode === "hex" ? "hexSearchInvalidHex" : "hexSearchInvalidText");
      return;
    }
    if (!append) {
      searchPattern = parsed;
      activeSearchQuery = searchInput.value;
      activeSearchMode = mode;
      searchNextOffset = 0;
      searchHits = [];
      searchScannedBytes = 0;
      searchComplete = false;
      searchResults.replaceChildren();
    }
    if (!searchPattern || searchComplete) return;
    searchRunning = true;
    searchButton.disabled = true;
    searchMore.disabled = true;
    searchStatus.textContent = tr("hexSearchRunning");
    try {
      const result = await api.searchBinary(path, searchPattern.bytes, searchPattern.mask, searchNextOffset, SEARCH_PAGE_SIZE);
      const remainingHits = Math.max(0, MAX_UI_SEARCH_HITS - searchHits.length);
      const acceptedMatches = result.matches.slice(0, remainingHits);
      searchHits.push(...acceptedMatches);
      searchNextOffset = result.next_offset;
      searchScannedBytes += result.scanned_bytes;
      searchComplete = result.complete;
      for (const offset of acceptedMatches) {
        const hit = makeButton(`0x${formatOffset(offset)}`, `${tr("hexSearchJump")}: 0x${formatOffset(offset)}`, () => {
          const pageOffset = Math.floor(offset / pageSize) * pageSize;
          void load(pageOffset, searchPattern?.bytes.length ?? 0, offset);
        });
        hit.classList.add("adv-hex-search-hit");
        searchResults.append(hit);
      }
      const queryChanged = searchInput.value !== activeSearchQuery || searchMode.value !== activeSearchMode;
      const hitLimitReached = searchHits.length >= MAX_UI_SEARCH_HITS;
      const tailStatus = queryChanged
        ? tr("hexSearchChanged")
        : searchComplete
          ? tr("hexSearchComplete")
          : hitLimitReached
            ? tr("hexSearchLimitReached")
            : tr("hexSearchMoreAvailable");
      searchStatus.textContent = `${tr("hexSearchFound")}: ${searchHits.length}. ${tr("hexSearchScanned")}: ${searchScannedBytes.toLocaleString()} / ${result.total_size.toLocaleString()}. ${tailStatus}`;
      // Continue scanning even when this page has no hits; sparse signatures may only occur later.
      searchMore.disabled = searchComplete || queryChanged || hitLimitReached;
    } catch (error) {
      const appError = toAppError(error);
      searchStatus.textContent = `${tr("hexReadFailed")}: ${appError.detail}`;
      searchComplete = true;
    } finally {
      searchRunning = false;
      searchButton.disabled = false;
    }
  }

  function renderStructure(analysis: BinaryAnalysis, totalSize: number): void {
    structureBody.replaceChildren();
    const summary = element("div", "adv-hex-structure-summary");
    const entropyClass = analysis.entropy >= 7.5 ? tr("hexEntropyHigh") : analysis.entropy >= 5 ? tr("hexEntropyMedium") : tr("hexEntropyLow");
    for (const [label, value] of [
      [tr("hexDetectedSignature"), analysis.signature],
      [tr("hexEntropy"), `${analysis.entropy.toFixed(3)} / 8 bits (${entropyClass})`],
      [tr("hexPrintable"), `${analysis.printablePercent.toFixed(1)}%`],
      [tr("hexZeroBytes"), `${analysis.zeroPercent.toFixed(1)}%`],
      [tr("hexAnalysisSample"), `${analysis.sampleBytes.toLocaleString()} / ${totalSize.toLocaleString()} B`],
    ]) {
      const item = element("div", "adv-hex-structure-stat");
      item.append(element("span", undefined, label), element("strong", undefined, value));
      summary.append(item);
    }
    structureBody.append(summary);

    const stringsHeading = element("h4", undefined, tr("hexExtractedStrings"));
    structureBody.append(stringsHeading);
    const strings = element("div", "adv-hex-structure-list");
    for (const hit of analysis.strings) {
      const row = makeButton(`0x${formatOffset(hit.offset)}  [${hit.encoding}]  ${hit.text}`, tr("hexSearchJump"), () => {
        void load(Math.floor(hit.offset / pageSize) * pageSize, 0, hit.offset);
      });
      row.classList.add("adv-hex-structure-hit");
      strings.append(row);
    }
    if (!analysis.strings.length) strings.append(element("p", undefined, tr("hexNoStrings")));
    structureBody.append(strings);

    const markersHeading = element("h4", undefined, tr("hexEmbeddedMarkers"));
    structureBody.append(markersHeading);
    const markers = element("div", "adv-hex-structure-list");
    for (const marker of analysis.markers) {
      const row = makeButton(`0x${formatOffset(marker.offset)}  ${marker.name}`, tr("hexSearchJump"), () => {
        void load(Math.floor(marker.offset / pageSize) * pageSize, 0, marker.offset);
      });
      row.classList.add("adv-hex-structure-hit");
      markers.append(row);
    }
    if (!analysis.markers.length) markers.append(element("p", undefined, tr("hexNoMarkers")));
    structureBody.append(markers);

    const wordsHeading = element("h4", undefined, tr("hexHeaderWords"));
    structureBody.append(wordsHeading);
    const words = element("div", "adv-hex-header-words");
    for (const word of analysis.headerWords) {
      const row = element("div", "adv-hex-header-word");
      row.textContent = `0x${formatOffset(word.offset)}  ${word.hex}  LE ${word.u32le.toLocaleString()}  BE ${word.u32be.toLocaleString()}  ASCII ${word.ascii}`;
      words.append(row);
    }
    structureBody.append(words);

    const commonHeading = element("h4", undefined, tr("hexCommonBytes"));
    const common = element("p", "adv-hex-common-bytes");
    common.textContent = analysis.commonBytes.map((item) => `${formatHexByte(item.byte)}: ${item.count}`).join(" · ");
    structureBody.append(commonHeading, common);
  }

  async function loadStructure(): Promise<void> {
    structureStatus.textContent = tr("hexStructureLoading");
    try {
      const result = await api.readBinaryWindow(path, 0, MAX_SAMPLE_BYTES);
      const analysis = analyzeBinarySample(Uint8Array.from(result.bytes), result.total_size);
      renderStructure(analysis, result.total_size);
      structureStatus.textContent = tr("hexStructureHeuristicNotice");
      structureLoaded = true;
    } catch (error) {
      const appError = toAppError(error);
      structureStatus.textContent = `${tr("hexReadFailed")}: ${appError.detail}`;
    }
  }

  void load(0);
}
