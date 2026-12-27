import type { HexOp } from "../api";

/** A run of the edited file: bytes of the original, or new bytes. */
export type Piece = { from: number; len: number } | { data: Uint8Array };

const lenOf = (p: Piece): number => ("data" in p ? p.data.length : p.len);

/**
 * The edited file as a list of pieces (the original is never copied): replace, insert and delete
 * work on the offsets of the file as the earlier changes left it, as `adv hex patch` and the
 * desktop command do. `window` says which pieces make up a range, so a page can be built from
 * the original plus the new bytes.
 */
export class PieceTable {
  private pieces: Piece[];
  private total: number;

  constructor(
    readonly originalSize: number,
    readonly ops: readonly HexOp[] = [],
  ) {
    this.pieces = originalSize > 0 ? [{ from: 0, len: originalSize }] : [];
    this.total = originalSize;
    for (const op of ops) this.apply(op);
  }

  get size(): number {
    return this.total;
  }

  /** Makes `at` a boundary and returns the index of the piece that starts there. */
  private split(at: number): number {
    let pos = 0;
    for (let i = 0; i < this.pieces.length; i++) {
      const p = this.pieces[i] as Piece;
      const len = lenOf(p);
      if (at === pos) return i;
      if (at < pos + len) {
        const k = at - pos;
        const [a, b]: [Piece, Piece] = "data" in p ? [{ data: p.data.slice(0, k) }, { data: p.data.slice(k) }] : [{ from: p.from, len: k }, { from: p.from + k, len: p.len - k }];
        this.pieces.splice(i, 1, a, b);
        return i + 1;
      }
      pos += len;
    }
    return this.pieces.length;
  }

  private remove(offset: number, len: number): void {
    const first = this.split(offset);
    const last = this.split(offset + len);
    this.pieces.splice(first, last - first);
  }

  /** Applies one change; throws a plain Error when it does not fit the file as it is now. */
  private apply(op: HexOp): void {
    const bytes = Uint8Array.from(op.bytes ?? []);
    if (op.kind === "delete") {
      const len = op.length ?? 0;
      if (len <= 0 || op.offset < 0 || op.offset + len > this.total) throw new Error("delete outside the file");
      this.remove(op.offset, len);
      this.total -= len;
    } else if (op.kind === "insert") {
      if (bytes.length === 0 || op.offset < 0 || op.offset > this.total) throw new Error("insert outside the file");
      this.pieces.splice(this.split(op.offset), 0, { data: bytes });
      this.total += bytes.length;
    } else {
      if (bytes.length === 0 || op.offset < 0 || op.offset + bytes.length > this.total) throw new Error("replace outside the file");
      this.remove(op.offset, bytes.length);
      this.pieces.splice(this.split(op.offset), 0, { data: bytes });
    }
  }

  /** The pieces that cover `[offset, offset+length)`, each cut to the range. */
  window(offset: number, length: number): Piece[] {
    const out: Piece[] = [];
    const end = Math.min(this.total, offset + length);
    let pos = 0;
    for (const p of this.pieces) {
      const len = lenOf(p);
      const a = Math.max(offset, pos);
      const b = Math.min(end, pos + len);
      if (a < b) out.push("data" in p ? { data: p.data.subarray(a - pos, b - pos) } : { from: p.from + (a - pos), len: b - a });
      pos += len;
      if (pos >= end) break;
    }
    return out;
  }

  /** The new bytes as ranges of the edited file (to colour them). */
  changed(): { offset: number; length: number }[] {
    const out: { offset: number; length: number }[] = [];
    let pos = 0;
    for (const p of this.pieces) {
      const len = lenOf(p);
      if ("data" in p && len > 0) {
        const last = out[out.length - 1];
        if (last && last.offset + last.length === pos) last.length += len;
        else out.push({ offset: pos, length: len });
      }
      pos += len;
    }
    return out;
  }

  /** True when a change moved bytes (an insert or a delete), so the original pages no longer line up. */
  get structural(): boolean {
    return this.ops.some((o) => o.kind !== "replace");
  }
}

/** The bytes of `[offset, offset+length)` of the edited file; `read` returns bytes of the original. */
export async function assemble(table: PieceTable, offset: number, length: number, read: (from: number, len: number) => Promise<Uint8Array>): Promise<Uint8Array> {
  const parts: Uint8Array[] = [];
  for (const p of table.window(offset, length)) parts.push("data" in p ? p.data : await read(p.from, p.len));
  const out = new Uint8Array(parts.reduce((n, x) => n + x.length, 0));
  let at = 0;
  for (const x of parts) {
    out.set(x, at);
    at += x.length;
  }
  return out;
}
