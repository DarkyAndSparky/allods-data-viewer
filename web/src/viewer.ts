import {
  AmbientLight,
  AxesHelper,
  Box3,
  AnimationAction,
  AdditiveBlending,
  AnimationClip,
  AnimationMixer,
  DoubleSide,
  Clock,
  Object3D,
  BufferAttribute,
  BufferGeometry,
  Color,
  DirectionalLight,
  GridHelper,
  Line,
  LineBasicMaterial,
  MeshBasicMaterial,
  SphereGeometry,
  Vector3,
  Group,
  LoopOnce,
  LoopRepeat,
  Mesh as ThreeMesh,
  MeshStandardMaterial,
  PerspectiveCamera,
  Scene,
  SkeletonHelper,
  WebGLRenderer,
} from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Mesh } from "./mesh";
import { texturedMaterialCount, texturesLost } from "./gltfcheck";
import { glowingMeshes, objText, swapTextures } from "./viewer-glb";
import { disposeGltfScene } from "./viewer-resources";

/** Background colours of the scene; the first one is the default. */
export const SCENE_BACKGROUNDS = { dark: 0x16181d, gray: 0x6b6f78, light: 0xe8e4d8, black: 0x000000 } as const;

/** Where the axis arrows are drawn: not at all, at the model, or as a compass in the bottom-left corner. */
export type AxesMode = "off" | "model" | "corner";
/** Which grids are drawn: none, the horizontal "floor", the vertical "wall", or both. */
export type GridMode = "off" | "floor" | "wall" | "both";

/** The base scene settings of the model viewer. */
export interface SceneOptions {
  background: keyof typeof SCENE_BACKGROUNDS;
  /** Overall brightness change in percent, -100 (black) .. +300. */
  brightness: number;
  /** Strength of the movable light in percent of the default (0..400). */
  lightPower: number;
  /** Direction of the movable light seen from the camera: left/right angle and up/down angle, degrees. */
  lightAzimuth: number;
  lightElevation: number;
  axes: AxesMode;
  grid: GridMode;
  /** Position of each grid along its axis, percent of the model radius (-200..200). */
  floorPos: number;
  wallPos: number;
  /** Size of each grid, percent of the default (20..400). */
  floorSize: number;
  wallSize: number;
  autoRotate: boolean;
  /** Draw a small sun and a line to the model, so the light direction can be seen. */
  showLight: boolean;
}

export const DEFAULT_SCENE: SceneOptions = {
  background: "dark",
  brightness: 0,
  lightPower: 100,
  lightAzimuth: 18,
  lightElevation: 32,
  axes: "off",
  grid: "off",
  floorPos: -100,
  wallPos: -100,
  floorSize: 100,
  wallSize: 100,
  autoRotate: false,
  showLight: false,
};

/** A small orbit viewer for one untextured model. Call `dispose` when it is no longer shown. */
export type ViewSide = "front" | "back" | "left" | "right" | "top" | "bottom";
export const VIEW_SIDES: ViewSide[] = ["front", "back", "left", "right", "top", "bottom"];

export class ModelViewer {
  private renderer: WebGLRenderer;
  private scene = new Scene();
  private camera = new PerspectiveCamera(45, 1, 0.01, 10000);
  private controls: OrbitControls;
  private material = new MeshStandardMaterial({ color: 0xc9b98f, roughness: 0.8, metalness: 0.05, flatShading: false });
  private geometry = new BufferGeometry();
  private mesh: ThreeMesh;
  private pivot = new Group();
  private observer: ResizeObserver;
  private frame = 0;
  private clock = new Clock();
  private mixer: AnimationMixer | null = null;
  private clips: AnimationClip[] = [];
  private fxMeshes: ThreeMesh[] = [];
  private bones: SkeletonHelper | null = null;
  private bonesOn = false;
  private animated: Object3D | null = null;
  private action: AnimationAction | null = null;
  private looping = true;
  private paused = false;
  private ambient = new AmbientLight(0xffffff, 0.55);
  private sun = new DirectionalLight(0xffffff, 2.2);
  private axes: AxesHelper | null = null;
  private lightMark: Group | null = null;
  private floor: GridHelper | null = null;
  private wall: GridHelper | null = null;
  private cornerAxes = false;
  private compassScene = new Scene();
  private compassCamera = new PerspectiveCamera(40, 1, 0.1, 20);
  private radius = 1;
  private dims: [number, number, number] = [0, 0, 0];
  private center: [number, number, number] = [0, 0, 0];

  /** Throws when WebGL is not available. */
  constructor(private host: HTMLElement, data: Mesh) {
    this.renderer = new WebGLRenderer({ antialias: true });
    this.renderer.setPixelRatio(window.devicePixelRatio);
    this.scene.background = new Color(0x16181d);
    this.host.append(this.renderer.domElement);

    this.geometry.setAttribute("position", new BufferAttribute(data.positions, 3));
    this.geometry.setAttribute("uv", new BufferAttribute(data.uvs, 2));
    this.geometry.setIndex(new BufferAttribute(data.indices, 1));
    this.geometry.computeVertexNormals();
    this.material.side = 2; // double sided: winding is not verified yet
    this.mesh = new ThreeMesh(this.geometry, this.material);
    this.pivot.add(this.mesh);
    this.scene.add(this.pivot);

    this.compassScene.add(new AxesHelper(1));
    this.scene.add(this.ambient);
    this.sun.position.set(1, 2, 3);
    this.camera.add(this.sun);
    this.scene.add(this.camera);

    const [x0, y0, z0, x1, y1, z1] = data.bounds;
    this.dims = [x1 - x0, y1 - y0, z1 - z0];
    this.center = [(x0 + x1) / 2, (y0 + y1) / 2, (z0 + z1) / 2];
    this.radius = Math.max(Math.hypot(x1 - x0, y1 - y0, z1 - z0) / 2, 1e-3);
    this.mesh.position.set(-this.center[0], -this.center[1], -this.center[2]);

    this.controls = new OrbitControls(this.camera, this.renderer.domElement);
    this.controls.enableDamping = true;
    this.resize();
    this.resetView();

    this.observer = new ResizeObserver(() => this.resize());
    this.observer.observe(this.host);
    const tick = () => {
      this.frame = requestAnimationFrame(tick);
      this.controls.update();
      const dt = this.clock.getDelta();
      if (this.mixer && !this.paused) this.mixer.update(dt);
      this.renderer.render(this.scene, this.camera);
      if (this.cornerAxes) this.drawCompass();
    };
    tick();
  }

  /**
   * Puts the camera in front of the model, looking at its centre, far enough that the whole
   * bounding sphere fits both the vertical and the horizontal field of view.
   */
  resetView(): void {
    const vertical = (this.camera.fov * Math.PI) / 180 / 2;
    const horizontal = Math.atan(Math.tan(vertical) * this.camera.aspect);
    const distance = (this.radius / Math.sin(Math.min(vertical, horizontal))) * 1.1;
    this.camera.near = this.radius / 100;
    this.camera.far = this.radius * 100 + distance;
    this.camera.position.set(0, distance * 0.25, distance * 0.97);
    this.camera.updateProjectionMatrix();
    this.controls.target.set(0, 0, 0);
    this.controls.update();
  }

  /** Applies the base scene settings: background, light, axes, grids and auto-rotation. */
  setScene(o: SceneOptions): void {
    this.scene.background = new Color(SCENE_BACKGROUNDS[o.background] ?? SCENE_BACKGROUNDS.dark);
    const k = Math.max(0, 1 + o.brightness / 100);
    this.ambient.intensity = 0.55 * k;
    this.sun.intensity = 2.2 * (o.lightPower / 100) * k;
    const az = (o.lightAzimuth * Math.PI) / 180;
    const el = (o.lightElevation * Math.PI) / 180;
    this.sun.position.set(Math.sin(az) * Math.cos(el), Math.sin(el), Math.cos(az) * Math.cos(el)).multiplyScalar(3);
    this.disposeLightMark();
    if (o.showLight) this.lightMark = this.makeLightMark();
    this.axes?.removeFromParent();
    this.axes?.dispose();
    this.axes = null;
    this.cornerAxes = o.axes === "corner";
    if (o.axes === "model") {
      this.axes = new AxesHelper(this.radius * 1.3);
      this.scene.add(this.axes);
    }
    for (const g of [this.floor, this.wall]) {
      g?.removeFromParent();
      g?.dispose();
    }
    this.floor = this.wall = null;
    const size = (pct: number): number => this.radius * 4 * (pct / 100);
    if (o.grid === "floor" || o.grid === "both") {
      this.floor = new GridHelper(size(o.floorSize), 20, 0x8a8472, 0x4a4638);
      this.floor.position.y = (this.radius * o.floorPos) / 100;
      this.scene.add(this.floor);
    }
    if (o.grid === "wall" || o.grid === "both") {
      this.wall = new GridHelper(size(o.wallSize), 20, 0x728a84, 0x384a46);
      this.wall.rotation.x = Math.PI / 2;
      this.wall.position.z = (this.radius * o.wallPos) / 100;
      this.scene.add(this.wall);
    }
    this.controls.autoRotate = o.autoRotate;
  }

  /** Releases the geometry and materials of the previous light marker. */
  private disposeLightMark(): void {
    if (!this.lightMark) return;
    this.lightMark.traverse((object) => {
      const resource = object as ThreeMesh;
      resource.geometry?.dispose();
      const materials = Array.isArray(resource.material)
        ? resource.material
        : resource.material
          ? [resource.material]
          : [];
      for (const material of materials) material.dispose();
    });
    this.lightMark.removeFromParent();
    this.lightMark = null;
  }

  /** A small sun on the light's side of the model and a line to the centre. */
  private makeLightMark(): Group {
    const dir = this.sun.position.clone().normalize().multiplyScalar(this.radius * 2.2);
    const g = new Group();
    const sun = new ThreeMesh(new SphereGeometry(Math.max(this.radius * 0.07, 1e-3), 16, 12), new MeshBasicMaterial({ color: 0xffd23c }));
    sun.position.copy(dir);
    const line = new Line(new BufferGeometry().setFromPoints([dir, new Vector3()]), new LineBasicMaterial({ color: 0xffd23c }));
    g.add(sun, line);
    this.scene.add(g);
    return g;
  }

  /** The picture the user sees now, as PNG bytes (empty when the browser cannot make one). */
  async snapshotPng(): Promise<Uint8Array> {
    this.renderer.render(this.scene, this.camera);
    if (this.cornerAxes) this.drawCompass();
    const blob = await new Promise<Blob | null>((done) => this.renderer.domElement.toBlob(done, "image/png"));
    return blob ? new Uint8Array(await blob.arrayBuffer()) : new Uint8Array();
  }

  /** The compass in the corner: the same orientation as the main camera, drawn in its own small viewport. */
  private drawCompass(): void {
    const size = Math.min(96, this.host.clientHeight / 2, this.host.clientWidth / 2);
    this.compassCamera.position.copy(this.camera.position).sub(this.controls.target).setLength(3);
    this.compassCamera.up.copy(this.camera.up);
    this.compassCamera.lookAt(0, 0, 0);
    const r = this.renderer;
    r.autoClear = false;
    r.clearDepth();
    r.setScissorTest(true);
    r.setViewport(8, 8, size, size);
    r.setScissor(8, 8, size, size);
    r.render(this.compassScene, this.compassCamera);
    r.setScissorTest(false);
    r.setViewport(0, 0, this.host.clientWidth, this.host.clientHeight);
    r.autoClear = true;
  }

  setWireframe(on: boolean): void {
    this.material.wireframe = on;
    this.animated?.traverse((o) => {
      const mat = (o as ThreeMesh).material;
      for (const m of Array.isArray(mat) ? mat : mat ? [mat] : []) (m as { wireframe?: boolean }).wireframe = on;
    });
  }

  /** Width, height and depth of the model's bounding box in model units. */
  size(): [number, number, number] {
    return this.dims;
  }

  /** Flat shading shows the faces; smooth shading (the default) hides them. */
  setFlat(on: boolean): void {
    const apply = (material: { flatShading?: boolean; needsUpdate?: boolean }): void => {
      if (material.flatShading === undefined) return;
      material.flatShading = on;
      material.needsUpdate = true;
    };
    apply(this.material);
    this.animated?.traverse((object) => {
      const value = (object as ThreeMesh).material;
      for (const material of Array.isArray(value) ? value : value ? [value] : []) {
        apply(material as { flatShading?: boolean; needsUpdate?: boolean });
      }
    });
  }

  /** Looks at the model from one side, keeping the current distance. The Z-up switch is respected by the pivot. */
  viewFrom(side: ViewSide): void {
    const d = Math.max(this.camera.position.distanceTo(this.controls.target), this.radius);
    const dir: Record<ViewSide, [number, number, number]> = {
      front: [0, 0, 1], back: [0, 0, -1], left: [-1, 0, 0], right: [1, 0, 0], top: [0, 1, 0.001], bottom: [0, -1, 0.001],
    };
    const [x, y, z] = dir[side];
    this.camera.position.set(x * d, y * d, z * d);
    this.controls.target.set(0, 0, 0);
    this.controls.update();
  }

  /** Many game formats are Z-up; turning the model by -90° about X makes it stand. */
  setZUp(on: boolean): void {
    this.pivot.rotation.x = on ? -Math.PI / 2 : 0;
  }

  /**
   * Replaces the static mesh with a skinned model from a binary glTF file and plays its first
   * animation (looping unless `setLoop(false)` was called). Throws when the file cannot be read as glTF.
   */
  async playGlb(buf: ArrayBuffer, keepMaterials = false, fit = false): Promise<void> {
    const request = ++this.glbRequest;
    const gltf = await new GLTFLoader().parseAsync(buf, "");
    // Parsing is asynchronous: a slow previous model must never replace a newer selection.
    if (request !== this.glbRequest) {
      disposeGltfScene(gltf.scene, this.material);
      return;
    }
    if (keepMaterials) {
      // The loader gives a plain white material for a picture it could not load and says
      // nothing. Make that a visible error instead of a white model.
      const loaded = new Set<unknown>();
      gltf.scene.traverse((o) => {
        const mat = (o as ThreeMesh).material;
        for (const m of Array.isArray(mat) ? mat : mat ? [mat] : []) {
          if ((m as { map?: unknown }).map) loaded.add(m);
        }
      });
      const asked = texturedMaterialCount(gltf.parser.json as Parameters<typeof texturedMaterialCount>[0]);
      if (!fit && texturesLost(asked, loaded.size)) {
        disposeGltfScene(gltf.scene, this.material);
        throw new Error("the pictures could not be loaded into the viewer");
      }
    }
    this.stopAnimation();
    gltf.scene.traverse((o) => {
      const m = o as ThreeMesh;
      if (m.isMesh) {
        if (!keepMaterials) m.material = this.material;
        m.frustumCulled = false;
      }
    });
    gltf.scene.position.copy(this.mesh.position);
    if (fit) {
      // A model that is not the one the viewer was made for (a composite ship): frame its own box.
      gltf.scene.position.set(0, 0, 0);
      gltf.scene.updateMatrixWorld(true);
      const box = new Box3().setFromObject(gltf.scene);
      if (!box.isEmpty()) {
        const c = box.getCenter(new Vector3());
        const d = box.getSize(new Vector3());
        this.center = [c.x, c.y, c.z];
        this.dims = [d.x, d.y, d.z];
        this.radius = Math.max(d.length() / 2, 1e-3);
        gltf.scene.position.set(-c.x, -c.y, -c.z);
        this.resetView();
      }
    }
    this.clips = gltf.animations;
    this.fxMeshes = [];
    if (fit) this.fxMeshes = glowingMeshes(gltf.scene);
    this.mesh.visible = false;
    this.pivot.add(gltf.scene);
    this.animated = gltf.scene;
    // A fitted model (a ship) stands in its assembled pose: its clips (a death, a sail) would fly the parts apart.
    const clip = fit ? undefined : gltf.animations[0];
    if (clip) {
      this.mixer = new AnimationMixer(gltf.scene);
      this.action = this.mixer.clipAction(clip);
      this.action.clampWhenFinished = true;
      this.applyLoop();
      this.action.play();
    }
    this.paused = false;
    this.syncBones();
  }

  /** True while a glTF model (textured or animated) is on show. */
  /** Shows the pictures of a glTF model (`true`) or plain grey material (`false`). */
  setTextures(on: boolean): void {
    if (this.animated) swapTextures(this.animated, on, this.material, this.ownMaterials);
  }

  /** The model on show as Wavefront OBJ text ("" without a glTF model). */
  exportObj(): string {
    return this.animated ? objText(this.animated) : "";
  }

  private ownMaterials = new WeakMap<object, unknown>();
  /** Invalidates GLB parses that finish after a newer model request or an explicit clear. */
  private glbRequest = 0;

  hasGlb(): boolean {
    return this.animated !== null;
  }

  /** Shows or hides the bones of the glTF model on show; gives how many bones it has (0: none, nothing is drawn). */
  setBones(on: boolean): number {
    this.bonesOn = on;
    this.syncBones();
    return this.bones?.bones.length ?? 0;
  }

  private syncBones(): void {
    if (this.bones) {
      this.scene.remove(this.bones);
      this.bones.dispose();
      this.bones = null;
    }
    if (!this.bonesOn || !this.animated) return;
    const helper = new SkeletonHelper(this.animated);
    if (helper.bones.length === 0) return;
    (helper.material as LineBasicMaterial).depthTest = false;
    helper.renderOrder = 10;
    this.bones = helper;
    this.scene.add(helper);
  }

  /** The names of the animations of the glTF model on show. */
  clipNames(): string[] {
    return this.clips.map((c) => c.name);
  }

  /** Plays the animation of that name (looping unless `setLoop(false)`), or stands in the assembled pose for `null`. */
  playClip(name: string | null): void {
    this.mixer?.stopAllAction();
    this.mixer = null;
    this.action = null;
    const clip = name === null ? undefined : this.clips.find((c) => c.name === name);
    if (!clip || !this.animated) return;
    this.mixer = new AnimationMixer(this.animated);
    this.action = this.mixer.clipAction(clip);
    this.action.clampWhenFinished = true;
    this.applyLoop();
    this.action.play();
  }

  /** Shows or hides the effects (flames, glows) of the model on show; gives how many effect meshes it has. */
  setEffects(on: boolean): number {
    for (const m of this.fxMeshes) m.visible = on;
    return this.fxMeshes.length;
  }

  /** Invalidates pending GLTF parses without changing the model currently on screen. */
  invalidateGlbLoads(): void {
    this.glbRequest++;
  }

  /** Back to the static mesh. */
  stopAnimation(): void {
    // Also invalidates any GLB parse still in flight.
    this.glbRequest++;
    this.mixer?.stopAllAction();
    this.mixer = null;
    this.action = null;
    if (this.animated) {
      this.pivot.remove(this.animated);
      disposeGltfScene(this.animated, this.material);
    }
    this.animated = null;
    this.clips = [];
    this.fxMeshes = [];
    this.syncBones();
    this.mesh.visible = true;
  }

  /** Loop (default) or play the animation once and stay on its last frame. */
  setLoop(on: boolean): void {
    this.looping = on;
    this.applyLoop();
    if (on && this.action && !this.action.isRunning()) this.action.reset().play();
  }

  private applyLoop(): void {
    this.action?.setLoop(this.looping ? LoopRepeat : LoopOnce, Infinity);
  }

  /** Pauses or resumes the playing animation. */
  setPaused(on: boolean): void {
    this.paused = on;
  }

  /** Current time of the playing animation in seconds (0 without one). */
  animationTime(): number {
    return this.mixer?.time ?? 0;
  }

  private resize(): void {
    const w = Math.max(this.host.clientWidth, 1);
    const h = Math.max(this.host.clientHeight, 1);
    this.renderer.setSize(w, h, false);
    this.renderer.domElement.style.width = "100%";
    this.renderer.domElement.style.height = "100%";
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
  }

  dispose(): void {
    cancelAnimationFrame(this.frame);
    this.stopAnimation();
    this.disposeLightMark();
    this.compassScene.traverse((o) => {
      const mesh = o as ThreeMesh;
      mesh.geometry?.dispose();
      const list = Array.isArray(mesh.material) ? mesh.material : mesh.material ? [mesh.material] : [];
      for (const material of list) material.dispose();
    });
    this.mixer?.stopAllAction();
    this.observer.disconnect();
    this.controls.dispose();
    this.axes?.dispose();
    this.floor?.dispose();
    this.wall?.dispose();
    this.geometry.dispose();
    this.material.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
