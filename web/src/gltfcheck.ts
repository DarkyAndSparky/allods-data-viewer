/** The part of a glTF document that says which materials ask for a picture. */
export interface GltfMaterials {
  materials?: { pbrMetallicRoughness?: { baseColorTexture?: unknown } }[];
}

/** Number of materials of a glTF document that ask for a base colour texture. */
export function texturedMaterialCount(json: GltfMaterials): number {
  return (json.materials ?? []).filter((m) => m.pbrMetallicRoughness?.baseColorTexture !== undefined).length;
}

/**
 * Whether textures were asked for but none arrived. The glTF loader swallows a picture that
 * cannot be loaded and gives a plain white material, so this is the only way to notice it.
 */
export function texturesLost(asked: number, loaded: number): boolean {
  return asked > 0 && loaded === 0;
}
