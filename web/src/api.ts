/** Typed access to the desktop app commands. Only this file knows the command names. */

import { cached, clearCache } from "./ramcache";

export type Kind = "text" | "texture" | "model" | "animation" | "audio" | "video" | "database" | "other";

export interface Item {
  name: string;
  is_dir: boolean;
  is_pak: boolean;
  size: number | null;
  files: number | null;
  kind: Kind;
}

/** How one name of a folder compares between client A and client B. */
export interface Mark {
  name: string;
  /** The items behind the name: one, or the parts of an archive (`Name.pak`, `Name_1.pak`). */
  parts: string[];
  status: "same" | "differs" | "only_a" | "only_b";
  added: number;
  removed: number;
  changed: number;
  same: number;
  files_a: number;
  files_b: number;
}

/** A part of a model: name, the texture the database gives it and whether the default look shows it. */
export interface ModelPart {
  index: number;
  name: string;
  texture: string | null;
  shown: boolean;
}

/** A choice of parts and textures for an assembled model. */
export interface Assembly {
  shown: number[];
  textures: Record<number, string>;
  hires: boolean;
  /** Overlay the effect (glow mask) textures as the emissive layer. */
  fx: boolean;
}

/** One row of the diagnostics report (`adv doctor`, the same checks as the CLI). */
export interface DoctorCheck {
  check: string;
  status: string;
  message: string;
}

/** The report of a finished Tools operation. */
export interface ToolReport {
  lines: string[];
  cancelled: boolean;
}

export interface Census {
  files: number;
  paks: number;
  bytes: number;
  kinds: { kind: Kind; count: number; bytes: number }[];
}

/** A match inside a text file or a `.loc` file. */
export interface TextHit {
  path: string;
  /** Entry id inside a `.loc` file; null for plain texts. */
  id: number | null;
  snippet: string;
}

/** A bounded raw byte window returned by the Hex Viewer command. */
/** Office parse result produced by the Rust core. */
export interface OfficePreview {
  format: string;
  format_name: string;
  title: string | null;
  author: string | null;
  sections: number;
  resources: number;
  markdown: string;
  text: string;
}

export interface BinaryWindow {
  /** Absolute offset of the first returned byte. */
  offset: number;
  /** Total decoded resource size. */
  total_size: number;
  /** Bytes in this window. */
  bytes: number[];
}

/** The heuristic overview of the start of a resource, computed in Rust (`adv_core::hexlab::analyze`). */
export interface HexAnalysis {
  sample_bytes: number;
  total_size: number;
  signature: string;
  entropy: number;
  printable_percent: number;
  zero_percent: number;
  /** Bytes per class: zero, whitespace, printable, control, high. */
  classes: [number, number, number, number, number];
  /** Entropy of each 1 KiB block, in bits per byte. */
  blocks: number[];
  strings: { offset: number; encoding: string; text: string }[];
  markers: { offset: number; name: string }[];
  header_words: { offset: number; hex: string; u32_le: number; u32_be: number; ascii: string }[];
  /** The most frequent byte values as [value, count]. */
  common: [number, number][];
  /** What the viewer's own parsers found (kind, model/texture/bank facts). */
  notes: string[];
  /** Named byte ranges of a known container format (PE sections, ICO images, chunks). */
  structure: { offset: number; len: number; label: string }[];
}

/** The limits of a search by properties (`adv query`); empty fields accept everything. */
export interface QueryArgs {
  under: string;
  kind?: string;
  name?: string;
  minSize?: number;
  minWidth?: number;
  minHeight?: number;
  minVertices?: number;
  maxVertices?: number;
  limit: number;
}

/** A file found by a search by properties. */
export interface QueryHit {
  path: string;
  kind: string;
  size: number;
  width: number | null;
  height: number | null;
  vertices?: number | null;
  triangles?: number | null;
}

/** One texture a part of a model refers to; `path` is empty when no archive has the file. */
export interface ModelDep {
  part: string;
  role: string;
  resource: string;
  path: string | null;
}

/** Checksums of a resource or of a range of it (hex digits in upper case for the 32-bit ones). */
export interface HexSums {
  bytes: number;
  crc32: string;
  adler32: string;
  md5: string;
  sha256: string;
}

/** One field of a data template laid over a resource. */
export interface HexField {
  path: string;
  offset: number;
  len: number;
  type_name: string;
  value: string;
}

/** A data template laid over the start of a resource; `error` explains an early stop. */
export interface HexTemplate {
  name: string;
  fields: HexField[];
  truncated: boolean;
  /** True when the offsets are those of the inflated data of a zlib resource. */
  inflated: boolean;
  error: string | null;
}

/** A built-in template for a documented format. */
/** A built-in template whose rules fit a resource. */
export interface HexSuggestion {
  name: string;
  title: string;
  why: string;
}

export interface HexTemplateInfo {
  name: string;
  text: string;
}

/** One bounded page from a binary pattern search. */
export interface BinarySearchResult {
  matches: number[];
  /** First candidate byte offset not examined; pass back to continue. */
  next_offset: number;
  /** Candidate start positions examined in this page. */
  scanned_bytes: number;
  complete: boolean;
  total_size: number;
}

/** One page of matches from a regular-expression search (`[offset, length]` each). */
export interface RegexSearchResult {
  matches: [number, number][];
  next_offset: number;
  complete: boolean;
  total_size: number;
}

/** One page of the differing byte runs of a resource on two clients (`[offset, length]` each). */
export interface HexDiffResult {
  runs: [number, number][];
  next_offset: number;
  complete: boolean;
  a_size: number;
  b_size: number;
}

/** What the export of every stream of a sound bank did. */
export interface BankExport {
  folder: string;
  written: number;
  failed: string[];
}

/** One change of an edited copy; offsets are those of the file after the earlier changes. */
export interface HexOp {
  kind: "replace" | "insert" | "delete";
  offset: number;
  bytes?: number[];
  length?: number;
}

/** A file found inside a resource by its signature. */
export interface CarvedFile {
  offset: number;
  len: number;
  name: string;
  ext: string;
  exact: boolean;
}

export interface LocItem {
  id: number;
  key: string | null;
  text: string;
}

/** One folder level of a `.loc` whose keys are paths. */
export interface LocFolder {
  folders: [string, number][];
  here: number;
  items: LocItem[];
}

export interface LocPage {
  total: number;
  matched: number;
  offset: number;
  items: LocItem[];
}

export interface GameVersion {
  head: string;
  version: string;
  /** Source-control revision from a `.rev` file; empty when absent. */
  revision: string;
  /** Date of that revision (YYYY-MM-DD); empty when absent. */
  date: string;
}

export interface Stream {
  name: string;
  frequency: number | null;
  channels: number;
  seconds: number | null;
}

export type Preview =
  | { kind: "text"; text: string; truncated: boolean }
  | {
      kind: "bev";
      version: number;
      project: string;
      languages: string[];
      chunks: [string, number][];
      names: string[];
      paths: string[];
      banks: string[];
      categories: string[];
      waves: string[];
      events: string[];
      sounds: string[];
    }
  | { kind: "svg"; svg: string; source: string; removed: number; removed_names: string[] }
  | { kind: "loc"; count: number; keys: boolean }
  | {
      kind: "image";
      width: number;
      height: number;
      format: string;
      guessed: boolean;
      candidates: [number, number][];
      index: number;
      labels: string[];
    }
  | { kind: "model"; vertices: number; triangles: number; stride: number }
  | { kind: "animation"; fps: number; frames: number; seconds: number; bones: number }
  | { kind: "video"; width: number; height: number; fps: number; seconds: number | null; frames: number | null }
  | { kind: "audio"; streams: Stream[] }
  | { kind: "binary"; len: number; hex: string };

/** Error from the app: a stable code to translate plus the technical English detail. */
export interface AppError {
  code: string;
  detail: string;
}

/** Size, subsampling, rate and length of a video, from `video_open`. */
export interface VideoInfo {
  width: number;
  height: number;
  chroma_shift_x: number;
  chroma_shift_y: number;
  fps: number;
  frames: number;
  frame_bytes: number;
}

export type Invoke = <T>(command: string, args?: Record<string, unknown>) => Promise<T>;

/** Normalises whatever a failed call threw into an [`AppError`]. */
export function toAppError(e: unknown): AppError {
  if (typeof e === "object" && e !== null && "code" in e && "detail" in e) {
    const { code, detail } = e as { code: unknown; detail: unknown };
    return { code: String(code), detail: String(detail) };
  }
  return { code: "unknown", detail: e instanceof Error ? e.message : String(e) };
}

/** True when the page runs inside the desktop app (and not in a plain browser). */
export function insideApp(w: object = window): boolean {
  return "__TAURI_INTERNALS__" in w;
}

/**
 * Wraps `invoke` so `onChange` learns how many calls are pending (for the activity bar).
 */
export function trackBusy(invoke: Invoke, onChange: (pending: number) => void): Invoke {
  let pending = 0;
  return async <T>(command: string, args?: Record<string, unknown>): Promise<T> => {
    pending += 1;
    onChange(pending);
    try {
      return await invoke<T>(command, args);
    } finally {
      pending -= 1;
      onChange(pending);
    }
  };
}

type ToolProgress = { tool: string; done: number; total: number; note: string };

/** The sessions of the "Two clients" tab: left and right. They are separate from the main window. */
export const TAB_SIDES = ["c", "d"] as const;

/** An invoke that talks to the second client: every call carries `side: "b"` (see `AppState` in the desktop crate). */
export function sideInvoke(invoke: Invoke, side: "a" | "b" | "c" | "d"): Invoke {
  return <T>(command: string, args?: Record<string, unknown>): Promise<T> => invoke<T>(command, { ...(args ?? {}), side });
}

/** Every api instance (and every client opened through it) has its own cache keys. */
let cacheScope = 0;

export function makeApi(invoke: Invoke) {
  let scope = ++cacheScope;
  // One native listener for the app's whole life, routed by `tool` id. `toolsPane` is rebuilt on
  // every full render (language change, folder close…) and would otherwise call `listen()` again
  // each time, leaking a native subscription per rebuild and making every open job panel react to
  // every other tool's progress (they all listened to the same unfiltered event).
  const progressHandlers = new Map<string, (p: ToolProgress) => void>();
  let progressSubscribed = false;
  return {
    raw: invoke,
    openPath: (path: string) => {
      clearCache();
      // A load still in flight for the old client must not be stored under a key of the new one.
      scope = ++cacheScope;
      return invoke<string>("open_path", { path });
    },
    listDir: (path: string) => invoke<Item[]>("list_dir", { path }),
    compareDir: (path: string, left = "a", right = "b") => invoke<Mark[]>("compare_dir", { path, left, right }),
    compareTree: (path: string, left = "a", right = "b") => invoke<{ entries: { path: string; kind: "added" | "removed" | "changed" }[]; truncated: boolean }>("compare_tree", { path, left, right }),
    compareSums: (path: string, left = "a", right = "b", offset = 0) => invoke<{ checked: number; different: string[]; identical: string[]; skipped: number; remaining: number }>("compare_sums", { path, left, right, offset }),
    compareContent: (path: string, left = "a", right = "b", offset = 0) => invoke<{ checked: number; different: string[]; identical: string[]; skipped: number; remaining: number }>("compare_content", { path, left, right, offset }),
    saveAs: (args: {
      path: string;
      format: "raw" | "png" | "wav" | "mp3" | "obj" | "glb" | "avi" | "txt" | "html" | "xml" | "csv";
      dest: string;
      textureIndex?: number;
      index?: number;
    }) =>
      invoke<void>("save_as", {
        path: args.path,
        format: args.format,
        dest: args.dest,
        textureIndex: args.textureIndex ?? null,
        index: args.index ?? null,
      }),
    saveText: (dest: string, text: string) => invoke<void>("save_text", { dest, text }),
    saveScreenshot: (dest: string, data: Uint8Array) => invoke<void>("save_screenshot", { dest, data: Array.from(data) }),
    fileKinds: (paths: string[]) => invoke<[string, Kind][]>("file_kinds", { paths }),
    gameVersion: () => invoke<GameVersion | null>("game_version"),
    doctor: (path: string, manifest?: string) => invoke<DoctorCheck[]>("doctor", { path, manifest: manifest?.trim() ? manifest.trim() : null }),
  /** Unpacks a whole .pak with the manifest; progress arrives as `tool-progress` events. */
  toolExtractAll: (path: string, output: string) =>
    invoke<ToolReport>("tool_extract_all", { path, output }),
  /** Checks the CRC of every archive under the path. */
  toolVerify: (path: string) => invoke<ToolReport>("tool_verify", { path }),
  /** Packs an extract-all folder into a new .pak. */
  toolPack: (folder: string, source: string, output: string) =>
    invoke<ToolReport>("tool_pack", { folder, source, output }),
  /** Runs extract-pack-compare on a copy of the archive. */
  toolRoundtrip: (path: string) => invoke<ToolReport>("tool_roundtrip", { path }),
  /** Makes a texture .bin from a .png or .dds, with the levels of the original. */
  toolTexImport: (image: string, like: string, dxt: number | null, output: string) =>
    invoke<ToolReport>("tool_tex_import", { image, like, dxt, output }),
  /** Asks the running Tools operation to stop. */
  toolCancel: () => invoke<boolean>("tool_cancel", undefined),
  /** Pauses the running Tools operation at the next entry boundary. */
  toolPause: () => invoke<boolean>("tool_pause", undefined),
  /** Resumes a paused Tools operation. */
  toolResume: () => invoke<boolean>("tool_resume", undefined),
  /** Runs `adv <args>` in-process and captures the output. */
  cliConsole: (args: string[]) =>
    invoke<{ code: number; stdout: string; stderr: string }>("cli_console", { args }),
  /**
   * Subscribes `handler` to the progress of one tool (`toolId`, as `emit_progress` names it on
   * the Rust side: `"unpack"`, `"verify"`, `"pack"`, `"roundtrip"`); a no-op outside the app. The
   * native event is subscribed once per `Api` and events are routed by `toolId`, so a later call
   * for the same `toolId` (the panel was rebuilt) replaces its handler instead of adding another
   * native listener, and a panel never sees another tool's progress.
   */
  onToolProgress: async (toolId: string, handler: (p: ToolProgress) => void): Promise<void> => {
    progressHandlers.set(toolId, handler);
    if (!insideApp() || progressSubscribed) return;
    progressSubscribed = true;
    try {
      const { listen } = await import("@tauri-apps/api/event");
      await listen<ToolProgress>("tool-progress", (e) => progressHandlers.get(e.payload.tool)?.(e.payload));
    } catch {
      /* progress events are a convenience */
      progressSubscribed = false;
    }
  },
  census: () => invoke<Census>("census"),
    copyToFolder: (path: string, dir: string) => invoke<string>("copy_to_folder", { path, dir }),
    exportBank: (path: string, dir: string, format: "wav" | "mp3" | "ogg") => invoke<BankExport>("export_bank", { path, dir, format }),
    queryFiles: (q: QueryArgs) => invoke<QueryHit[]>("query_files", { ...q }),
    modelDeps: (path: string) => invoke<ModelDep[]>("model_deps", { path }),
    workDirGet: () => invoke<{ dir: string; source: string }>("work_dir_get", undefined),
    workDirSet: (dir: string) => invoke<void>("work_dir_set", { dir }),
    exportFolder: (path: string, dir: string, mode: "raw" | "png" | "dds" | "glb" | "obj" | "video" | "avi") => invoke<BankExport>("export_folder", { path, dir, mode }),
    completePath: (prefix: string) => invoke<string[]>("complete_path", { prefix }),
    completeEntry: (archive: string, prefix: string) => invoke<string[]>("complete_entry", { archive, prefix }),
    findKind: (kind: string) => invoke<string[]>("find_kind", { kind }),
    search: (query: string, scope?: string, limit?: number) => invoke<string[]>("search", { query, scope: scope ?? null, limit: limit ?? null }),
    locPage: (path: string, query: string, offset: number, limit: number) =>
      invoke<LocPage>("loc_page", { path, query, offset, limit }),
    locFolder: (path: string, prefix: string, query: string, limit: number) =>
      invoke<LocFolder>("loc_folder", { path, prefix, query, limit }),
    searchText: (query: string, scope?: string, limit?: number) => invoke<TextHit[]>("search_text", { query, scope: scope ?? null, limit: limit ?? null }),
    preview: (path: string, textureIndex?: number) =>
      invoke<Preview>("preview", { path, textureIndex: textureIndex ?? null }),
    readBinaryWindow: (path: string, offset = 0, length = 4096) =>
      invoke<BinaryWindow>("read_binary_window", { path, offset, length }),
    hexAnalysis: (path: string) => invoke<HexAnalysis>("hex_analysis", { path }),
    hexSums: (path: string, offset?: number, length?: number) =>
      invoke<HexSums>("hex_sums", { path, offset: offset ?? null, length: length ?? null }),
    hexTemplates: () => invoke<HexTemplateInfo[]>("hex_templates"),
    hexCarve: (path: string) => invoke<CarvedFile[]>("hex_carve", { path }),
    hexSaveRange: (path: string, offset: number, length: number, dest: string) => invoke<number>("hex_save_range", { path, offset, length, dest }),
    hexSaveOps: (path: string, ops: HexOp[], dest: string) => invoke<{ bytes: number; edits: number }>("hex_save_ops", { path, ops, dest }),
    hexSaveCopy: (path: string, edits: [number, number[]][], dest: string) =>
      invoke<{ bytes: number; edits: number }>("hex_save_copy", { path, edits, dest }),
    hexTemplateSuggest: (path: string) => invoke<HexSuggestion[]>("hex_template_suggest", { path }),
    hexTemplate: (path: string, template: string) => invoke<HexTemplate>("hex_template", { path, template }),
    searchBinary: (path: string, pattern: number[], mask: number[], offset = 0, limit = 100) =>
      invoke<BinarySearchResult>("search_binary", { path, pattern, mask, offset, limit }),
    searchRegex: (path: string, pattern: string, ignoreCase: boolean, offset = 0, limit = 100) =>
      invoke<RegexSearchResult>("search_regex", { path, pattern, ignoreCase, offset, limit }),
    hexDiff: (path: string, otherPath: string, offset = 0, limit = 2000, otherSide: string | null = null) =>
      invoke<HexDiffResult>("hex_diff", { path, otherPath, offset, limit, otherSide }),
    /** Raw standalone media bytes for the built-in WebView audio/video element. */
    media: (path: string) => invoke<ArrayBuffer>("get_media", { path }),
    /** Native Rust Office parser; returns bounded Markdown/text and metadata. */
    office: (path: string) => invoke<OfficePreview>("office_preview", { path }),
    image: (path: string, textureIndex?: number) =>
      invoke<ArrayBuffer>("get_image", { path, textureIndex: textureIndex ?? null }),
    mesh: (path: string) => invoke<ArrayBuffer>("get_mesh", { path }),
    clips: (path: string) => invoke<string[]>("get_clips", { path }),
    animatedGlb: (path: string, clip: string) => invoke<ArrayBuffer>("get_animated_glb", { path, clip }),
    texturedGlb: (path: string, clip: string | null, texture: string | null) =>
      invoke<ArrayBuffer>("get_textured_glb", { path, clip, texture }),
    vesselList: () => invoke<string[]>("vessel_list", undefined),
    vesselJson: (name: string) => invoke<string>("vessel_json", { name }),
    vesselGlb: (name: string, items: string[] | null, paint: string | null) => invoke<ArrayBuffer>("vessel_glb", { name, items, paint }),
    modelParts: (path: string) => invoke<ModelPart[]>("get_model_parts", { path }),
    assembledGlb: (path: string, clip: string | null, assembly: Assembly) =>
      invoke<ArrayBuffer>("get_assembled_glb", { path, clip, assembly }),
    audio: (path: string, index: number) => cached(`${scope}:a:${path}:${index}`, () => invoke<ArrayBuffer>("get_audio", { path, index })),
    videoOpen: (path: string) => invoke<VideoInfo>("video_open", { path }),
    videoAudio: (path: string) => cached(`${scope}:v:${path}`, () => invoke<ArrayBuffer>("video_audio", { path })),
    videoFrames: (path: string, start: number, count: number) =>
      invoke<ArrayBuffer>("video_frames", { path, start, count }),
  };
}

export type Api = ReturnType<typeof makeApi>;
