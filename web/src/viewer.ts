import {
  AmbientLight,
  AxesHelper,
  AnimationAction,
  AnimationMixer,
  Clock,
  Object3D,
  BufferAttribute,
  BufferGeometry,
  Color,
  DirectionalLight,
  GridHelper,
  Group,
  LoopOnce,
  LoopRepeat,
  Mesh as ThreeMesh,
  MeshStandardMaterial,
  PerspectiveCamera,
  Scene,
  WebGLRenderer,
} from "three";
import { OrbitControls } from "three/addons/controls/OrbitControls.js";
import { GLTFLoader } from "three/addons/loaders/GLTFLoader.js";
import type { Mesh } from "./mesh";
import { texturedMaterialCount, texturesLost } from "./gltfcheck";

/** Background colours of the scene; the first one is the default. */
export const SCENE_BACKGROUNDS = { dark: 0x16181d, gray: 0x6b6f78, light: 0xe8e4d8, black: 0x000000 } as const;

/** The base scene settings of the model viewer. */
export interface SceneOptions {
  background: keyof typeof SCENE_BACKGROUNDS;
  /** Light strength in percent of the default (20..200). */
  light: number;
  axes: boolean;
  grid: boolean;
  autoRotate: boolean;
}

export const DEFAULT_SCENE: SceneOptions = { background: "dark", light: 100, axes: false, grid: false, autoRotate: false };

/** A small orbit viewer for one untextured model. Call `dispose` when it is no longer shown. */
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
  private animated: Object3D | null = null;
  private action: AnimationAction | null = null;
  private looping = true;
  private paused = false;
  private ambient = new AmbientLight(0xffffff, 0.55);
  private sun = new DirectionalLight(0xffffff, 2.2);
  private axes: AxesHelper | null = null;
  private grid: GridHelper | null = null;
  private radius = 1;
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

    this.scene.add(this.ambient);
    this.sun.position.set(1, 2, 3);
    this.camera.add(this.sun);
    this.scene.add(this.camera);

    const [x0, y0, z0, x1, y1, z1] = data.bounds;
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

  /** Applies the base scene settings: background, light strength, axes, grid and auto-rotation. */
  setScene(o: SceneOptions): void {
    this.scene.background = new Color(SCENE_BACKGROUNDS[o.background] ?? SCENE_BACKGROUNDS.dark);
    const k = Math.min(200, Math.max(20, o.light)) / 100;
    this.ambient.intensity = 0.55 * k;
    this.sun.intensity = 2.2 * k;
    this.axes?.removeFromParent();
    this.axes?.dispose();
    this.axes = null;
    if (o.axes) {
      this.axes = new AxesHelper(this.radius * 1.3);
      this.scene.add(this.axes);
    }
    this.grid?.removeFromParent();
    this.grid?.dispose();
    this.grid = null;
    if (o.grid) {
      this.grid = new GridHelper(this.radius * 4, 20, 0x8a8472, 0x4a4638);
      this.grid.position.y = -this.radius;
      this.scene.add(this.grid);
    }
    this.controls.autoRotate = o.autoRotate;
  }

  setWireframe(on: boolean): void {
    this.material.wireframe = on;
    this.animated?.traverse((o) => {
      const mat = (o as ThreeMesh).material;
      for (const m of Array.isArray(mat) ? mat : mat ? [mat] : []) (m as { wireframe?: boolean }).wireframe = on;
    });
  }

  /** Many game formats are Z-up; turning the model by -90° about X makes it stand. */
  setZUp(on: boolean): void {
    this.pivot.rotation.x = on ? -Math.PI / 2 : 0;
  }

  /**
   * Replaces the static mesh with a skinned model from a binary glTF file and plays its first
   * animation (looping unless `setLoop(false)` was called). Throws when the file cannot be read as glTF.
   */
  async playGlb(buf: ArrayBuffer, keepMaterials = false): Promise<void> {
    const gltf = await new GLTFLoader().parseAsync(buf, "");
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
      if (texturesLost(asked, loaded.size)) {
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
    this.mesh.visible = false;
    this.pivot.add(gltf.scene);
    this.animated = gltf.scene;
    const clip = gltf.animations[0];
    if (clip) {
      this.mixer = new AnimationMixer(gltf.scene);
      this.action = this.mixer.clipAction(clip);
      this.action.clampWhenFinished = true;
      this.applyLoop();
      this.action.play();
    }
    this.paused = false;
  }

  /** Back to the static mesh. */
  stopAnimation(): void {
    this.mixer?.stopAllAction();
    this.mixer = null;
    this.action = null;
    if (this.animated) this.pivot.remove(this.animated);
    this.animated = null;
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
    this.mixer?.stopAllAction();
    this.observer.disconnect();
    this.controls.dispose();
    this.axes?.dispose();
    this.grid?.dispose();
    this.geometry.dispose();
    this.material.dispose();
    this.renderer.dispose();
    this.renderer.domElement.remove();
  }
}
