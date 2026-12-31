import { AdditiveBlending, DoubleSide, type Material, type Mesh as ThreeMesh, type Object3D } from "three";
import { OBJExporter } from "three/addons/exporters/OBJExporter.js";

/** Swaps the materials of a glTF model for a plain one (`on` false) and back; `own` remembers the originals. */
export function swapTextures(root: Object3D, on: boolean, plain: Material, own: WeakMap<object, unknown>): void {
  root.traverse((o) => {
    const m = o as ThreeMesh;
    if (!m.isMesh) return;
    const kept = own.get(m) as ThreeMesh["material"] | undefined;
    if (on) {
      if (kept) m.material = kept;
    } else {
      if (!kept) own.set(m, m.material);
      m.material = plain;
    }
  });
}

/** The object as Wavefront OBJ text. */
export function objText(root: Object3D): string {
  return new OBJExporter().parse(root);
}

/** Effects (nodes named `fx:`) glow: their meshes get additive light, no depth, both sides; gives those meshes. */
export function glowingMeshes(root: Object3D): ThreeMesh[] {
  const found: ThreeMesh[] = [];
  root.traverse((o) => {
    const m = o as ThreeMesh;
    if (!m.isMesh) return;
    for (let n: Object3D | null = m; n; n = n.parent) {
      if (!n.name.startsWith("fx:")) continue;
      const mats = (Array.isArray(m.material) ? m.material : [m.material]).map((x) => {
        const c = x.clone();
        c.blending = AdditiveBlending;
        c.transparent = true;
        c.depthWrite = false;
        c.side = DoubleSide;
        return c;
      });
      m.material = Array.isArray(m.material) ? mats : (mats[0] as ThreeMesh["material"]);
      found.push(m);
      break;
    }
  });
  return found;
}
