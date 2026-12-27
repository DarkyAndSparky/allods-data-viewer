import { saved, save } from "../state";

/** One mark a person put on a byte range of a resource. */
export interface Mark {
  offset: number;
  length: number;
  label: string;
  comment: string;
  /** Palette index 0-7 (see `MARK_COLOURS`). */
  colour: number;
}

export const MARK_COLOURS = 8;

const KEY = "hex.marks";
export const MAX_MARKS = 500;
const MAX_LABEL = 120;
const MAX_COMMENT = 500;

type Book = Record<string, Mark[]>;

const clean = (raw: unknown): Mark | null => {
  if (typeof raw !== "object" || raw === null) return null;
  const m = raw as Record<string, unknown>;
  const { offset, length, label, comment, colour } = m;
  if (typeof offset !== "number" || !Number.isSafeInteger(offset) || offset < 0) return null;
  if (typeof length !== "number" || !Number.isSafeInteger(length) || length < 1) return null;
  return {
    offset,
    length,
    label: (typeof label === "string" ? label : "").slice(0, MAX_LABEL),
    comment: (typeof comment === "string" ? comment : "").slice(0, MAX_COMMENT),
    colour: typeof colour === "number" && Number.isInteger(colour) && colour >= 0 && colour < MARK_COLOURS ? colour : 0,
  };
};

/** Marks from stored or imported JSON: bad entries are dropped, the rest is sorted by offset. */
export function cleanMarks(raw: unknown): Mark[] {
  if (!Array.isArray(raw)) return [];
  const out: Mark[] = [];
  for (const item of raw) {
    const m = clean(item);
    if (m && out.length < MAX_MARKS) out.push(m);
  }
  return out.sort((a, b) => a.offset - b.offset || a.length - b.length);
}

function readBook(): Book {
  try {
    const parsed: unknown = JSON.parse(saved(KEY) ?? "{}");
    if (typeof parsed !== "object" || parsed === null || Array.isArray(parsed)) return {};
    const book: Book = {};
    for (const [path, list] of Object.entries(parsed)) book[path] = cleanMarks(list);
    return book;
  } catch {
    return {};
  }
}

/** The book key of a resource: its path and its size, so a replaced file does not show old marks. */
const keyOf = (path: string, size: number): string => (size > 0 ? `${path}#${size}` : path);

/** The marks of one resource. Marks stored before sizes were kept (under the bare path) are taken over. */
export function loadMarks(path: string, size = 0): Mark[] {
  const book = readBook();
  return book[keyOf(path, size)] ?? (size > 0 ? book[path] : undefined) ?? [];
}

/** Replaces the marks of one resource; the old bare-path entry is dropped once the sized one exists. */
export function storeMarks(path: string, marks: Mark[], size = 0): void {
  const book = readBook();
  const key = keyOf(path, size);
  if (key !== path) delete book[path];
  if (marks.length === 0) delete book[key];
  else book[key] = cleanMarks(marks);
  save(KEY, JSON.stringify(book));
}

/** The JSON text a person can keep or share: the path and the marks. */
export function exportMarks(path: string, marks: Mark[], size = 0): string {
  return JSON.stringify({ format: "adv-hex-marks", version: 2, path, size, marks }, null, 2);
}

/** Marks from exported JSON text; `null` when the text is not an export of this viewer. */
export function importMarks(text: string): Mark[] | null {
  try {
    const parsed: unknown = JSON.parse(text);
    if (typeof parsed !== "object" || parsed === null) return null;
    const o = parsed as Record<string, unknown>;
    if (o.format !== "adv-hex-marks") return null;
    return cleanMarks(o.marks);
  } catch {
    return null;
  }
}
