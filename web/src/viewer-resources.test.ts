import { describe, expect, it, vi } from "vitest";
import { BufferGeometry, Mesh, MeshBasicMaterial, Object3D, Texture } from "three";
import { disposeGltfScene } from "./viewer-resources";

describe("glTF resource disposal", () => {
  it("disposes shared geometry, materials and textures once", () => {
    const root = new Object3D();
    const geometry = new BufferGeometry();
    const texture = new Texture();
    const material = new MeshBasicMaterial({ map: texture });
    const geometryDispose = vi.spyOn(geometry, "dispose");
    const materialDispose = vi.spyOn(material, "dispose");
    const textureDispose = vi.spyOn(texture, "dispose");
    root.add(new Mesh(geometry, material), new Mesh(geometry, material));

    disposeGltfScene(root);

    expect(geometryDispose).toHaveBeenCalledTimes(1);
    expect(materialDispose).toHaveBeenCalledTimes(1);
    expect(textureDispose).toHaveBeenCalledTimes(1);
  });

  it("preserves a material shared with the viewer", () => {
    const root = new Object3D();
    const geometry = new BufferGeometry();
    const shared = new MeshBasicMaterial();
    const geometryDispose = vi.spyOn(geometry, "dispose");
    const materialDispose = vi.spyOn(shared, "dispose");
    root.add(new Mesh(geometry, shared));

    disposeGltfScene(root, shared);

    expect(geometryDispose).toHaveBeenCalledTimes(1);
    expect(materialDispose).not.toHaveBeenCalled();
  });
});
