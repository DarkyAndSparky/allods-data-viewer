import type { Preview } from "./api";
import { formatBytes } from "./format";
import { formatDuration } from "./paths";
import type { Key } from "./i18n";

/** The facts a preview already knows about the file, as `label key` / value rows for the information panel. */
export function previewFacts(p: Preview): Array<[Key, string]> {
  switch (p.kind) {
    case "image":
      return [["factSize", `${p.width} × ${p.height}`], ["factFormat", p.format]];
    case "model":
      return [["factVertices", String(p.vertices)], ["factTriangles", String(p.triangles)], ["factStride", `${p.stride} B`]];
    case "animation":
      return [["factFps", String(p.fps)], ["factFrames", String(p.frames)], ["factDuration", formatDuration(p.seconds)], ["factBones", String(p.bones)]];
    case "video": {
      const rows: Array<[Key, string]> = [["factSize", `${p.width} × ${p.height}`], ["factFps", String(p.fps)]];
      if (p.seconds !== null) rows.push(["factDuration", formatDuration(p.seconds)]);
      if (p.frames !== null) rows.push(["factFrames", String(p.frames)]);
      return rows;
    }
    case "audio":
      return [["factStreams", String(p.streams.length)]];
    case "loc":
      return [["factEntries", String(p.count)]];
    case "text":
      return [["factLines", String(p.text.split("\n").length)], ["factChars", String(p.text.length)]];
    case "bev":
      return [["factVersion", String(p.version)], ["factProject", p.project], ["factEvents", String(p.events.length)], ["factBanks", String(p.banks.length)]];
    case "binary":
      return [["factSize", formatBytes(p.len)]];
    case "svg":
      return [["factChars", String(p.source.length)]];
  }
}
