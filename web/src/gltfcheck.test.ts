import { describe, expect, it } from "vitest";
import { texturedMaterialCount, texturesLost } from "./gltfcheck";

describe("texturedMaterialCount", () => {
  it("counts only the materials with a base colour texture", () => {
    const json = {
      materials: [
        { pbrMetallicRoughness: { baseColorTexture: { index: 0 } } },
        { pbrMetallicRoughness: { metallicFactor: 0 } },
        {},
        { pbrMetallicRoughness: { baseColorTexture: { index: 1 } } },
      ],
    };
    expect(texturedMaterialCount(json)).toBe(2);
  });

  it("is zero without materials", () => {
    expect(texturedMaterialCount({})).toBe(0);
    expect(texturedMaterialCount({ materials: [] })).toBe(0);
  });
});

describe("texturesLost", () => {
  it("is true only when textures were asked for and none loaded", () => {
    expect(texturesLost(20, 0)).toBe(true);
    expect(texturesLost(20, 1)).toBe(false);
    expect(texturesLost(20, 20)).toBe(false);
    expect(texturesLost(0, 0)).toBe(false);
  });
});
