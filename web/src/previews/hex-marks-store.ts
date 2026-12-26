import { saved, save } from "../state";

/** One mark a person put on a byte range of a resource. */
export interface Mark {
  offset: number;
  length: number;
  label: string;
  comment: string;
}

const KEY = "hex.marks";
export const MAX_MARKS = 500;
const MAX_LABEL = 120;
const MAX_COMMENT = 500;

type Book = Record<string, Mark[]>;

const clean = (raw: unknown): Mark | null => {
  if (typeof raw !== "object" || raw === null) return null;
  const m = raw as Record<string, unknown>;
  const { offset, length, label, comment } = m;
  if (typeof offset !== "number" || !Number.isSafeInteger(offset) || offset < 0) return null;
  if (typeof length !== "number" || !Number.isSafeInteger(length) || length < 1) return null;
  return {
    offset,
    length,
    label: (typeof label === "string" ? label : "").slice(0, MAX_LABEL),
    comment: (typeof comment === "string" ? comment : "").slice(0, MAX_COMMENT),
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

/** The marks of one resource (by its path in the viewer). */
export function loadMarks(path: string): Mark[] {
  return readBook()[path] ?? [];
}

/** Replaces the marks of one resource. */
export function storeMarks(path: string, marks: Mark[]): void {
  const book = readBook();
  if (marks.length === 0) delete book[path];
  else book[path] = cleanMarks(marks);
  save(KEY, JSON.stringify(book));
}

/** The JSON text a person can keep or share: the path and the marks. */
export function exportMarks(path: string, marks: Mark[]): string {
  return JSON.stringify({ format: "adv-hex-marks", version: 1, path, marks }, null, 2);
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
