/** The 3D view: rebuilt from the project on every change. Plan (x, y) maps to three (x, z). */

import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { GLTFExporter } from 'three/addons/exporters/GLTFExporter.js';
import { GLTFLoader } from 'three/addons/loaders/GLTFLoader.js';
import { componentParts, Material } from './library';
import { elementMaterial, Opening, SelectionKind, stairSteps, Store, wallCentre, wallLength } from './model';

/** The 3D view's camera: perspective, or a flat view from above or from one side. */
export type ViewName = '3d' | 'top' | 'south' | 'north' | 'east' | 'west';
export type VisualStyle = 'shaded' | 'edges' | 'hidden' | 'wireframe';

/** Where each flat view looks from (plan north is -z), and which way is up in it. */
const VIEW_FROM: Record<Exclude<ViewName, '3d'>, { from: [number, number, number]; up: [number, number, number] }> = {
  top: { from: [0, 1, 0], up: [0, 0, -1] },
  south: { from: [0, 0, 1], up: [0, 1, 0] },
  north: { from: [0, 0, -1], up: [0, 1, 0] },
  east: { from: [1, 0, 0], up: [0, 1, 0] },
  west: { from: [-1, 0, 0], up: [0, 1, 0] },
};
import { roofTriangles } from './roof';

export class View3D {
  private renderer: THREE.WebGLRenderer;
  private scene = new THREE.Scene();
  private camera = new THREE.PerspectiveCamera(45, 1, 0.1, 2000);
  private controls: OrbitControls;
  private group = new THREE.Group();
  private wallMaterial = new THREE.MeshStandardMaterial({ color: 0xd9d4cb, roughness: 0.9 });
  /** One drawing material per colour and transparency a project material uses. */
  private shades = new Map<string, THREE.Material>();
  private shade(m: Material): THREE.Material {
    const key = `${m.color}:${m.transparency}`;
    let made = this.shades.get(key);
    if (!made) {
      made = new THREE.MeshStandardMaterial({
        color: m.color,
        roughness: 0.9,
        transparent: m.transparency > 0,
        opacity: 1 - Math.min(m.transparency, 95) / 100,
        side: THREE.DoubleSide,
      });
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
  style: VisualStyle = 'shaded';
  private unitEdges = new THREE.EdgesGeometry(new THREE.BoxGeometry(1, 1, 1));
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
    color: 0x3b8cff,
    roughness: 0.7,
    side: THREE.DoubleSide,
  });
  private floorMaterial = new THREE.MeshStandardMaterial({ color: 0x8d949e, roughness: 0.95 });
  private ceilingMaterial = new THREE.MeshStandardMaterial({ color: 0xe9e6df, roughness: 1 });
  private structureMaterial = new THREE.MeshStandardMaterial({ color: 0xb9bdc4, roughness: 0.85 });
  private rampMaterial = new THREE.MeshStandardMaterial({ color: 0xb9bdc4, roughness: 0.85, side: THREE.DoubleSide });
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
  private unit = new THREE.BoxGeometry(1, 1, 1);
  private dirty = true;
  /** While true, the model is built without selection or level fading. */
  private exporting = false;
  /** An opened Revit model, shown for reference: not part of the project, not selectable. */
  private reference: THREE.Object3D | null = null;

  constructor(
    private canvas: HTMLCanvasElement,
    private store: Store,
  ) {
    this.renderer = new THREE.WebGLRenderer({ canvas, antialias: true });
    this.renderer.setPixelRatio(Math.min(window.devicePixelRatio || 1, 2));
    this.scene.background = new THREE.Color(0xf3f5f8);
    this.camera.position.set(12, 10, 14);
    this.controls = new OrbitControls(this.camera, canvas);
    this.controls.enableDamping = true;
    this.controls.target.set(0, 1.5, 0);
    this.scene.add(new THREE.HemisphereLight(0xffffff, 0x8a8f98, 1.1));
    const sun = new THREE.DirectionalLight(0xffffff, 1.5);
    sun.position.set(20, 40, 15);
    this.scene.add(sun);
    const grid = new THREE.GridHelper(60, 60, 0xaab3bf, 0xd5dae1);
    grid.position.y = -0.001;
    this.scene.add(grid, this.group);

    let down: [number, number] | null = null;
    canvas.addEventListener('pointerdown', (e) => (down = [e.clientX, e.clientY]));
    canvas.addEventListener('pointerup', (e) => {
      if (down && Math.hypot(e.clientX - down[0], e.clientY - down[1]) < 4) this.pick(e);
      down = null;
    });
    store.subscribe(() => (this.dirty = true));
    const tick = () => {
      requestAnimationFrame(tick);
      this.resize();
      if (this.dirty) this.rebuild();
      this.controls.update();
      this.renderer.render(this.scene, this.active);
    };
    tick();
  }

  private resize(): void {
    const w = this.canvas.clientWidth;
    const h = this.canvas.clientHeight;
    if (!w || !h) return;
    const size = this.renderer.getSize(new THREE.Vector2());
    if (size.x === w && size.y === h) return;
    this.renderer.setSize(w, h, false);
    this.camera.aspect = w / h;
    this.camera.updateProjectionMatrix();
    this.frameOrtho();
  }

  private rebuild(): void {
    this.dirty = false;
    this.group.traverse((obj) => {
      const geometry = (obj as THREE.Mesh).geometry;
      if (geometry && geometry !== this.unit && geometry !== this.unitEdges) geometry.dispose();
    });
    this.group.clear();
    const { project, activeLevelId } = this.store;
    const isLit = (id: string) => !this.exporting && this.store.isSelected(id);
    /** The shading for an element: its material's, or `fallback` when it has none. */
    const look = (kind: SelectionKind, item: { materialId?: string }, fallback: THREE.Material): THREE.Material => {
      const m = elementMaterial(project, kind, item);
      return m ? this.shade(m) : fallback;
    };
    const elevation = new Map(project.levels.map((l) => [l.id, l.elevation]));
    const hosted = new Map<string, Opening[]>();
    for (const o of project.openings) {
      const list = hosted.get(o.wallId);
      if (list) list.push(o);
      else hosted.set(o.wallId, [o]);
    }
    for (const wall of project.walls) {
      const length = wallLength(wall);
      if (length < 0.001) continue;
      const wallSelected = isLit(wall.id);
      const material = wallSelected
        ? this.selectedMaterial
        : wall.levelId === activeLevelId || this.exporting
          ? look('wall', wall, this.wallMaterial)
          : this.fadedMaterial;
      const centre = wallCentre(wall);
      // The wall's own frame: x along it from its start, y up, z across it.
      const frame = new THREE.Group();
      frame.position.set(centre.ax, (elevation.get(wall.levelId) ?? 0) + (wall.baseOffset ?? 0), centre.ay);
      frame.rotation.y = -Math.atan2(wall.by - wall.ay, wall.bx - wall.ax);
      const box = (
        x0: number,
        x1: number,
        y0: number,
        y1: number,
        depth: number,
        mat: THREE.Material,
        data: Record<string, string>,
      ): void => {
        if (x1 - x0 < 0.001 || y1 - y0 < 0.001) return;
        const mesh = new THREE.Mesh(this.unit, mat);
        mesh.scale.set(x1 - x0, y1 - y0, depth);
        mesh.position.set((x0 + x1) / 2, (y0 + y1) / 2, 0);
        Object.assign(mesh.userData, data);
        frame.add(mesh);
      };
      const t = wall.thickness;
      const wallData = { wallId: wall.id };
      // Extend past each end by half the thickness so that walls meeting at a corner close it.
      let cursor = -t / 2;
      const openings = (hosted.get(wall.id) ?? []).sort((a, b) => a.offset - b.offset);
      for (const o of openings) {
        const x0 = Math.max(0, o.offset - o.width / 2);
        const x1 = Math.min(length, o.offset + o.width / 2);
        if (x0 < cursor || x1 <= x0) continue; // overlaps the one before it
        const top = Math.min(wall.height, o.sill + o.height);
        box(cursor, x0, 0, wall.height, t, material, wallData);
        box(x0, x1, 0, o.sill, t, material, wallData);
        box(x0, x1, top, wall.height, t, material, wallData);
        const lit = isLit(o.id);
        const fill = lit ? this.selectedMaterial : o.kind === 'door' ? this.doorMaterial : this.glassMaterial;
        box(x0, x1, o.sill, top, o.kind === 'door' ? 0.045 : 0.02, fill, { openingId: o.id });
        cursor = x1;
      }
      box(cursor, length + t / 2, 0, wall.height, t, material, wallData);
      this.group.add(frame);
    }

    const levels = new Map(project.levels.map((l) => [l.id, l]));
    for (const slab of project.slabs) {
      const level = levels.get(slab.levelId);
      if (!level) continue;
      const lit = isLit(slab.id);
      const isFloor = slab.kind === 'floor';
      const material = lit
        ? this.selectedMaterial
        : look('slab', slab, isFloor ? this.floorMaterial : slab.kind === 'ceiling' ? this.ceilingMaterial : this.roofMaterial);
      // A floor's top is at the level; a roof sits on the level's walls; a ceiling hangs below them.
      const base =
        level.elevation +
        (isFloor ? 0 : slab.kind === 'ceiling' ? (slab.height ?? level.height - 0.3) : level.height);
      let mesh: THREE.Mesh;
      if (slab.kind === 'roof' && slab.pitch > 0) {
        const geometry = new THREE.BufferGeometry();
        const tris = roofTriangles(slab.points, slab.pitch);
        geometry.setAttribute('position', new THREE.Float32BufferAttribute(tris, 3));
        geometry.computeVertexNormals();
        mesh = new THREE.Mesh(geometry, material);
        mesh.position.y = base;
      } else {
        const shape = new THREE.Shape(slab.points.map((p) => new THREE.Vector2(p.x, p.y)));
        const geometry = new THREE.ExtrudeGeometry(shape, { depth: slab.thickness, bevelEnabled: false });
        geometry.rotateX(Math.PI / 2); // plan (x, y) becomes (x, z); the depth runs downward
        mesh = new THREE.Mesh(geometry, material);
        mesh.position.y = isFloor ? base : base + slab.thickness;
      }
      mesh.userData.slabId = slab.id;
      this.group.add(mesh);
    }

    for (const column of project.columns) {
      const level = levels.get(column.levelId);
      if (!level) continue;
      const lit = isLit(column.id);
      const mesh = new THREE.Mesh(this.unit, lit ? this.selectedMaterial : look('column', column, this.structureMaterial));
      mesh.scale.set(column.width, column.height, column.depth);
      mesh.position.set(column.x, level.elevation + column.height / 2, column.y);
      mesh.userData.columnId = column.id;
      this.group.add(mesh);
    }

    for (const stair of project.stairs) {
      const level = levels.get(stair.levelId);
      if (!level) continue;
      const lit = isLit(stair.id);
      const material = lit ? this.selectedMaterial : look('stair', stair, this.structureMaterial);
      const { count, going, riser } = stairSteps(stair, level.height);
      const flight = new THREE.Group();
      flight.position.set(stair.ax, level.elevation, stair.ay);
      flight.rotation.y = -Math.atan2(stair.by - stair.ay, stair.bx - stair.ax);
      for (let i = 0; i < count; i++) {
        // Each step is a block from the floor up to its tread.
        const height = (i + 1) * riser;
        const step = new THREE.Mesh(this.unit, material);
        step.scale.set(going, height, stair.width);
        step.position.set((i + 0.5) * going, height / 2, 0);
        step.userData.stairId = stair.id;
        flight.add(step);
      }
      this.group.add(flight);
    }

    for (const railing of project.railings) {
      const level = levels.get(railing.levelId);
      const length = Math.hypot(railing.bx - railing.ax, railing.by - railing.ay);
      if (!level || length < 0.01) continue;
      const material = isLit(railing.id) ? this.selectedMaterial : look('railing', railing, this.structureMaterial);
      const run = new THREE.Group();
      run.position.set(railing.ax, level.elevation, railing.ay);
      run.rotation.y = -Math.atan2(railing.by - railing.ay, railing.bx - railing.ax);
      const bar = (x: number, y: number, sx: number, sy: number) => {
        const mesh = new THREE.Mesh(this.unit, material);
        mesh.scale.set(sx, sy, 0.05);
        mesh.position.set(x, y, 0);
        mesh.userData.sel = { kind: 'railing', id: railing.id };
        run.add(mesh);
      };
      // A top rail, a mid rail, and posts no more than a metre apart.
      bar(length / 2, railing.height - 0.025, length, 0.05);
      bar(length / 2, railing.height / 2, length, 0.03);
      const posts = Math.max(1, Math.ceil(length));
      for (let i = 0; i <= posts; i++) bar((length * i) / posts, railing.height / 2, 0.05, railing.height);
      this.group.add(run);
    }

    for (const ramp of project.ramps) {
      const level = levels.get(ramp.levelId);
      const length = Math.hypot(ramp.bx - ramp.ax, ramp.by - ramp.ay);
      if (!level || length < 0.01) continue;
      // A wedge in the ramp's own frame: x up the slope, y up, z across.
      const w = ramp.width / 2;
      const [a0, a1, b0, b1, c0, c1] = [[0, 0, -w], [0, 0, w], [length, 0, -w], [length, 0, w], [length, ramp.rise, -w], [length, ramp.rise, w]];
      const faces = [a0, a1, c1, a0, c1, c0, a0, b0, b1, a0, b1, a1, b0, c0, c1, b0, c1, b1, a0, c0, b0, a1, b1, c1];
      const geometry = new THREE.BufferGeometry();
      geometry.setAttribute('position', new THREE.Float32BufferAttribute(faces.flat(), 3));
      geometry.computeVertexNormals();
      const mesh = new THREE.Mesh(geometry, isLit(ramp.id) ? this.selectedMaterial : look('ramp', ramp, this.rampMaterial));
      mesh.position.set(ramp.ax, level.elevation, ramp.ay);
      mesh.rotation.y = -Math.atan2(ramp.by - ramp.ay, ramp.bx - ramp.ax);
      mesh.userData.sel = { kind: 'ramp', id: ramp.id };
      this.group.add(mesh);
    }

    for (const c of project.components) {
      const level = levels.get(c.levelId);
      if (!level) continue;
      const material = isLit(c.id) ? this.selectedMaterial : look('component', c, this.structureMaterial);
      const body = new THREE.Group();
      body.position.set(c.x, level.elevation, c.y);
      body.rotation.y = (-c.rotation * Math.PI) / 180;
      for (const part of componentParts(c.family, c.width, c.depth, c.height)) {
        const mesh = new THREE.Mesh(this.unit, material);
        mesh.scale.set(part.sx, part.sy, part.sz);
        mesh.position.set(part.x, part.y, part.z);
        mesh.userData.sel = { kind: 'component', id: c.id };
        body.add(mesh);
      }
      this.group.add(body);
    }

    if (!this.exporting && this.style !== 'shaded') this.applyStyle();
  }

  /** Redraw the model in the visual style: edges over shading, white faces with edges, or wires. */
  private applyStyle(): void {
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
      const edges = mesh.geometry === this.unit ? this.unitEdges : new THREE.EdgesGeometry(mesh.geometry, 20);
      mesh.add(new THREE.LineSegments(edges, lit ? this.edgeLitMaterial : this.edgeMaterial));
      if (this.style === 'hidden' && !lit) mesh.material = this.paperMaterial;
    }
  }

  setStyle(style: VisualStyle): void {
    this.style = style;
    this.dirty = true;
  }

  /** Switch between the 3D view and the flat views from above and from each side. */
  setView(name: ViewName): void {
    this.viewName = name;
    const flat = name !== '3d';
    this.active = flat ? this.ortho : this.camera;
    this.controls.object = this.active as THREE.PerspectiveCamera;
    this.controls.enableRotate = !flat;
    // A flat view cannot orbit, so its left drag pans.
    this.controls.mouseButtons.LEFT = flat ? THREE.MOUSE.PAN : THREE.MOUSE.ROTATE;
    this.fit();
  }

  /** Size the flat camera's box to the canvas. */
  private frameOrtho(): void {
    const aspect = this.canvas.clientWidth / Math.max(this.canvas.clientHeight, 1);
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
    // Edge lines carry no ids: the first face under the pointer is what was clicked.
    const hits = ray.intersectObjects(this.group.children, true);
    const data = hits.find((h) => (h.object as THREE.Mesh).isMesh)?.object.userData ?? {};
    const { project } = this.store;
    if (data.sel) {
      const list = { railing: project.railings, ramp: project.ramps, component: project.components }[data.sel.kind as 'railing' | 'ramp' | 'component'];
      const levelId = list?.find((x) => x.id === data.sel.id)?.levelId;
      if (levelId && levelId !== this.store.activeLevelId) this.store.setActiveLevel(levelId);
      return this.store.select(data.sel, e.shiftKey);
    }
    const opening = project.openings.find((o) => o.id === data.openingId);
    const wall = project.walls.find((w) => w.id === (opening ? opening.wallId : data.wallId));
    const slab = project.slabs.find((x) => x.id === data.slabId);
    const column = project.columns.find((x) => x.id === data.columnId);
    const stair = project.stairs.find((x) => x.id === data.stairId);
    const levelId = wall?.levelId ?? slab?.levelId ?? column?.levelId ?? stair?.levelId;
    if (levelId && levelId !== this.store.activeLevelId) this.store.setActiveLevel(levelId);
    this.store.select(
      opening
        ? { kind: 'opening', id: opening.id }
        : wall
          ? { kind: 'wall', id: wall.id }
          : slab
            ? { kind: 'slab', id: slab.id }
            : column
              ? { kind: 'column', id: column.id }
              : stair
                ? { kind: 'stair', id: stair.id }
                : null,
      e.shiftKey,
    );
  }

  /** The project's model as glTF binary (metres, +Y up). The reference model is not included. */
  async exportGlb(): Promise<ArrayBuffer> {
    this.exporting = true;
    this.rebuild();
    try {
      return (await new GLTFExporter().parseAsync(this.group, { binary: true })) as ArrayBuffer;
    } finally {
      this.exporting = false;
      this.dirty = true;
    }
  }

  /**
   * Show a glTF binary as the reference model. Returns its visible edges in
   * plan, four numbers a segment (x1, y1, x2, y2), for the plan view's underlay.
   */
  async setReference(glb: ArrayBuffer): Promise<Float32Array> {
    const gltf = await new GLTFLoader().parseAsync(glb, '');
    this.clearReference();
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
    gltf.scene.updateMatrixWorld(true);
    gltf.scene.traverse((obj) => {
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
    this.reference = gltf.scene;
    this.scene.add(gltf.scene);
    this.fit();
    return new Float32Array(segments);
  }

  clearReference(): void {
    if (!this.reference) return;
    this.scene.remove(this.reference);
    this.reference.traverse((obj) => (obj as THREE.Mesh).geometry?.dispose());
    this.reference = null;
  }

  /** Frame everything drawn. */
  fit(): void {
    if (this.dirty) this.rebuild();
    const box = new THREE.Box3().setFromObject(this.group);
    if (this.reference) box.expandByObject(this.reference);
    if (box.isEmpty()) return;
    const sphere = box.getBoundingSphere(new THREE.Sphere());
    if (this.viewName !== '3d') {
      const { from, up } = VIEW_FROM[this.viewName];
      this.orthoHalf = Math.max(sphere.radius, 2) * 1.15;
      this.ortho.zoom = 1;
      this.ortho.up.set(...up);
      this.ortho.position.copy(sphere.center).addScaledVector(new THREE.Vector3(...from), sphere.radius * 4 + 50);
      this.controls.target.copy(sphere.center);
      this.ortho.lookAt(sphere.center);
      this.frameOrtho();
      return;
    }
    const distance = Math.max(sphere.radius, 2) / Math.sin((this.camera.fov * Math.PI) / 360);
    this.camera.position
      .copy(sphere.center)
      .addScaledVector(new THREE.Vector3(1, 0.8, 1).normalize(), distance * 1.1);
    this.controls.target.copy(sphere.center);
  }
}
