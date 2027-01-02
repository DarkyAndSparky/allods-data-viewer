import type { Invoke } from "./api";

/**
 * An in-memory backend for tests and browser debugging: a small tree with one file of every
 * preview kind. The shapes mirror the desktop commands (crates/desktop/src/commands.rs).
 */

/** One directory entry as `list_dir` returns it. */
export interface MockItem {
  name: string;
  is_dir: boolean;
  kind: string;
  size: number | null;
  files: number | null;
  is_pak: boolean;
}

const DIRS: Record<string, MockItem[]> = {
  "": [
    { name: "data", is_dir: true, kind: "other", size: null, files: 2, is_pak: false },
    { name: "tex_blue.(Texture).bin", is_dir: false, kind: "texture", size: 4096, files: null, is_pak: false },
    { name: "AirElemental.(Geometry).bin", is_dir: false, kind: "model", size: 22_000, files: null, is_pak: false },
    { name: "readme.txt", is_dir: false, kind: "text", size: 893, files: null, is_pak: false },
    { name: "Interface.bsb", is_dir: false, kind: "audio", size: 2_584_818, files: null, is_pak: false },
    { name: "Sounds.bev", is_dir: false, kind: "other", size: 4_096, files: null, is_pak: false },
  ],
  data: [{ name: "Packs", is_dir: true, kind: "other", size: null, files: 1, is_pak: false }],
  "data/Packs": [
    { name: "Maps_2ndCircle.Client.pak", is_dir: false, kind: "other", size: 1_234_567, files: null, is_pak: true },
    { name: "Interface.loc", is_dir: false, kind: "text", size: 50_000, files: null, is_pak: false },
  ],
};

// A folder with a thousand files, for the tests of paging.
DIRS.big = Array.from({ length: 1000 }, (_, i) => ({ name: `file${String(i).padStart(4, "0")}.txt`, is_dir: false, kind: "text", size: 10, files: null, is_pak: false }));

const PNG_BASE64 =
  "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhKmMIQAAAABJRU5ErkJggg==";

/** A tiny valid PNG, as `get_image` would return it. */
export function mockPng(): ArrayBuffer {
  const bin = atob(PNG_BASE64);
  const out = new Uint8Array(bin.length);
  for (let i = 0; i < bin.length; i++) out[i] = bin.charCodeAt(i);
  return out.buffer;
}

/** The `invoke` function every desktop command answers, backed by the mock tree. */
export function mockInvoke(): Invoke {
  const call = (cmd: string, args?: Record<string, unknown>): Promise<unknown> => {
    const a = args ?? {};
    switch (cmd) {
      case "open_path":
        return Promise.resolve("Mock Game");
      case "complete_path":
        return Promise.resolve([]);
      case "list_dir":
        // The right client of the "Two clients" tab has one more folder, so the tab can show it as missing on the left.
        if (a.side === "d" && String(a.path ?? "") === "")
          return Promise.resolve([...(DIRS[""] ?? []), { name: "extra", is_dir: true, kind: "other", size: null, files: 1, is_pak: false }]);
        return Promise.resolve(DIRS[String(a.path ?? "")] ?? []);
      case "file_kinds":
        return Promise.resolve([]);
      case "census":
        return Promise.resolve({
          files: 247_235,
          paks: 1970,
          bytes: 9_671_464_960,
          kinds: [
            { kind: "texture", count: 129_810, bytes: 4_000_000_000 },
            { kind: "model", count: 21_260, bytes: 900_000_000 },
            { kind: "audio", count: 899, bytes: 800_000_000 },
            { kind: "text", count: 2_883, bytes: 50_000_000 },
            { kind: "other", count: 48_402, bytes: 3_000_000_000 },
          ],
        });
      case "game_version":
        return Promise.resolve({
          version: "7.0.00.76",
          revision: "76",
          date: "2011",
          head: "client",
          kind: "client",
        });
      case "find_kind":
        return Promise.resolve(
          a.kind === "texture"
            ? ["tex_blue.(Texture).bin"]
            : a.kind === "model"
              ? ["AirElemental.(Geometry).bin"]
              : ["readme.txt"],
        );
      case "search":
        return Promise.resolve(String(a.query ?? "") ? ["tex_blue.(Texture).bin"] : []);
      case "compare_dir": {
        const m = (name: string, status: string, added: number, removed: number, changed: number): Record<string, unknown> => ({ name, parts: [name], status, added, removed, changed, same: 3, files_a: 5, files_b: 6 });
        return Promise.resolve([m("data", "differs", 1, 0, 2), m("readme.txt", "only_a", 0, 0, 0), m("extra", "only_b", 0, 0, 0)]);
      }
      case "compare_tree":
        return Promise.resolve({
          entries: Array.from({ length: 1000 }, (_, i) => ({ path: `data/Packs/X.pak/f${String(i).padStart(4, "0")}.bin`, kind: "changed" })),
          truncated: false,
        });
      case "compare_content": {
        const first = Number(a.offset ?? 0) === 0;
        return Promise.resolve({ checked: 1, different: [first ? "data/a.bin" : "data/b.bin"], identical: [], skipped: 0, remaining: first ? 1 : 0 });
      }
      case "search_text":
        return Promise.resolve([]);
      case "preview": {
        const p = String(a.path);
        if (p.endsWith(".bev"))
          return Promise.resolve({ kind: "bev", version: 5, project: "Allods", languages: [], chunks: [], names: ["Evt1"], paths: [], banks: ["BankA", "BankB"], categories: [], waves: [], events: [], sounds: [] });
        if (p.includes("Texture")) {
          return Promise.resolve({
            kind: "image",
            width: 128,
            height: 128,
            format: "DXT5",
            index: 0,
            guessed: false,
            candidates: [[128, 128]],
            labels: [null],
          });
        }
        if (p.includes("Geometry")) {
          return Promise.resolve({ kind: "model", vertices: 2799, triangles: 5453 });
        }
        if (p.includes("readme")) {
          return Promise.resolve({ kind: "text", text: "Mock text line 1\nLine 2", truncated: false });
        }
        if (p.includes("bsb")) {
          return Promise.resolve({
            kind: "audio",
            streams: [
              { name: "BagClose_1", seconds: 0.35, frequency: 44_100, channels: 1 },
              { name: "ButtonPress", seconds: 0.12, frequency: 22_050, channels: 2 },
            ],
          });
        }
        return Promise.resolve({ kind: "binary", len: 4, hex: "00 01 02 03" });
      }
      case "read_binary_window": {
        const source = Uint8Array.from({ length: 256 }, (_, i) => (i * 37 + 11) & 0xff);
        const offset = Math.max(0, Math.min(source.length, Number(a.offset ?? 0)));
        const length = Math.max(0, Math.min(64 * 1024, Number(a.length ?? 4096)));
        return Promise.resolve({
          offset,
          total_size: source.length,
          bytes: Array.from(source.subarray(offset, Math.min(source.length, offset + length))),
        });
      }
      case "search_binary": {
        const source = Uint8Array.from({ length: 256 }, (_, i) => (i * 37 + 11) & 0xff);
        const pattern = (a.pattern as number[] | undefined) ?? [];
        const mask = (a.mask as number[] | undefined) ?? [];
        const start = Math.max(0, Math.min(source.length, Number(a.offset ?? 0)));
        const limit = Math.max(1, Math.min(500, Number(a.limit ?? 100)));
        const matches: number[] = [];
        for (let i = start; i + pattern.length <= source.length; i++) {
          if (pattern.every((byte, j) => ((source[i + j] ?? 0) & (mask[j] ?? 0xff)) === (byte & (mask[j] ?? 0xff)))) {
            matches.push(i);
            if (matches.length >= limit) {
              return Promise.resolve({ matches, next_offset: i + 1, scanned_bytes: i + 1 - start, complete: i + 1 > source.length - pattern.length, total_size: source.length });
            }
          }
        }
        return Promise.resolve({ matches, next_offset: source.length, scanned_bytes: source.length - start, complete: true, total_size: source.length });
      }
      case "get_image":
        return Promise.resolve(mockPng());
      case "get_mesh":
        return Promise.resolve(new ArrayBuffer(0));
      case "get_clips":
        return Promise.resolve([]);
      case "save_text":
      case "save_screenshot":
      case "save_as":
        return Promise.resolve("mock");
      case "tool_extract_all":
        return Promise.resolve({
          lines: [
            "Entries: 5, not written: 0",
            "manifest.json written",
          ],
          cancelled: false,
        });
      case "tool_verify":
        return Promise.resolve({
          lines: ["Verified: 1234, problems: 0"],
          cancelled: false,
        });
      case "tool_pack":
        return Promise.resolve({ lines: ["Entries: 5, changed: 0"], cancelled: false });
      case "tool_roundtrip":
        return Promise.resolve({
          lines: ["Entries: 5, not written: 0", "Entries: 5, changed: 0", "Round trip OK: 5 entries, output identical"],
          cancelled: false,
        });
      case "tool_tex_import":
        return Promise.resolve({ lines: ["new.(Texture).bin: 16x16 Dxt1, 2 level(s)"], cancelled: false });
      case "tool_cancel":
        return Promise.resolve(true);
      case "cli_console":
        return Promise.resolve({
          code: 0,
          stdout: "ok          folder  Mock Game opens as game data\nok           packs  5 .pak archive(s) found",
          stderr: "",
        });
      case "doctor":
        return Promise.resolve([
          { check: "folder", status: "ok", message: "Mock Game opens as game data" },
          { check: "packs", status: "ok", message: "5 .pak archive(s) found" },
          { check: "game-version", status: "ok", message: "game version 7.0.00.76" },
          { check: "vgmstream", status: "warn", message: "vgmstream-cli not found; the built-in decoders still work" },
        ]);
      case "loc_page":
        return Promise.resolve({ items: [{ id: 1, key: "a", text: "b" }], offset: 0, matched: 1, total: 1 });
      case "loc_folder":
        return Promise.resolve({ folders: [["Spells", 2]], here: 0, items: [] });
      default:
        return Promise.reject(new Error(`the mock has no ${cmd}`));
    }
  };
  // Every branch returns a value the caller casts to its own type, as the real invoke does.
  return call as Invoke;
}
