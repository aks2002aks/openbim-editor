/**
 * The 3D view. The Rust core turns the project into triangles; this draws
 * them, lights them, and handles the camera, picking and visual styles.
 */

import { isDark, onTheme } from './theme';
import * as THREE from 'three';
import { carried, type Carry, type Filed, type FiledPart } from './filed';
import type { RayScene } from './raytrace';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { Assembly, pictureAt, type Piece } from './assembly';
import { edgesOf, isClosed, type DrawnRun, type SceneItem } from './core';
import { Selection, Store } from './model';
import { sceneCategory, ViewSettings } from './visibility';

/** The 3D view's camera: perspective, or a flat view from above or from one side. */
export type ViewName = '3d' | 'walk' | 'top' | 'south' | 'north' | 'east' | 'west' | `section:${string}`;
export type VisualStyle = 'shaded' | 'realistic' | 'edges' | 'hidden' | 'wireframe';

/** Where each flat view looks from (plan north is -z), and which way is up in it. */
const VIEW_FROM: Record<string, { from: [number, number, number]; up: [number, number, number] }> = {
  top: { from: [0, 1, 0], up: [0, 0, -1] },
  south: { from: [0, 0, 1], up: [0, 1, 0] },
  north: { from: [0, 0, -1], up: [0, 1, 0] },
  east: { from: [1, 0, 0], up: [0, 1, 0] },
  west: { from: [-1, 0, 0], up: [0, 1, 0] },
};

export class View3D {
  private renderer: THREE.WebGLRenderer;
  private scene = new THREE.Scene();
  private camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000);
  private controls: OrbitControls;
  private group = new THREE.Group();
  private wallMaterial = new THREE.MeshStandardMaterial({ color: 0xd9d4cb, roughness: 0.9 });
  /** One drawing material per colour and transparency a project material uses. */
  private shades = new Map<string, THREE.Material>();
  private shade(m: { color: number; transparency: number; roughness?: number; metalness?: number; texture?: string; flat?: boolean }): THREE.Material {
    // A material with a picture of its surface is known by its id and the picture, so that a new picture makes a new shade.
    const picture = m.texture ? this.store.project.materials.find((x) => x.id === m.texture)?.texture : undefined;
    const key = `${m.color}:${m.transparency}:${m.roughness ?? ''}:${m.metalness ?? ''}:${m.flat ?? ''}:${picture ? `${m.texture}:${picture.length}:${picture.slice(-24)}` : ''}`;
    let made = this.shades.get(key);
    if (!made) {
      // A file's glass has the colour the file gives it in any light.
      if (m.flat) made = new THREE.MeshBasicMaterial({ color: m.color, transparent: true, opacity: 1 - m.transparency / 100, side: THREE.DoubleSide, depthWrite: false });
      else made = new THREE.MeshStandardMaterial({
        color: m.color,
        roughness: m.roughness ?? 0.9,
        metalness: m.metalness ?? 0,
        transparent: m.transparency > 0,
        opacity: 1 - Math.min(m.transparency, 95) / 100,
        side: THREE.DoubleSide,
        // Faces stand back a hair from the edge lines drawn on them.
        polygonOffset: true,
        polygonOffsetFactor: 1,
        polygonOffsetUnits: 1,
      });
      if (picture) {
        // Laid a metre of picture to a metre of surface, repeating.
        const map = new THREE.TextureLoader().load(picture, () => (this.dirty = true));
        map.wrapS = map.wrapT = THREE.RepeatWrapping;
        map.colorSpace = THREE.SRGBColorSpace;
        (made as THREE.MeshStandardMaterial).map = map;
        (made as THREE.MeshStandardMaterial).color.setHex(0xffffff);
      }
      this.shades.set(key, made);
    }
    return made;
  }
  private ortho = new THREE.OrthographicCamera(-10, 10, 10, -10, -2000, 2000);
  /** The camera in use: `camera` for 3D, `ortho` for the flat views. */
  private active: THREE.Camera = this.camera;
  /** Half the height the flat camera shows at zoom 1, in metres. */
  private orthoHalf = 10;
  viewName: ViewName = '3d';
  /** What fills the faces a section cuts through: kept apart from the model, so that it is never picked or styled. */
  private caps = new THREE.Group();
  /** Counts the times the model was rebuilt, so that what is worked out from it can be kept until the next. */
  private built = 0;
  private flatBoxesKey = '';
  private flatBoxesKept = new Map<string, [number, number, number, number]>();
  private flatPointsKey = '';
  private flatPointsKept: [number, number][] = [];

  /**
   * The model's corners as they lie in the plane of the elevation or section shown: across the view, and
   * height. In a section, only what is beyond the cut, and where the cut passes through an edge.
   */
  /**
   * Each shown element's outline on the flat view: its least and greatest places across and up, by its id.
   * Annotation tied to an element is kept on it with these. Empty when the view is not an elevation or section.
   */
  flatBoxes(whileDrawing = false): Map<string, [number, number, number, number]> {
    const out = new Map<string, [number, number, number, number]>();
    // While a picture of an elevation is being made for a sheet, the flat camera is on that view whatever the window shows.
    if (!whileDrawing && ['3d', 'walk', 'top'].includes(this.viewName)) return out;
    this.ortho.updateMatrixWorld();
    const right = new THREE.Vector3().setFromMatrixColumn(this.ortho.matrixWorld, 0);
    const key = `${this.built}|${right.x}|${right.z}`;
    if (key === this.flatBoxesKey) return this.flatBoxesKept;
    this.flatBoxesKey = key;
    if (this.assembled) return (this.flatBoxesKept = this.assembly.boxes(right.x, right.z));
    this.flatBoxesKept = out;
    this.eachPiece(({ id, positions: p }) => {
      if (!id) return;
      const box = out.get(id) ?? [Infinity, Infinity, -Infinity, -Infinity];
      for (let i = 0; i + 2 < p.length; i += 3) {
        const u = p[i] * right.x + p[i + 2] * right.z;
        box[0] = Math.min(box[0], u);
        box[1] = Math.min(box[1], p[i + 1]);
        box[2] = Math.max(box[2], u);
        box[3] = Math.max(box[3], p[i + 1]);
      }
      out.set(id, box);
    });
    return out;
  }

  flatPoints(): [number, number][] {
    if (['3d', 'walk', 'top'].includes(this.viewName)) return [];
    const s = this.sectionLine();
    const key = `${this.built}|${this.viewName}|${s ? [s.ax, s.ay, s.bx, s.by].join() : ''}`;
    if (key === this.flatPointsKey) return this.flatPointsKept;
    this.ortho.updateMatrixWorld();
    const right = new THREE.Vector3().setFromMatrixColumn(this.ortho.matrixWorld, 0);
    const plane = s ? this.cutPlane(s) : null;
    const seen = new Set<number>();
    const out: [number, number][] = [];
    const add = (x: number, y: number, z: number) => {
      const [u, v] = [Math.round((x * right.x + z * right.z) * 1000), Math.round(y * 1000)];
      // Both in one number: up to 67 km either way, to the millimetre.
      const k = (u + 67108864) * 134217728 + (v + 67108864);
      if (!seen.has(k)) {
        seen.add(k);
        out.push([u / 1000, v / 1000]);
      }
    };
    this.eachPiece(({ positions: p }) => {
      const side = (i: number) => (plane ? plane.normal.x * p[i] + plane.normal.y * p[i + 1] + plane.normal.z * p[i + 2] + plane.constant : 1);
      for (let t = 0; t + 8 < p.length; t += 9) {
        for (let k = 0; k < 3; k++) {
          const [i, j] = [t + k * 3, t + ((k + 1) % 3) * 3];
          const [di, dj] = [side(i), side(j)];
          if (di >= -1e-6) add(p[i], p[i + 1], p[i + 2]);
          // Where the cut passes through this edge.
          if ((di < -1e-6 && dj > 1e-6) || (di > 1e-6 && dj < -1e-6)) {
            const f = di / (di - dj);
            add(p[i] + (p[j] - p[i]) * f, p[i + 1] + (p[j + 1] - p[i + 1]) * f, p[i + 2] + (p[j + 2] - p[i + 2]) * f);
          }
        }
      }
      // Of a very large model's furniture only the corners of the boxes round it are caught on.
    }, this.assembled && this.assembly.triangles > 1.5e6);
    this.flatPointsKey = key;
    this.flatPointsKept = out;
    return out;
  }

  /** The plane a section cuts on: what is kept lies on the side its normal points to. */
  private cutPlane(s: { ax: number; ay: number; bx: number; by: number }): THREE.Plane {
    const len = Math.hypot(s.bx - s.ax, s.by - s.ay) || 1;
    const normal = new THREE.Vector3((s.by - s.ay) / len, 0, -(s.bx - s.ax) / len);
    return new THREE.Plane(normal, -normal.dot(new THREE.Vector3(s.ax, 0, s.ay)));
  }

  /**
   * Fill the faces a section cuts through. Every solid is drawn twice into the stencil, back faces counting up
   * and front faces down, which leaves a count wherever the cut passes through its inside; a sheet on the
   * cut is then painted only there.
   */
  private fillCut(plane: THREE.Plane | null): void {
    for (const child of [...this.caps.children]) {
      this.caps.remove(child);
      if (child.userData.own) {
        (child as THREE.Mesh).geometry.dispose();
        ((child as THREE.Mesh).material as THREE.Material).dispose();
      }
    }
    if (!plane) return;
    if (this.assembled && this.assembly.closed > 600) {
      for (const material of [this.stencilBack, this.stencilFront])
        for (const solid of this.assembly.solids(material)) {
          solid.renderOrder = 1;
          this.caps.add(solid);
        }
    }
    const solids: THREE.Mesh[] = [];
    if (this.assembled && this.assembly.closed <= 600) {
      this.assembly.each(({ positions, material, closed }) => {
        if (!closed) return;
        const mesh = new THREE.Mesh(new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(positions, 3)));
        mesh.userData.colour = (material as THREE.MeshStandardMaterial).color?.getHex?.();
        solids.push(mesh);
      });
    }
    this.group.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      // Only a closed solid has an inside to fill; an open surface, such as a pitched roof, has none.
      if (mesh.isMesh && mesh.userData.closed) solids.push(mesh);
    });
    // Each solid is counted and filled by itself, in a darker shade of its own material, so that a wall, a
    // floor and a column read apart where they are cut. A very large model is filled in one shade instead.
    const each = solids.length <= 600 && !(this.assembled && this.assembly.closed > 600);
    const sheetOn = (order: number, colour: number) => {
      const material = this.capMaterial.clone();
      material.color.setHex(colour).multiplyScalar(0.55);
      const sheet = new THREE.Mesh(new THREE.PlaneGeometry(4000, 4000), material);
      sheet.userData.own = true;
      // Just beyond the cut, so that the cut does not take the sheet with it.
      sheet.position.copy(plane.normal).multiplyScalar(-plane.constant + 0.002);
      sheet.lookAt(sheet.position.clone().add(plane.normal));
      sheet.renderOrder = order;
      sheet.onAfterRender = (renderer) => renderer.clearStencil();
      this.caps.add(sheet);
    };
    solids.forEach((mesh, i) => {
      const back = new THREE.Mesh(mesh.geometry, this.stencilBack);
      const front = new THREE.Mesh(mesh.geometry, this.stencilFront);
      back.renderOrder = front.renderOrder = each ? 1 + i * 2 : 1;
      this.caps.add(back, front);
      if (each) sheetOn(2 + i * 2, (mesh.userData.colour as number | undefined) ?? 0x6b7480);
    });
    if (!each) sheetOn(2, 0x6b7480);
  }

  private stencilBack = stencilMaterial(THREE.BackSide, THREE.IncrementWrapStencilOp);
  private stencilFront = stencilMaterial(THREE.FrontSide, THREE.DecrementWrapStencilOp);
  private capMaterial = new THREE.MeshBasicMaterial({
    color: 0x3a4250,
    side: THREE.DoubleSide,
    stencilWrite: true,
    stencilRef: 0,
    stencilFunc: THREE.NotEqualStencilFunc,
    stencilFail: THREE.ReplaceStencilOp,
    stencilZFail: THREE.ReplaceStencilOp,
    stencilZPass: THREE.ReplaceStencilOp,
  });
  /** Called after each frame is drawn, for what is laid over it. */
  onFrame: (() => void) | null = null;
  /** Draws what lies over a picture of a view made for a sheet. */
  overlay: ((ctx: CanvasRenderingContext2D, w: number, h: number, name: ViewName, map: { toScreen(u: number, v: number): [number, number]; fromScreen(x: number, y: number): [number, number] }) => void) | null = null;

  /**
   * How the plane of an elevation or a section lands on a canvas `w` by `h`: across the view in metres, and
   * height. Null in the 3D, walk and top views, which have no such plane.
   */
  flatMap(w: number, h: number): { toScreen(u: number, v: number): [number, number]; fromScreen(x: number, y: number): [number, number] } | null {
    if (['3d', 'walk', 'top'].includes(this.viewName)) return null;
    const camera = this.ortho;
    camera.updateMatrixWorld();
    const right = new THREE.Vector3().setFromMatrixColumn(camera.matrixWorld, 0);
    return {
      toScreen: (u, v) => {
        const p = right.clone().multiplyScalar(u).setY(v).project(camera);
        return [((p.x + 1) / 2) * w, ((1 - p.y) / 2) * h];
      },
      fromScreen: (x, y) => {
        const p = new THREE.Vector3((x / w) * 2 - 1, 1 - (y / h) * 2, 0).unproject(camera);
        return [p.dot(new THREE.Vector3(right.x, 0, right.z)), p.y];
      },
    };
  }
  style: VisualStyle = 'edges';
  /** The imported file's own shapes, for what is still as the file has it. */
  private filed: Filed | null = null;
  /** One piece of the selected element, picked out: lit, or shown alone. */
  private piece: { index: number; alone: boolean } | null = null;
  private cameraBefore: number[] | null = null;
  /** Called when a piece of the selected element is clicked in the view. */
  onPiece: ((index: number) => void) | null = null;

  /** Light one piece of the file, or show it alone and close up; null shows everything again. */
  showPiece(index: number | null, alone = false): void {
    const was = this.piece;
    if (was?.index === index && was?.alone === alone) return;
    this.piece = index === null ? null : { index, alone };
    this.dirty = true;
    if (alone) {
      this.cameraBefore ??= this.cameraState();
      this.fit();
    } else if (was?.alone && this.cameraBefore) {
      this.camera.near = 0.1;
      this.camera.updateProjectionMatrix();
      this.applyCamera(this.cameraBefore);
      this.cameraBefore = null;
    }
  }
  get filedShapes(): Filed | null {
    return this.filed;
  }

  private grid = new THREE.GridHelper(60, 60, 0xaab3bf, 0xd5dae1);
  private daylight = new THREE.HemisphereLight(0xffffff, 0xd3d6da, 2.75);

  /** Draw what nobody changed the way the imported file does; null goes back to the project alone. */
  setFiled(filed: Filed | null): void {
    this.filed?.dispose();
    this.filed = filed;
    this.floor = null; // another model starts whole
    this.piece = this.cameraBefore = null;
    this.grid.visible = !filed;
    this.dirty = true;
  }

  /** Even light that keeps white walls white; with the sun out, less of it, so that shadows show. */
  private setLight(): void {
    const sunny = this.shadows || this.style === 'realistic';
    this.daylight.intensity = sunny ? 1.6 : 2.75;
    this.sun.intensity = sunny ? 1.5 : 0.7;
  }
  private edgeMaterial = new THREE.LineBasicMaterial({ color: 0x1d2530 });
  private edgeLitMaterial = new THREE.LineBasicMaterial({ color: 0x0f6fde });
  private paperMaterial = new THREE.MeshBasicMaterial({
    color: 0xffffff,
    side: THREE.DoubleSide,
    polygonOffset: true,
    polygonOffsetFactor: 1,
    polygonOffsetUnits: 1,
  });
  private wireMaterial = new THREE.MeshBasicMaterial({ color: 0x33404d, wireframe: true });
  private wireLitMaterial = new THREE.MeshBasicMaterial({ color: 0x0f6fde, wireframe: true });
  private fadedMaterial = new THREE.MeshStandardMaterial({
    color: 0xd9d4cb,
    roughness: 0.9,
    transparent: true,
    opacity: 0.35,
  });
  private selectedMaterial = new THREE.MeshStandardMaterial({
    color: 0x12a5f4,
    roughness: 0.7,
    side: THREE.DoubleSide,
  });
  private massMaterial = new THREE.MeshStandardMaterial({ color: 0x9db4d6, roughness: 0.9, transparent: true, opacity: 0.45, depthWrite: false });
  private rebarMaterial = new THREE.MeshStandardMaterial({ color: 0xb5532a, roughness: 0.6, metalness: 0.3 });
  private topoMaterial = new THREE.MeshStandardMaterial({ color: 0x7d9b62, roughness: 1 });
  /** A subregion of the ground: a road, a drive or paving. */
  private roadMaterial = new THREE.MeshStandardMaterial({ color: 0x6b7078, roughness: 0.95 });
  private floorMaterial = new THREE.MeshStandardMaterial({ color: 0x8d949e, roughness: 0.95 });
  private ceilingMaterial = new THREE.MeshStandardMaterial({ color: 0xe9e6df, roughness: 1 });
  private structureMaterial = new THREE.MeshStandardMaterial({ color: 0xb9bdc4, roughness: 0.85 });
  private sun = new THREE.DirectionalLight(0xffffff, 1.5);
  /** Catches the model's shadow; invisible but for the shadow on it. */
  private ground = new THREE.Mesh(new THREE.PlaneGeometry(1, 1), new THREE.ShadowMaterial({ opacity: 0.28 }));
  private shadows = false;
  /** The shape of the picture being taken for a sheet, while one is. */
  private aspect: number | null = null;
  private box: THREE.Box3 | null = null;
  private mullionMaterial = new THREE.MeshStandardMaterial({ color: 0x4d5560, roughness: 0.5, metalness: 0.4 });
  /** Ducts and pipes. */
  private serviceMaterial = new THREE.MeshStandardMaterial({ color: 0x6f9cc4, roughness: 0.6, metalness: 0.2 });
  /** A void: space to keep clear, shown as a red ghost. */
  private voidMaterial = new THREE.MeshStandardMaterial({ color: 0xd04a3c, transparent: true, opacity: 0.28, depthWrite: false, side: THREE.DoubleSide });
  private roofMaterial = new THREE.MeshStandardMaterial({
    color: 0xa65a44,
    roughness: 0.85,
    side: THREE.DoubleSide,
  });
  private doorMaterial = new THREE.MeshStandardMaterial({ color: 0x9a6b3f, roughness: 0.8 });
  private glassMaterial = new THREE.MeshStandardMaterial({
    color: 0x8fc7ea,
    roughness: 0.15,
    transparent: true,
    opacity: 0.45,
  });
  private dirty = true;
  /** While true, the model is built without selection or level fading. */
  private exporting = false;
  /** An opened Revit model, shown for reference: not part of the project, not selectable. */
  private reference: THREE.Object3D | null = null;

  constructor(
    private canvas: HTMLCanvasElement,
    private store: Store,
    private view: ViewSettings,
  ) {
    view.subscribe(() => (this.dirty = true));
    try {
      this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true, stencil: true });
    } catch (err) {
      // Without 3D graphics the editor cannot start. Browsers switch them off for a few minutes after the graphics chip had trouble.
      const note = document.createElement('div');
      note.setAttribute('role', 'alert');
      note.style.cssText = 'position:fixed;inset:0;z-index:99;display:grid;place-content:center;justify-items:center;gap:12px;padding:24px;text-align:center;background:var(--bg,#fff);color:var(--text,#1d2530);font:16px system-ui';
      const words = document.createElement('p');
      words.textContent = 'This browser has 3D graphics switched off right now, so the editor cannot open. Your projects are safe on the server. Wait two minutes and try again, or restart the browser.';
      words.style.maxWidth = '48ch';
      const again = document.createElement('button');
      again.textContent = 'Try again';
      again.addEventListener('click', () => location.reload());
      note.append(words, again);
      document.body.append(note);
      throw err;
    }
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.scene.background = backdrop();
    onTheme(() => this.wearTheme());
    this.wearTheme();
    this.camera.position.set(12, 10, 14);
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enableDamping = true;
    this.controls.target.set(0, 1.5, 0);
    this.scene.add(this.daylight);
    this.setLight();
    this.sun.position.set(20, 40, 15);
    this.sun.shadow.mapSize.set(2048, 2048);
    this.sun.shadow.bias = -0.0005;
    this.ground.rotation.x = -Math.PI / 2;
    this.ground.position.y = -0.002;
    this.ground.receiveShadow = true;
    this.ground.visible = false;
    this.scene.add(this.sun, this.sun.target, this.ground);
    this.grid.position.y = -0.001;
    this.scene.add(this.grid, this.group, this.assembly.group, this.caps, this.modelText);

    let down: [number, number] | null = null;
    canvas.addEventListener('pointerdown', (e) => (down = [e.clientX, e.clientY]));
    canvas.addEventListener('pointerup', (e) => {
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 4) this.pick(e);
      down = null;
    });
    store.subscribe(() => (this.dirty = true));
    const tick = () => {
      requestAnimationFrame(tick);
      const now = performance.now();
      if (this.resize()) this.wake();
      // A large model takes a while to build. While changes pour in it is built again only now and then, so that the
      // page keeps answering; and not while the plan is being moved.
      if (this.dirty && !(store.isDragging && this.cost > 60) && now - this.builtAt > Math.min(this.cost * 3, 4000)) {
        this.rebuild();
        this.builtAt = performance.now();
        this.cost = this.builtAt - now;
        this.wake();
      }
      this.controls.update();
      this.active.updateMatrixWorld();
      const seat = [...this.active.matrixWorld.elements, ...this.active.projectionMatrix.elements].join();
      // Nothing moved and nothing changed: the picture on screen is still right. A look once a second catches the rest.
      if (seat === this.seat && now > this.awake && now - this.drawn < 1000) return;
      this.seat = seat;
      this.drawn = now;
      this.render();
      this.onFrame?.();
    };
    // Whatever is pressed, chosen or typed may change what is shown. Moving about the plan does not.
    for (const type of ['pointerdown', 'pointerup', 'click', 'input', 'change', 'keydown', 'wheel'] as const)
      window.addEventListener(type, (e) => (e.target as Element | null)?.id !== 'plan' && this.wake(), { capture: true, passive: true });
    store.subscribe(() => this.wake());
    tick();
  }

  /** Until when every frame is drawn, when the last was, and from where it was seen. */
  private awake = 0;
  private drawn = 0;
  private seat = '';
  /** When the model was last built, and how long that took. */
  private builtAt = -1e9;
  private cost = 0;
  /** Draw for a moment: something may have changed. */
  private wake(): void {
    this.awake = performance.now() + 600;
  }

  /** Whether the size changed. */
  private resize(): boolean {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (!w || !h) return false;
    const size = this.renderer.getSize(new THREE.Vector2());
    if (size.x === w && size.y === h) return false;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.frameOrtho();
    return true;
  }

  /** The floor shown by itself, by its key in floors(); null shows the whole building. */
  floor: string | null = null;
  /** The storeys a linked file has, for a project with no floors of its own. */
  private linkedLevels: { name: string; elevation: number }[] = [];
  /** The heights the model is cut to while one floor is shown and something in it runs past that floor. */
  private band: [number, number] | null = null;

  /**
   * The floors of what is shown, from the lowest up. Levels with nothing on them are left out, and levels less
   * than a storey apart (a landing, the top of a slab) count as one floor, named after the one with the most on it.
   */
  floors(): { key: string; name: string; low: number; high: number; ids: Set<string> }[] {
    const p = this.store.project;
    const on = new Map<string, number>();
    for (const list of [p.walls, p.slabs, p.columns, p.stairs, p.railings, p.ramps, p.components, p.members, p.footings, p.extrusions])
      for (const { levelId } of list as { levelId: string }[]) on.set(levelId, (on.get(levelId) ?? 0) + 1);
    const own = p.levels.filter((l) => on.has(l.id)).map((l) => ({ id: l.id, name: l.name, elevation: l.elevation, count: on.get(l.id)! }));
    const linked = this.reference ? this.linkedLevels.map((l, i) => ({ id: `linked:${i}`, name: l.name, elevation: l.elevation, count: 1 })) : [];
    const levels = (own.length > 1 || !linked.length ? own : linked).sort((a, b) => a.elevation - b.elevation);
    const groups: (typeof levels)[] = [];
    for (const level of levels) {
      const last = groups[groups.length - 1];
      if (last && level.elevation - last[0].elevation < 1.5) last.push(level);
      else groups.push([level]);
    }
    return groups.map((g, i) => ({
      key: g[0].id,
      name: g.reduce((a, b) => (b.count > a.count ? b : a)).name,
      low: i ? g[0].elevation : -Infinity,
      high: groups[i + 1]?.[0].elevation ?? Infinity,
      ids: new Set(g.map((l) => l.id)),
    }));
  }

  /** Show one floor by itself, or with null the whole building, and frame it. */
  setFloor(key: string | null): void {
    this.floor = key;
    this.dirty = true;
    this.fit();
  }

  /** Whether something standing from `y0` to `y1` is seen on a floor, going by its height alone. */
  private standsOn(floor: { low: number; high: number }, y0: number, y1: number): boolean {
    // A slab or a ceiling goes by its top: the floor above is not a lid on this one.
    if (y1 - y0 < 0.6) return y1 >= floor.low - 0.05 && y1 < floor.high - 0.05;
    const middle = (y0 + y1) / 2;
    return (middle >= floor.low && middle < floor.high) || Math.min(y1, floor.high) - Math.max(y0, floor.low) >= (floor.high - floor.low) / 2;
  }

  /** The box round the linked model, only as high as the floor being shown. */
  private referenceBox(): THREE.Box3 {
    const box = new THREE.Box3();
    if (!this.reference) return box;
    box.setFromObject(this.reference);
    if (this.band) [box.min.y, box.max.y] = [Math.max(box.min.y, this.band[0]), Math.min(box.max.y, this.band[1])];
    return box.max.y > box.min.y ? box : new THREE.Box3();
  }

  /** Draw the model again from the core's triangles. */
  /** What is slow to work out about each element's shape, kept for as long as the shape stays as it is. */
  private shapes = new Map<string, Shape>();
  /** The model put together from the core's drawing; a file's own shapes and a glTF export go piece by piece instead. */
  private assembly = new Assembly();
  private get assembled(): boolean {
    return !this.filed && !this.whole;
  }
  /** True while the model is built for a glTF file, which needs every piece by itself. */
  private whole = false;

  /** What an element is drawn in, apart from a file's own shapes. */
  private materialFor(item: SceneItem, status: string | undefined, reinforced: Set<string>, lit: boolean): THREE.Material {
    if (lit) return this.selectedMaterial;
    if (status === 'demolished') return this.voidMaterial;
    if (status === 'existing' || (item.role !== 'rebar' && reinforced.has(item.id))) return this.fadedMaterial;
    const own = this.exporting ? undefined : this.view.colourOf(item.id);
    if (own) return this.shade({ color: parseInt(own.slice(1), 16), transparency: 0 });
    if (item.color !== undefined) return this.shade({ color: item.color, transparency: item.transparency ?? 0, roughness: item.roughness, metalness: item.metalness, texture: item.material });
    return this.roles[item.role];
  }

  /** Whether an element with this lowest and highest point shows while one floor is looked at. */
  private onFloor(floor: ReturnType<View3D['floors']>[number], walled: boolean, item: { role: string }, levelId: string, y0: number, y1: number): boolean {
    const own = floor.ids.has(levelId);
    if (own && (item.role === 'ceiling' || (item.role === 'roof' && walled))) return false;
    // What is on another level shows only where it runs through this floor, such as a wall two storeys high.
    return own || (levelId ? y1 - y0 >= 0.6 && Math.min(y1, floor.high) - Math.max(y0, floor.low) >= Math.min(floor.high - floor.low, y1 - y0) / 2 && (y0 < floor.low - 1.2 || y1 > floor.high + 1.2) : this.standsOn(floor, y0, y1));
  }

  /** Draw the model again: each different component once with all its copies, the rest joined by material. */
  private rebuildAssembled(): void {
    this.dirty = false;
    this.group.traverse((obj) => !obj.userData.filed && (obj as THREE.Mesh).geometry?.dispose());
    this.group.clear();
    this.shapes.clear();
    const drawing = this.store.drawing();
    const floors = this.exporting || this.floor === null ? [] : this.floors();
    const floor = floors.find((f) => f.key === this.floor) ?? null;
    if (!floor && !this.exporting) this.floor = null;
    const walled = !!floor && this.store.project.walls.some((w) => floor.ids.has(w.levelId));
    const statuses = !this.exporting && this.view.phase ? this.view.shownStatuses(this.store.phaseStatuses(this.view.phase)) : {};
    const reinforced = new Set(!this.exporting && this.view.rebar ? drawing.items.filter((i) => i.role === 'rebar').map((i) => i.id) : []);
    let past = false;
    /** An element's lowest and highest point: of an item by its place in the list, of a copy by its shape's middle. */
    const heights = new Map<string, [number, number]>();
    if (floor) {
      drawing.items.forEach((run, n) => heights.set(run.key + run.id, [drawing.bounds[n * 6 + 1], drawing.bounds[n * 6 + 4]]));
      drawing.copies.forEach(({ id, shape }, n) => {
        const { full } = drawing.shapes[shape];
        let [y0, y1] = [Infinity, -Infinity];
        for (const run of full) for (let v = run.start; v < run.start + run.count; v++) [y0, y1] = [Math.min(y0, drawing.positions[v * 3 + 1]), Math.max(y1, drawing.positions[v * 3 + 1])];
        heights.set(id, [y0 + drawing.places[n * 4 + 1], y1 + drawing.places[n * 4 + 1]]);
      });
    }
    const { view3dHidden } = this.view;
    const project = this.store.project;
    const dress = (run: DrawnRun, id: string, levelId: string): THREE.Material | null => {
      const status = statuses[id];
      if (run.role === 'rebar' && (!this.view.rebar || this.exporting)) return null;
      if (!this.exporting && (view3dHidden.has(sceneCategory(run)) || this.view.isHidden(id) || status === 'hidden' || this.view.inOtherOption(project, id))) return null;
      if (floor) {
        const [y0, y1] = heights.get(id) ?? heights.get(run.key + id)!;
        if (!this.onFloor(floor, walled, run, levelId, y0, y1)) return null;
        past ||= y0 < floor.low - 1.2 || y1 > floor.high + 1.2;
      }
      const lit = !this.exporting && this.store.isSelected(id);
      return this.materialFor(run.id === id ? run : { ...run, id }, status, reinforced, lit);
    };
    const lined = this.style !== 'shaded' && this.style !== 'realistic' && this.style !== 'wireframe';
    this.assembly.build(drawing, dress, {
      edges: lined ? this.edgeMaterial : null,
      litEdges: lined ? this.edgeLitMaterial : null,
      lit: (material) => material === this.selectedMaterial,
      // Panes joined into one shape are not sorted by distance, so none may hide the one behind it.
      shown: (material) => {
        if (material.transparent) material.depthWrite = false;
        return this.style === 'wireframe' ? (material === this.selectedMaterial ? this.wireLitMaterial : this.wireMaterial) : this.style === 'hidden' && material !== this.selectedMaterial ? this.paperMaterial : material;
      },
    });
    // A rule that dashes or thickens an element's lines draws its edges so in 3D too.
    if (!this.exporting && this.view.filterLines.size) {
      this.assembly.each(({ id, positions }) => {
        const ruled = this.view.filterLines.get(id);
        if (!ruled) return;
        const edges = new THREE.LineSegments(new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(edgesOf(positions), 3)), ruled === 'dashed' ? this.ruleDashed : this.ruleHeavy);
        if (ruled === 'dashed') edges.computeLineDistances();
        edges.userData.rule = true;
        this.group.add(edges);
      });
    }
    this.band = floor && (past || this.reference) ? [floor.low - 0.4, floor.high - (this.reference ? 0.5 : 0.02)] : null;
    this.built += 1;
    this.seat = '';
    if (!this.exporting) this.layModelText();
    this.cut();
  }

  /** Goes through every visible piece of the model, however it is drawn. */
  private eachPiece(visit: (piece: Piece) => void, boxed = false): void {
    if (this.assembled) return this.assembly.each(visit, boxed);
    this.group.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (!mesh.isMesh || !mesh.visible || mesh.userData.rule) return;
      const { sel, levelId, closed } = mesh.userData as { sel?: { kind: string; id: string }; levelId?: string; closed?: boolean };
      visit({ kind: sel?.kind ?? '', id: sel?.id ?? '', levelId: levelId ?? '', closed: !!closed, material: mesh.material as THREE.Material, positions: mesh.geometry.getAttribute('position').array as Float32Array });
    });
  }

  /** Draws one picture. */
  private render(): void {
    if (this.assembled) {
      this.active.updateMatrixWorld();
      this.assembly.see(this.active, this.renderer.getDrawingBufferSize(new THREE.Vector2()).y, this.renderer.shadowMap.enabled);
    }
    this.renderer.render(this.scene, this.active);
  }

  /** What each kind of thing is shaded as when it has no material of its own. */
  private get roles(): Record<string, THREE.Material> {
    return {
      wall: this.wallMaterial,
      door: this.doorMaterial,
      glass: this.glassMaterial,
      floor: this.floorMaterial,
      topo: this.topoMaterial,
      road: this.roadMaterial,
      rebar: this.rebarMaterial,
      roof: this.roofMaterial,
      ceiling: this.ceilingMaterial,
      structure: this.structureMaterial,
      mullion: this.mullionMaterial,
      service: this.serviceMaterial,
      void: this.voidMaterial,
      mass: this.massMaterial,
    };
  }

  private rebuild(): void {
    if (this.assembled) return this.rebuildAssembled();
    this.assembly.clear();
    const had = this.shapes;
    this.shapes = new Map();
    const seen = new Map<string, number>();
    /** The shape of a run of triangles, the one from last time where nothing moved. */
    const shapeOf = (id: string, run: Float32Array): Shape => {
      const nth = seen.get(id) ?? 0;
      seen.set(id, nth + 1);
      const key = `${id} ${nth}`;
      const old = had.get(key);
      const same = !!old && old.run.length === run.length && old.run.every((v, i) => v === run[i]);
      const shape: Shape = same ? old : { run, normals: null, edges: null, closed: null };
      this.shapes.set(key, shape);
      return shape;
    };
    this.dirty = false;
    this.group.traverse((obj) => !obj.userData.filed && (obj as THREE.Mesh).geometry?.dispose());
    this.group.clear();
    const { positions, items } = this.store.scene();
    const kept = this.filed?.kept({ positions, items }, this.store.project) ?? new Map<string, Carry>();
    const piece = this.exporting ? null : this.piece;
    const floors = this.exporting || this.floor === null ? [] : this.floors();
    const floor = floors.find((f) => f.key === this.floor) ?? null;
    if (!floor && !this.exporting) this.floor = null;
    // From above, a floor's own ceilings and the roof over its walls would hide its rooms.
    const walled = !!floor && this.store.project.walls.some((w) => floor.ids.has(w.levelId));
    let past = false;
    const { roles } = this;
    // The view's categories, hidden elements and phase apply on screen, never to an export.
    const statuses = !this.exporting && this.view.phase ? this.view.shownStatuses(this.store.phaseStatuses(this.view.phase)) : {};
    const reinforced = new Set(!this.exporting && this.view.rebar ? items.filter((i) => i.role === 'rebar').map((i) => i.id) : []);
    // What is as the file has it comes with the file's shapes; the rest, and everything without a file, from the core.
    const first = new Map(items.map((i) => [i.id, i] as const).reverse());
    const drawn: { item: (typeof items)[number]; part?: FiledPart; at?: Carry; index?: number }[] = piece?.alone ? [] : items.filter((i) => !kept.has(i.id)).map((item) => ({ item }));
    for (const [index, part] of (this.filed?.parts ?? []).entries()) {
      const at = part.owner ? kept.get(part.owner) : ([0, 0, 0] as Carry);
      if (!at || (piece?.alone && piece.index !== index)) continue;
      const own = part.owner ? first.get(part.owner)! : ({ kind: part.kind, id: '', levelId: '', role: 'structure', start: 0, count: 0 } as unknown as (typeof items)[number]);
      drawn.push({ item: { ...own, color: part.color, transparency: Math.min(part.clear, 78), roughness: undefined, metalness: undefined, material: undefined }, part, at, index });
    }
    for (const { item, part, at, index } of drawn) {
      const status = statuses[item.id];
      if (!this.exporting && (this.view.view3dHidden.has(sceneCategory(item)) || this.view.isHidden(item.id) || this.view.inOtherOption(this.store.project, item.id) || status === 'hidden')) continue;
      if (floor && !piece?.alone) {
        const own = floor.ids.has(item.levelId);
        if (own && (item.role === 'ceiling' || (item.role === 'roof' && walled))) continue;
        const p = part ? carried(part.geometry.getAttribute('position').array as Float32Array, at!) : positions;
        const [from, to] = part ? [0, p.length / 3] : [item.start, item.start + item.count];
        let [y0, y1] = [Infinity, -Infinity];
        for (let v = from; v < to; v++) {
          y0 = Math.min(y0, p[v * 3 + 1]);
          y1 = Math.max(y1, p[v * 3 + 1]);
        }
        // What is on another level shows only where it runs through this floor, such as a wall two storeys high.
        const through = item.levelId ? y1 - y0 >= 0.6 && Math.min(y1, floor.high) - Math.max(y0, floor.low) >= Math.min(floor.high - floor.low, y1 - y0) / 2 && (y0 < floor.low - 1.2 || y1 > floor.high + 1.2) : this.standsOn(floor, y0, y1);
        if (!own && !through) continue;
        past ||= y0 < floor.low - 1.2 || y1 > floor.high + 1.2;
      }
      // Reinforcement shows only when asked for; then the concrete round it is seen through.
      if (item.role === 'rebar' && (!this.view.rebar || this.exporting)) continue;
      // With one piece picked out, only that one is lit; alone, it shows its own colour.
      const lit = !this.exporting && this.store.isSelected(item.id) && (!piece || (!piece.alone && piece.index === index));
      const material = lit
        ? this.selectedMaterial
        : status === 'demolished'
          ? this.voidMaterial
          : status === 'existing'
          ? this.fadedMaterial
          : item.role !== 'rebar' && reinforced.has(item.id)
            ? this.fadedMaterial
          : this.view.colourOf(item.id) && !this.exporting
            ? this.shade({ color: parseInt(this.view.colourOf(item.id)!.slice(1), 16), transparency: 0 })
          : !part && this.filed?.colourFor(item) !== undefined
            ? this.shade({ color: this.filed.colourFor(item)!, transparency: 0 })
          : part && item.color !== undefined && part.clear > 0
            ? this.shade({ color: item.color, transparency: item.transparency ?? 0, flat: true })
          : item.color !== undefined
            ? this.shade({ color: item.color, transparency: item.transparency ?? 0, roughness: item.roughness, metalness: item.metalness, texture: item.material })
            : roles[item.role];
      const filedAt = part?.geometry.getAttribute('position').array as Float32Array | undefined;
      const run = part ? carried(filedAt!, at!) : positions.subarray(item.start * 3, (item.start + item.count) * 3);
      const still = run === filedAt;
      const shape = part ? null : shapeOf(`${item.kind} ${item.id}`, run);
      const geometry = still ? part!.geometry : new THREE.BufferGeometry();
      if (!still) {
        geometry.setAttribute('position', new THREE.BufferAttribute(run, 3));
        if (shape?.normals) geometry.setAttribute('normal', new THREE.BufferAttribute(shape.normals, 3));
        else {
          geometry.computeVertexNormals();
          if (shape) shape.normals = geometry.getAttribute('normal').array as Float32Array;
        }
      }
      if ((material as THREE.MeshStandardMaterial).map) {
        // Where the picture falls on each face: by the metre, across whichever way the face looks.
        geometry.setAttribute('uv', new THREE.BufferAttribute(pictureAt(geometry.getAttribute('position').array, geometry.getAttribute('normal').array), 2));
      }
      const mesh = new THREE.Mesh(geometry, material);
      mesh.castShadow = mesh.receiveShadow = true;
      // What the file has and the project has not is there to be seen, not to be picked.
      if (item.id) mesh.userData.sel = { kind: item.kind, id: item.id };
      mesh.userData.levelId = item.levelId;
      mesh.userData.piece = index;
      if (still && part) {
        mesh.userData.filed = true;
        mesh.userData.edges = part.edges ??= linesOf(part.geometry);
      }
      // A rule that dashes or thickens an element's lines draws its edges so in 3D too.
      const ruled = !this.exporting ? this.view.filterLines.get(item.id) : undefined;
      if (ruled) {
        const edges = new THREE.LineSegments(linesOf(geometry), ruled === 'dashed' ? this.ruleDashed : this.ruleHeavy);
        if (ruled === 'dashed') edges.computeLineDistances();
        edges.userData.rule = true;
        mesh.add(edges);
      }
      mesh.userData.closed = part ? (part.closed ??= isClosed(part.geometry.getAttribute('position').array as Float32Array)) : (shape!.closed ??= isClosed(run));
      mesh.userData.shape = shape;
      // Its colour as shaded, for the fill where a section cuts it.
      mesh.userData.colour = (material as THREE.MeshStandardMaterial).color?.getHex?.();
      this.group.add(mesh);
    }
    this.band = floor && (past || this.reference) ? [floor.low - 0.4, floor.high - (this.reference ? 0.5 : 0.02)] : null;
    if (!this.exporting && this.style !== 'shaded' && this.style !== 'realistic') this.applyStyle();
    this.built += 1;
    if (!this.exporting) this.layModelText();
    this.cut();
  }

  /** Redraw the model in the visual style: edges over shading, white faces with edges, or wires. */
  private applyStyle(): void {
    // An assembled model is built in its style already.
    if (this.assembled) return;
    const meshes: THREE.Mesh[] = [];
    this.group.traverse((obj) => {
      if ((obj as THREE.Mesh).isMesh) meshes.push(obj as THREE.Mesh);
    });
    for (const mesh of meshes) {
      const lit = mesh.material === this.selectedMaterial;
      if (this.style === 'wireframe') {
        mesh.material = lit ? this.wireLitMaterial : this.wireMaterial;
        continue;
      }
      const shape = mesh.userData.shape as Shape | null;
      let own = mesh.userData.edges as THREE.BufferGeometry | undefined;
      if (!own && shape) {
        shape.edges ??= edgesOf(shape.run);
        own = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(shape.edges, 3));
      }
      const lines = new THREE.LineSegments(own ?? linesOf(mesh.geometry), lit ? this.edgeLitMaterial : this.edgeMaterial);
      lines.userData.filed = !!mesh.userData.edges;
      mesh.add(lines);
      if (this.style === 'hidden' && !lit) mesh.material = this.paperMaterial;
    }
  }

  /**
   * A picture of the model from one of its views, for a sheet: hidden-line on white, `wPx` by `hPx`.
   * The window goes back to what it was showing afterwards.
   */
  /**
   * What is on screen now, as a scene for the ray tracer: every shown triangle with its colour, the eye and
   * the corners of the picture, the sun if it is on, and a wide ground under the model for shadows to fall on.
   */
  rayScene(aspect: number): RayScene {
    this.group.updateMatrixWorld(true);
    const parts: { positions: Float32Array; colour: number; alpha: number }[] = [];
    let total = 0;
    const box = new THREE.Box3();
    const p = new THREE.Vector3();
    this.eachPiece(({ positions, material: worn }) => {
      const material = worn as THREE.MeshStandardMaterial;
      if (!material.color) return;
      for (let i = 0; i < positions.length; i += 3) box.expandByPoint(p.fromArray(positions, i));
      parts.push({ positions, colour: material.color.getHex(), alpha: material.transparent ? Math.min(1, material.opacity) : 1 });
      total += positions.length;
    });
    // The ground: a wide plane just under the lowest point.
    if (!box.isEmpty()) {
      const [y, r] = [box.min.y - 0.01, Math.max(40, box.getSize(new THREE.Vector3()).length() * 3)];
      const c = box.getCenter(new THREE.Vector3());
      parts.push({ positions: Float32Array.from([c.x - r, y, c.z - r, c.x + r, y, c.z + r, c.x + r, y, c.z - r, c.x - r, y, c.z - r, c.x - r, y, c.z + r, c.x + r, y, c.z + r]), colour: 0xdfe3ea, alpha: 1 });
      total += 18;
    }
    const triangles = new Float32Array(total);
    const colours = new Float32Array(total / 3);
    const alphas = new Float32Array(total / 9);
    let at = 0;
    for (const part of parts) {
      triangles.set(part.positions, at);
      for (let tri = at / 9; tri < (at + part.positions.length) / 9; tri++) {
        colours.set([((part.colour >> 16) & 255) / 255, ((part.colour >> 8) & 255) / 255, (part.colour & 255) / 255], tri * 3);
        alphas[tri] = part.alpha;
      }
      at += part.positions.length;
    }
    // The picture's corners on a plane in front of the eye, at the shape asked for.
    const camera = this.camera.clone();
    camera.aspect = aspect;
    camera.updateProjectionMatrix();
    camera.updateMatrixWorld(true);
    const corner = (x: number, y: number) => new THREE.Vector3(x, y, 0.5).unproject(camera).toArray() as [number, number, number];
    const toSun = this.sun.position.clone().sub(this.sun.target.position).normalize();
    return { triangles, colours, alphas, eye: camera.position.toArray() as [number, number, number], corners: [corner(-1, 1), corner(1, 1), corner(-1, -1), corner(1, -1)], sun: this.sun.castShadow && toSun.y > 0.02 ? (toSun.toArray() as [number, number, number]) : null };
  }

  /** The backdrop, the ground's grid and the edge lines, for a light or a dark screen. */
  private wearTheme(): void {
    const dark = isDark();
    this.scene.background = backdrop(dark);
    const lines = this.grid.material as THREE.LineBasicMaterial;
    // The grid's two greys are in its corners' colours; on dark they are turned down together.
    lines.color.setHex(dark ? 0x4a5164 : 0xffffff);
    this.edgeMaterial.color.setHex(dark ? 0x0c0f16 : 0x1d2530);
    this.wireMaterial.color.setHex(dark ? 0xaeb7c8 : 0x33404d);
    this.dirty = true;
  }

  snapshot(name: ViewName, wPx: number, hPx: number): string {
    const saved = { name: this.viewName, style: this.style, camera: this.cameraState(), size: this.renderer.getSize(new THREE.Vector2()), background: this.scene.background, box: this.box, floor: this.floor };
    const grid = this.scene.children.find((o) => o instanceof THREE.GridHelper);
    try {
      this.aspect = wPx / hPx;
      this.renderer.setSize(wPx, hPx, false);
      this.camera.aspect = this.aspect;
      this.camera.updateProjectionMatrix();
      this.box = this.floor = null;
      this.scene.background = new THREE.Color(0xffffff);
      if (grid) grid.visible = false;
      this.style = name === '3d' ? 'edges' : 'hidden';
      this.exporting = true; // nothing shown as selected, nothing faded
      this.rebuild();
      this.exporting = false;
      this.applyStyle();
      this.setView(name);
      this.controls.update();
      this.render();
      const map = this.flatMap(wPx, hPx);
      if (!map || !this.overlay) return this.canvas.toDataURL('image/png');
      // The view's annotations go over its picture.
      const sheet = document.createElement('canvas');
      [sheet.width, sheet.height] = [wPx, hPx];
      const ctx = sheet.getContext('2d')!;
      ctx.drawImage(this.canvas, 0, 0, wPx, hPx);
      this.overlay(ctx, wPx, hPx, name, map);
      return sheet.toDataURL('image/png');
    } finally {
      this.exporting = false;
      this.aspect = null;
      if (grid) grid.visible = true;
      this.scene.background = saved.background;
      this.box = saved.box;
      this.floor = saved.floor;
      this.dirty = true;
      this.style = saved.style;
      this.renderer.setSize(saved.size.x, saved.size.y, false);
      this.camera.aspect = saved.size.x / Math.max(saved.size.y, 1);
      this.camera.updateProjectionMatrix();
      this.setView(saved.name);
      if (saved.name === '3d') this.applyCamera(saved.camera);
      this.dirty = true;
    }
  }

  /** Where the 3D camera is and what it looks at, to save and come back to. */
  cameraState(): number[] {
    return [...this.camera.position.toArray(), ...this.controls.target.toArray()];
  }

  private playing = 0;
  /**
   * Move the 3D camera through saved states in turn, gliding from each to the next over `seconds`.
   * Resolves when it arrives at the last, or as false if another path was started meanwhile.
   */
  playPath(states: number[][], seconds = 2.5): Promise<boolean> {
    const run = ++this.playing;
    this.setView('3d');
    return new Promise((resolve) => {
      if (states.length < 2) return resolve(false);
      const started = performance.now();
      const step = () => {
        if (run !== this.playing) return resolve(false);
        const along = Math.min((performance.now() - started) / (seconds * 1000), states.length - 1);
        const i = Math.min(Math.floor(along), states.length - 2);
        // Ease in and out of each stretch.
        const t = along - i;
        const eased = t * t * (3 - 2 * t);
        this.applyCamera(states[i].map((v, k) => v + (states[i + 1][k] - v) * eased));
        if (along >= states.length - 1) return resolve(true);
        requestAnimationFrame(step);
      };
      step();
    });
  }

  /**
   * Record the 3D window while something runs, as a video. Resolves with the video, or null where this
   * browser cannot record a canvas.
   */
  async record(run: () => Promise<unknown>): Promise<Blob | null> {
    const stream = (this.canvas as HTMLCanvasElement & { captureStream?: (fps: number) => MediaStream }).captureStream?.(30);
    if (!stream || typeof MediaRecorder === 'undefined') return null;
    const type = ['video/webm;codecs=vp9', 'video/webm', 'video/mp4'].find((t) => MediaRecorder.isTypeSupported(t));
    if (!type) return null;
    const recorder = new MediaRecorder(stream, { mimeType: type, videoBitsPerSecond: 6_000_000 });
    const parts: Blob[] = [];
    recorder.ondataavailable = (e) => e.data.size && parts.push(e.data);
    const stopped = new Promise<void>((resolve) => (recorder.onstop = () => resolve()));
    recorder.start();
    try {
      await run();
      // A last moment on the final view, so that the video does not end mid-move.
      await new Promise((r) => setTimeout(r, 300));
    } finally {
      recorder.stop();
      await stopped;
      stream.getTracks().forEach((t) => t.stop());
    }
    return new Blob(parts, { type: type.split(';')[0] });
  }

  /** Stop a path that is playing. */
  stopPath(): void {
    this.playing++;
  }

  /** Put the 3D camera where a saved state had it. */
  applyCamera(state: number[]): void {
    this.camera.position.fromArray(state, 0);
    this.controls.target.fromArray(state, 3);
    this.controls.update();
    this.dirty = true;
  }

  /** The box that holds the model, for sizing a section box. Null while there is nothing to hold. */
  modelBounds(): THREE.Box3 | null {
    if (this.dirty) this.rebuild();
    const box = this.assembled ? this.assembly.bounds() : new THREE.Box3().setFromObject(this.group);
    box.union(this.referenceBox());
    return box.isEmpty() ? null : box;
  }

  /** Show only what is inside a box, or with null the whole model. */
  setSectionBox(box: THREE.Box3 | null): void {
    this.box = box;
    this.cut();
  }

  /**
   * Turn sun shadows on or off, for the sun at an hour of the day (6 to 18).
   * The sun rises in the east (plan right), is highest at noon in the south (plan down) and sets in the west.
   */
  setSun(on: boolean, hour = 15, latitude = 20, dayOfYear = 172): void {
    this.shadows = on;
    this.setLight();
    this.renderer.shadowMap.enabled = on;
    this.renderer.shadowMap.type = THREE.PCFSoftShadowMap;
    this.sun.castShadow = on;
    this.ground.visible = on;
    const bounds = this.modelBounds() ?? new THREE.Box3(new THREE.Vector3(-5, 0, -5), new THREE.Vector3(5, 3, 5));
    const sphere = bounds.getBoundingSphere(new THREE.Sphere());
    // Where the sun is, from the latitude, the day of the year and the hour of solar time.
    const rad = Math.PI / 180;
    const declination = 23.44 * rad * Math.sin((2 * Math.PI * (284 + dayOfYear)) / 365);
    const hourAngle = 15 * rad * (hour - 12);
    const phi = latitude * rad;
    // Never quite at or below the horizon, so that there is always a light to see by.
    const altitude = Math.max(2 * rad, Math.asin(Math.sin(phi) * Math.sin(declination) + Math.cos(phi) * Math.cos(declination) * Math.cos(hourAngle)));
    // Clockwise from north. Plan north is the scene's -z, east its +x.
    const azimuth = Math.atan2(Math.sin(hourAngle), Math.cos(hourAngle) * Math.sin(phi) - Math.tan(declination) * Math.cos(phi)) + Math.PI;
    const direction = new THREE.Vector3(Math.sin(azimuth) * Math.cos(altitude), Math.sin(altitude), -Math.cos(azimuth) * Math.cos(altitude)).normalize();
    const reach = Math.max(sphere.radius, 3) * 1.6;
    this.sun.target.position.copy(sphere.center);
    this.sun.position.copy(sphere.center).addScaledVector(direction, reach * 2);
    const cam = this.sun.shadow.camera;
    cam.left = cam.bottom = -reach;
    cam.right = cam.top = reach;
    cam.near = 0.1;
    cam.far = reach * 4;
    cam.updateProjectionMatrix();
    this.ground.position.set(sphere.center.x, bounds.min.y - 0.002, sphere.center.z);
    this.ground.scale.setScalar(reach * 4);
    // Materials are compiled for the shadow setting they first render with.
    this.scene.traverse((o) => {
      const m = (o as THREE.Mesh).material as THREE.Material | undefined;
      if (m) m.needsUpdate = true;
    });
    this.dirty = true;
  }

  setStyle(style: VisualStyle): void {
    this.style = style;
    // Realistic: soft shadows from the sun, a film-like response to light and a sky that lights from above.
    const real = style === 'realistic';
    this.renderer.toneMapping = real ? THREE.ACESFilmicToneMapping : THREE.NoToneMapping;
    this.renderer.toneMappingExposure = real ? 1.15 : 1;
    if (real) {
      if (!this.sky) {
        this.sky = new THREE.HemisphereLight(0xdde9ff, 0x8a7f70, 0.9);
        this.scene.add(this.sky);
      }
      this.sunBeforeRealistic = this.sun.castShadow;
      if (!this.sun.castShadow) this.setSun(true);
    } else if (this.sunBeforeRealistic === false) {
      this.setSun(false);
      this.sunBeforeRealistic = null;
    }
    if (this.sky) this.sky.visible = real;
    this.setLight();
    this.dirty = true;
  }
  private ruleDashed = new THREE.LineDashedMaterial({ color: 0x1d2733, dashSize: 0.25, gapSize: 0.15 });
  private ruleHeavy = new THREE.LineBasicMaterial({ color: 0x000000 });
  /** Model text lying on its floor: a flat plate for each, lettered. */
  private modelText = new THREE.Group();

  /** Lay the project's model text on its levels. */
  private layModelText(): void {
    for (const old of [...this.modelText.children]) {
      this.modelText.remove(old);
      const plate = old as THREE.Mesh;
      plate.geometry.dispose();
      ((plate.material as THREE.MeshBasicMaterial).map as THREE.Texture | null)?.dispose();
      (plate.material as THREE.Material).dispose();
    }
    const project = this.store.project;
    const shown = this.floor === null ? null : this.floors().find((f) => f.key === this.floor);
    for (const t of project.texts.filter((x) => x.model)) {
      const level = project.levels.find((l) => l.id === t.levelId);
      const lines = t.text.split('\n');
      if (!level || !t.text.trim()) continue;
      if (shown && !shown.ids.has(t.levelId)) continue;
      // Lettered on a canvas at 200 dots to a metre of letter height, then laid flat at its real size.
      const px = 64;
      const canvas = document.createElement('canvas');
      const ctx = canvas.getContext('2d')!;
      const font = `${t.italic ? 'italic ' : ''}${t.bold ? '700 ' : ''}${px}px ${t.font === 'serif' ? 'Georgia, serif' : t.font === 'mono' ? 'ui-monospace, Menlo, monospace' : 'system-ui, sans-serif'}`;
      ctx.font = font;
      const wide = Math.max(...lines.map((l) => ctx.measureText(l).width), 1);
      [canvas.width, canvas.height] = [Math.ceil(wide) + 8, Math.ceil(lines.length * px * 1.25) + 8];
      ctx.font = font;
      ctx.fillStyle = '#1d2733';
      ctx.textBaseline = 'top';
      lines.forEach((l, i) => ctx.fillText(l, 4, 4 + i * px * 1.25));
      const scale = t.size / px;
      const plate = new THREE.Mesh(
        new THREE.PlaneGeometry(canvas.width * scale, canvas.height * scale),
        new THREE.MeshBasicMaterial({ map: new THREE.CanvasTexture(canvas), transparent: true, side: THREE.DoubleSide, depthWrite: false }),
      );
      // Flat on the floor, reading as it does in plan: its top-left corner where the text is placed.
      plate.rotation.x = -Math.PI / 2;
      plate.position.set(t.x + (canvas.width * scale) / 2, level.elevation + 0.01, t.y + (canvas.height * scale) / 2 - t.size);
      this.modelText.add(plate);
    }
  }
  private sky: THREE.HemisphereLight | null = null;
  /** Whether sun shadows were on before the realistic style turned them on; null when it did not. */
  private sunBeforeRealistic: boolean | null = null;

  /** Switch between the 3D view and the flat views from above and from each side. */
  setView(name: ViewName): void {
    this.viewName = name;
    const flat = name !== '3d' && name !== 'walk';
    this.active = flat ? this.ortho : this.camera;
    this.controls.object = this.active as THREE.PerspectiveCamera;
    this.controls.enableRotate = !flat;
    // A flat view cannot orbit, so its left drag pans.
    this.controls.mouseButtons.LEFT = flat ? THREE.MOUSE.PAN : THREE.MOUSE.ROTATE;
    this.controls.enableZoom = name !== 'walk';
    this.controls.enablePan = name !== 'walk';
    if (name === 'walk') return this.startWalk();
    this.fit();
  }

  /** Stand at the edge of the model at eye height, looking in. Dragging looks around; walk() moves. */
  private startWalk(): void {
    const box = this.modelBounds() ?? new THREE.Box3(new THREE.Vector3(-5, 0, -5), new THREE.Vector3(5, 3, 5));
    const centre = box.getCenter(new THREE.Vector3());
    const level = this.store.activeLevel.elevation;
    this.cut();
    this.camera.position.set(centre.x, level + 1.6, box.max.z + 3);
    // The point orbited is just in front of the eye, so that a drag turns the head.
    this.controls.target.set(centre.x, level + 1.6, box.max.z + 2.9);
    this.controls.update();
    this.dirty = true;
  }

  /** In a walkthrough, step `forward` metres ahead and `right` metres to the side, and turn by `turn` radians. */
  walk(forward: number, right: number, turn = 0): void {
    if (this.viewName !== 'walk') return;
    const ahead = new THREE.Vector3().subVectors(this.controls.target, this.camera.position).setY(0).normalize();
    const side = new THREE.Vector3(-ahead.z, 0, ahead.x);
    const step = ahead.clone().multiplyScalar(forward).addScaledVector(side, right);
    this.camera.position.add(step);
    this.controls.target.add(step);
    if (turn) {
      const look = new THREE.Vector3().subVectors(this.controls.target, this.camera.position).applyAxisAngle(new THREE.Vector3(0, 1, 0), -turn);
      this.controls.target.copy(this.camera.position).add(look);
    }
    this.controls.update();
  }

  /** The section line this view is of, if it is a section view and the line still exists. */
  private sectionLine(): { ax: number; ay: number; bx: number; by: number } | null {
    if (!this.viewName.startsWith('section:')) return null;
    return this.store.project.sections.find((s) => `section:${s.id}` === this.viewName) ?? null;
  }

  /** Where a section view looks from: the right of its line, looking to the left of its direction. */
  private sectionView(): { from: [number, number, number]; up: [number, number, number] } | null {
    const s = this.sectionLine();
    if (!s) return null;
    const len = Math.hypot(s.bx - s.ax, s.by - s.ay) || 1;
    // Plan (x, y) is the scene's (x, z). The view direction is the line's left: (dy, -dx).
    return { from: [-(s.by - s.ay) / len, 0, (s.bx - s.ax) / len], up: [0, 1, 0] };
  }

  /** Cut the model along the section line in a section view; show it whole in any other. */
  private cut(): void {
    const s = this.sectionLine();
    // A section box keeps what is inside six planes.
    const box: THREE.Plane[] = [];
    if (this.box && !this.exporting) {
      const { min, max } = this.box;
      box.push(
        new THREE.Plane(new THREE.Vector3(1, 0, 0), -min.x), new THREE.Plane(new THREE.Vector3(-1, 0, 0), max.x),
        new THREE.Plane(new THREE.Vector3(0, 1, 0), -min.y), new THREE.Plane(new THREE.Vector3(0, -1, 0), max.y),
        new THREE.Plane(new THREE.Vector3(0, 0, 1), -min.z), new THREE.Plane(new THREE.Vector3(0, 0, -1), max.z),
      );
    }
    if (this.band && !this.exporting) {
      for (const [normal, at] of [[1, this.band[0]], [-1, this.band[1]]]) if (Number.isFinite(at)) box.push(new THREE.Plane(new THREE.Vector3(0, normal, 0), -normal * at));
    }
    if (!s || this.exporting) {
      this.renderer.clippingPlanes = box;
      this.fillCut(null);
      return;
    }
    const len = Math.hypot(s.bx - s.ax, s.by - s.ay) || 1;
    const normal = new THREE.Vector3((s.by - s.ay) / len, 0, -(s.bx - s.ax) / len);
    const onLine = new THREE.Vector3(s.ax, 0, s.ay);
    // Keep what is beyond the line, the way the view looks, and fill what the cut passes through.
    const plane = new THREE.Plane(normal, -normal.dot(onLine));
    this.renderer.clippingPlanes = [plane, ...box];
    this.fillCut(plane);
  }

  /** Size the flat camera's box to the canvas. */
  private frameOrtho(): void {
    const aspect = this.aspect ?? this.canvas.clientWidth / Math.max(this.canvas.clientHeight, 1);
    this.ortho.left = -this.orthoHalf * aspect;
    this.ortho.right = this.orthoHalf * aspect;
    this.ortho.top = this.orthoHalf;
    this.ortho.bottom = -this.orthoHalf;
    this.ortho.updateProjectionMatrix();
  }

  private pick(e: PointerEvent): void {
    const rect = this.canvas.getBoundingClientRect();
    const point = new THREE.Vector2(
      ((e.clientX - rect.left) / rect.width) * 2 - 1,
      -((e.clientY - rect.top) / rect.height) * 2 + 1,
    );
    const ray = new THREE.Raycaster();
    ray.setFromCamera(point, this.active);
    const planes = this.renderer.clippingPlanes;
    if (this.assembled) {
      const hit = this.assembly.pick(ray.ray, (at) => planes.every((p) => p.distanceToPoint(at) > -1e-6));
      if (hit?.levelId && hit.levelId !== this.store.activeLevelId) this.store.setActiveLevel(hit.levelId);
      return this.store.select(hit && ({ kind: hit.kind, id: hit.id } as Selection), e.shiftKey);
    }
    // Edge lines carry no ids: the first face under the pointer is what was clicked.
    const hits = ray.intersectObjects(this.group.children, true);
    const data = hits.find((h) => (h.object as THREE.Mesh).isMesh && planes.every((p) => p.distanceToPoint(h.point) > -1e-6))?.object.userData ?? {};
    const sel = (data.sel as Selection) ?? null;
    // A second click on what is selected picks out the piece under the pointer.
    if (sel && data.piece !== undefined && !e.shiftKey && this.store.isSelected(sel.id)) return this.onPiece?.(data.piece as number);
    if (sel && data.levelId && data.levelId !== this.store.activeLevelId) this.store.setActiveLevel(data.levelId);
    this.store.select(sel, e.shiftKey);
  }

  /** The project's model as glTF binary (metres, +Y up). The reference model is not included. */
  async exportGlb(): Promise<ArrayBuffer> {
    this.exporting = this.whole = true;
    this.rebuild();
    try {
      return (await new GLTFExporter().parseAsync(this.group, { binary: true })) as ArrayBuffer;
    } finally {
      this.exporting = this.whole = false;
      this.dirty = true;
    }
  }

  /**
   * Show a glTF binary as the reference model. Returns its visible edges in
   * plan, four numbers a segment (x1, y1, x2, y2), for the plan view's underlay.
   */
  async setReference(glb: ArrayBuffer, levels: { name: string; elevation: number }[] = []): Promise<Float32Array> {
    const gltf = await new GLTFLoader().parseAsync(glb, '');
    return this.setReferenceObject(gltf.scene, levels);
  }

  /**
   * Show a point cloud as the reference: six numbers a point, its place in the file's axes (z up) and its
   * colour from 0 to 1, or -1 where it has none (it is then coloured by its height). Returns a slice of it
   * for the plan: the points between `from` and `to` metres above its lowest, each as a short stroke.
   */
  setReferenceCloud(points: Float32Array, from = 1.0, to = 1.3): Float32Array {
    this.clearReference();
    this.cloud = points;
    const count = Math.floor(points.length / 6);
    const positions = new Float32Array(count * 3);
    const colours = new Float32Array(count * 3);
    let top = 0;
    for (let i = 0; i < count; i++) top = Math.max(top, points[i * 6 + 2]);
    const slice: number[] = [];
    const tint = new THREE.Color();
    for (let i = 0; i < count; i++) {
      const [x, y, z] = [points[i * 6], points[i * 6 + 1], points[i * 6 + 2]];
      // The plan's y runs away from the eye, and the scene's up is y.
      positions.set([x, z, -y], i * 3);
      if (points[i * 6 + 3] >= 0) colours.set([points[i * 6 + 3], points[i * 6 + 4], points[i * 6 + 5]], i * 3);
      else colours.set(tint.setHSL(0.62 - 0.5 * (z / Math.max(top, 1e-6)), 0.75, 0.5).toArray(), i * 3);
      if (z >= from && z <= to && slice.length < 4 * 60000) slice.push(x - 0.012, -y, x + 0.012, -y);
    }
    const geometry = new THREE.BufferGeometry();
    geometry.setAttribute('position', new THREE.BufferAttribute(positions, 3));
    geometry.setAttribute('color', new THREE.BufferAttribute(colours, 3));
    const cloud = new THREE.Points(geometry, new THREE.PointsMaterial({ size: 2.5, sizeAttenuation: false, vertexColors: true }));
    this.reference = cloud;
    this.scene.add(cloud);
    return new Float32Array(slice);
  }

  /** Show an object as the reference model. Returns its visible edges in plan, as setReference does. */
  setReferenceObject(root: THREE.Object3D, levels: { name: string; elevation: number }[] = []): Float32Array {
    this.clearReference();
    this.linkedLevels = levels;
    const ghost = new THREE.MeshStandardMaterial({
      color: 0x3f7fd6,
      roughness: 0.9,
      transparent: true,
      opacity: 0.3,
      depthWrite: false,
    });
    const segments: number[] = [];
    const a = new THREE.Vector3();
    const b = new THREE.Vector3();
    root.updateMatrixWorld(true);
    root.traverse((obj) => {
      const mesh = obj as THREE.Mesh;
      if (!mesh.isMesh) return;
      mesh.material = ghost;
      if (segments.length > 4 * 60000) return; // enough for an underlay
      const edges = new THREE.EdgesGeometry(mesh.geometry, 30).attributes.position;
      for (let i = 0; i < edges.count; i += 2) {
        a.fromBufferAttribute(edges, i).applyMatrix4(mesh.matrixWorld);
        b.fromBufferAttribute(edges, i + 1).applyMatrix4(mesh.matrixWorld);
        // An edge seen end-on from above is a dot in plan.
        if (Math.hypot(a.x - b.x, a.z - b.z) > 0.01) segments.push(a.x, a.z, b.x, b.z);
      }
    });
    this.reference = root;
    this.dirty = true;
    this.scene.add(root);
    this.fit();
    return new Float32Array(segments);
  }

  /** The scan shown as the reference, as it was given (six numbers a point); null when the reference is something else or nothing. */
  cloud: Float32Array | null = null;

  clearReference(): void {
    this.cloud = null;
    if (!this.reference) return;
    this.scene.remove(this.reference);
    this.reference.traverse((obj) => (obj as THREE.Mesh).geometry?.dispose());
    this.reference = null;
    this.linkedLevels = [];
    this.dirty = true;
  }

  /** Frame everything drawn. */
  fit(): void {
    if (this.dirty) this.rebuild();
    const box = this.assembled ? this.assembly.bounds() : new THREE.Box3().setFromObject(this.group);
    box.union(this.referenceBox());
    if (box.isEmpty()) return;
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    this.cut();
    if (this.viewName === 'walk') return;
    if (this.viewName !== '3d') {
      const { from, up } = this.sectionView() ?? VIEW_FROM[this.viewName] ?? VIEW_FROM.top;
      this.orthoHalf = Math.max(sphere.radius, 2) * 1.15;
      this.ortho.zoom = 1;
      this.ortho.up.set(...up);
      this.ortho.position.copy(sphere.center).addScaledVector(new THREE.Vector3(...from), sphere.radius * 4 + 50);
      this.controls.target.copy(sphere.center);
      this.ortho.lookAt(sphere.center);
      this.frameOrtho();
      return;
    }
    // A single piece, such as a handle, is looked at from close by.
    const distance = Math.max(sphere.radius, this.piece?.alone ? 0.01 : 2) / Math.sin((this.camera.fov * Math.PI) / 360);
    this.camera.near = this.piece?.alone ? distance / 20 : 0.1;
    this.camera.updateProjectionMatrix();
    this.camera.position
      .copy(sphere.center)
      .addScaledVector(new THREE.Vector3(1, 0.8, 1).normalize(), distance * 1.1);
    this.controls.target.copy(sphere.center);
  }
}

/** A material that draws nothing but counts in the stencil: one face of a solid, up or down. */
/** A pale backdrop, cool above and warm below. */
function backdrop(dark = false): THREE.CanvasTexture {
  const canvas = document.createElement('canvas');
  [canvas.width, canvas.height] = [4, 256];
  const paint = canvas.getContext('2d')!;
  const fade = paint.createLinearGradient(0, 0, 0, 256);
  fade.addColorStop(0, dark ? '#232a3a' : '#e3e8f1');
  fade.addColorStop(0.5, dark ? '#1b202c' : '#eef1f0');
  fade.addColorStop(1, dark ? '#14171f' : '#ece8e1');
  paint.fillStyle = fade;
  paint.fillRect(0, 0, 4, 256);
  const texture = new THREE.CanvasTexture(canvas);
  texture.colorSpace = THREE.SRGBColorSpace;
  return texture;
}

function stencilMaterial(side: THREE.Side, op: THREE.StencilOp): THREE.MeshBasicMaterial {
  return new THREE.MeshBasicMaterial({
    side,
    depthWrite: false,
    depthTest: false,
    colorWrite: false,
    stencilWrite: true,
    stencilFunc: THREE.AlwaysStencilFunc,
    stencilFail: op,
    stencilZFail: op,
    stencilZPass: op,
  });
}

/** An element's triangles, with what was worked out from them. */
interface Shape {
  run: Float32Array;
  normals: Float32Array | null;
  edges: Float32Array | null;
  closed: boolean | null;
}

/** The lines along the edges of a shape, worked out by the core. */
function linesOf(geometry: THREE.BufferGeometry): THREE.BufferGeometry {
  return new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(edgesOf(geometry.getAttribute('position').array as Float32Array), 3));
}
