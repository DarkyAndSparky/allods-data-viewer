import { BufferGeometry, Object3D, Mesh as ThreeMesh } from "three";

/** Releases GPU resources owned by a detached glTF scene. Shared material/texture instances are disposed once. */
export function disposeGltfScene(root: Object3D, protectedMaterial?: object): void {
  const geometries = new Set<BufferGeometry>();
  const materials = new Set<object>();
  const textures = new Set<{ dispose: () => void }>();
  const collectTexture = (value: unknown): void => {
    if (value && typeof value === "object" && "isTexture" in value && typeof (value as { dispose?: unknown }).dispose === "function") {
      textures.add(value as unknown as { dispose: () => void });
    }
  };
  root.traverse((object) => {
    const mesh = object as ThreeMesh;
    if (mesh.geometry) geometries.add(mesh.geometry);
    const list = Array.isArray(mesh.material) ? mesh.material : mesh.material ? [mesh.material] : [];
    for (const material of list) {
      if (material === protectedMaterial) continue;
      if (materials.has(material)) continue;
      materials.add(material);
      for (const value of Object.values(material)) collectTexture(value);
      const uniforms = (material as { uniforms?: Record<string, { value?: unknown }> }).uniforms;
      if (uniforms) for (const uniform of Object.values(uniforms)) collectTexture(uniform.value);
    }
    const skeleton = (object as ThreeMesh & { skeleton?: { boneTexture?: { dispose: () => void } | null } }).skeleton;
    if (skeleton?.boneTexture) textures.add(skeleton.boneTexture);
  });
  for (const texture of textures) texture.dispose();
  for (const material of materials) (material as { dispose?: () => void }).dispose?.();
  for (const geometry of geometries) geometry.dispose();
}
