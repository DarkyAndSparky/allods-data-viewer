import { describe, expect, it } from "vitest";
import { previewFacts } from "./infofacts";

describe("the facts of a preview", () => {
  it("lists the size of a picture and the counts of a model", () => {
    expect(previewFacts({ kind: "image", width: 64, height: 32, format: "DXT5", guessed: false, candidates: [], index: 0, labels: [] })).toEqual([["factSize", "64 × 32"], ["factFormat", "DXT5"]]);
    expect(previewFacts({ kind: "model", vertices: 9, triangles: 3, stride: 32 }).map((r) => r[1])).toEqual(["9", "3", "32 B"]);
  });
  it("counts the lines of a text", () => {
    expect(previewFacts({ kind: "text", text: "a\nb", truncated: false })[0]).toEqual(["factLines", "2"]);
  });
});
