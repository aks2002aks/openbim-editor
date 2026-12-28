/**
 * The model on the graphics chip. The core hands it over with each different component built once
 * (core/bim-core/src/drawing.rs); here all copies of one are drawn together, everything else is joined by
 * material, and what is small on the screen is drawn in a plainer shape or not at all.
 */

import * as THREE from 'three';
import type { Drawing, DrawnRun } from './core';

/** How one run is to be drawn: in this material, or not at all. */
export type Dress = (run: DrawnRun, id: string, levelId: string) => THREE.Material | null;
/** One visible piece in the model's own axes, for what has to go through all triangles. */
export interface Piece { kind: string; id: string; levelId: string; positions: Float32Array; material: THREE.Material; closed: boolean }

/** Lines of which many copies are drawn at once. The renderer goes by these fields, which a mesh with copies has too. */
class LineCopies extends THREE.LineSegments {
  readonly isInstancedMesh = true;
  instanceColor = null;
  morphTexture = null;
  count = 0;
  constructor(geometry: THREE.BufferGeometry, material: THREE.Material, public instanceMatrix: THREE.InstancedBufferAttribute) {
    super(geometry, material);
    this.frustumCulled = false;
  }
}

const DETAILS = ['full', 'plain', 'plainest'] as const;
/** From how many pixels across a shape is drawn as it is, plainer, and at all. */
const FULL = 130;
const PLAIN = 34;
const LEAST = 3;

/** Copies of one shape that wear the same. */
interface Cluster {
  shape: number;
  copies: number[];
  lit: boolean;
  /** For each detail the places of those drawn in it, which all its meshes share. */
  sets: { places: THREE.InstancedBufferAttribute; drawn: (THREE.InstancedMesh | LineCopies)[] }[];
}

export interface Styled { edges: THREE.Material | null; litEdges: THREE.Material | null; lit: (material: THREE.Material) => boolean; shown: (material: THREE.Material) => THREE.Material }

export class Assembly {
  readonly group = new THREE.Group();
  private clusters: Cluster[] = [];
  /** Which of the drawing's items are shown, and in what. */
  private shown: { run: number; material: THREE.Material }[] = [];
  private worn: { copy: number; materials: (THREE.Material | null)[] }[] = [];
  private drawing: Drawing | null = null;
  /** Of each copy: its matrix, and where its middle is. */
  private matrices = new Float32Array(0);
  private middles = new Float32Array(0);
  /** What was made for the last picture and may do for the next, by what it was made of. */
  private kept = new Map<string, THREE.BufferGeometry>();
  private used = new Map<string, THREE.BufferGeometry>();

  /** Puts the model together anew. What has not changed since the last time stays on the chip. */
  build(drawing: Drawing, dress: Dress, style: Styled): void {
    this.group.clear();
    for (const cluster of this.clusters) for (const set of cluster.sets) for (const one of set.drawn) one.dispatchEvent({ type: 'dispose' } as never);
    if (this.drawing !== drawing) this.place(drawing);
    this.drawing = drawing;
    this.used = new Map();
    const { items, shapes, copies } = drawing;

    this.shown = [];
    const joint = new Map<THREE.Material, number[]>();
    items.forEach((run, index) => {
      const material = dress(run, run.id, run.levelId);
      if (!material) return;
      this.shown.push({ run: index, material });
      const same = joint.get(material);
      if (same) same.push(index);
      else joint.set(material, [index]);
    });
    for (const [material, runs] of joint) {
      const mesh = new THREE.Mesh(this.joined(runs, material), style.shown(material));
      mesh.castShadow = mesh.receiveShadow = true;
      this.group.add(mesh);
      const lines = style.lit(material) ? style.litEdges : style.edges;
      if (lines) this.group.add(new THREE.LineSegments(this.joinedEdges(runs), lines));
    }

    this.worn = [];
    const clusters = new Map<string, Cluster & { materials: (THREE.Material | null)[] }>();
    copies.forEach((copy, index) => {
      const materials = shapes[copy.shape].full.map((run) => dress(run, copy.id, copy.levelId));
      if (materials.every((m) => !m)) return;
      this.worn.push({ copy: index, materials });
      const key = `${copy.shape} ${materials.map((m) => m?.id ?? '-').join()}`;
      const same = clusters.get(key);
      if (same) same.copies.push(index);
      else clusters.set(key, { shape: copy.shape, copies: [index], lit: materials.some((m) => m && style.lit(m)), materials, sets: [] });
    });
    this.clusters = [...clusters.values()];
    for (const cluster of clusters.values()) {
      cluster.sets = DETAILS.map((detail) => {
        const places = new THREE.InstancedBufferAttribute(new Float32Array(cluster.copies.length * 16), 16);
        places.setUsage(THREE.DynamicDrawUsage);
        const drawn: (THREE.InstancedMesh | LineCopies)[] = [];
        shapes[cluster.shape][detail].forEach((run, at) => {
          const material = cluster.materials[at];
          if (!material || !run.count) return;
          const mesh = new THREE.InstancedMesh(this.single(run, material), style.shown(material), 0);
          mesh.instanceMatrix = places;
          mesh.frustumCulled = false;
          mesh.castShadow = mesh.receiveShadow = true;
          drawn.push(mesh);
          // Lines on what is a few pixels across would only make it black.
          const lines = detail === 'plainest' ? null : style.lit(material) ? style.litEdges : style.edges;
          if (lines && run.edgeCount) drawn.push(new LineCopies(this.singleEdges(run), lines, places));
        });
        if (drawn.length) this.group.add(...drawn);
        return { places, drawn };
      });
    }
    for (const [key, geometry] of this.kept) if (!this.used.has(key)) geometry.dispose();
    this.kept = this.used;
  }

  private place({ copies, shapes, places }: Drawing): void {
    this.boxed.clear();
    this.matrices = new Float32Array(copies.length * 16);
    this.middles = new Float32Array(copies.length * 3);
    copies.forEach(({ shape }, n) => {
      const [x, y, z, angle] = [places[n * 4], places[n * 4 + 1], places[n * 4 + 2], places[n * 4 + 3]];
      const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
      const [mx, my, mz] = shapes[shape].middle;
      this.matrices.set([cos, 0, sin, 0, 0, 1, 0, 0, -sin, 0, cos, 0, x, y, z, 1], n * 16);
      this.middles.set([x + mx * cos - mz * sin, y + my, z + mx * sin + mz * cos], n * 3);
    });
  }

  /** What is still there from the last time, or made now. */
  private made(key: string, make: () => THREE.BufferGeometry): THREE.BufferGeometry {
    let geometry = this.used.get(key) ?? this.kept.get(key);
    if (!geometry) geometry = make();
    this.used.set(key, geometry);
    return geometry;
  }
  private joined(runs: number[], material: THREE.Material): THREE.BufferGeometry {
    const { items, positions, normals } = this.drawing!;
    const pictured = !!(material as THREE.MeshStandardMaterial).map;
    return this.made(`joined ${pictured} ${runs.map((n) => items[n].key).join()}`, () => {
      const total = runs.reduce((sum, n) => sum + items[n].count, 0) * 3;
      const [at, facing] = [new Float32Array(total), new Float32Array(total)];
      let to = 0;
      for (const n of runs) {
        const [from, long] = [items[n].start * 3, items[n].count * 3];
        at.set(positions.subarray(from, from + long), to);
        facing.set(normals.subarray(from, from + long), to);
        to += long;
      }
      return solid(at, facing, pictured);
    });
  }
  private joinedEdges(runs: number[]): THREE.BufferGeometry {
    const { items, edges } = this.drawing!;
    return this.made(`edges ${runs.map((n) => items[n].key).join()}`, () => {
      const at = new Float32Array(runs.reduce((sum, n) => sum + items[n].edgeCount, 0) * 3);
      let to = 0;
      for (const n of runs) {
        const part = edges.subarray(items[n].edgeStart * 3, (items[n].edgeStart + items[n].edgeCount) * 3);
        at.set(part, to);
        to += part.length;
      }
      return new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(at, 3));
    });
  }
  private single(run: DrawnRun, material: THREE.Material): THREE.BufferGeometry {
    const { positions, normals } = this.drawing!;
    const pictured = !!(material as THREE.MeshStandardMaterial).map;
    const [from, to] = [run.start * 3, (run.start + run.count) * 3];
    return this.made(`one ${pictured} ${run.key}`, () => solid(positions.slice(from, to), normals.slice(from, to), pictured));
  }
  private singleEdges(run: DrawnRun): THREE.BufferGeometry {
    const { edges } = this.drawing!;
    return this.made(`one edges ${run.key}`, () => new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(edges.slice(run.edgeStart * 3, (run.edgeStart + run.edgeCount) * 3), 3)));
  }

  /** Chooses for each copy how finely it is drawn from where the camera is. `tall` is the picture's height in pixels; `all` keeps what is outside the picture, whose shadow may fall into it. */
  see(camera: THREE.Camera, tall: number, all: boolean): void {
    if (!this.drawing) return;
    const { shapes } = this.drawing;
    const view = new THREE.Matrix4().multiplyMatrices(camera.projectionMatrix, camera.matrixWorldInverse.copy(camera.matrixWorld).invert());
    const planes = new THREE.Frustum().setFromProjectionMatrix(view).planes.map((p) => [p.normal.x, p.normal.y, p.normal.z, p.constant]);
    const eye = new THREE.Vector3().setFromMatrixPosition(camera.matrixWorld);
    const flat = (camera as THREE.OrthographicCamera).isOrthographicCamera;
    // Pixels a metre takes at a distance of one metre, or anywhere in a flat view.
    const scale = (camera.projectionMatrix.elements[5] * tall) / 2;
    for (const cluster of this.clusters) {
      const { reach } = shapes[cluster.shape];
      const counts = [0, 0, 0];
      for (const n of cluster.copies) {
        const [x, y, z] = [this.middles[n * 3], this.middles[n * 3 + 1], this.middles[n * 3 + 2]];
        if (!all && planes.some((p) => p[0] * x + p[1] * y + p[2] * z + p[3] < -reach)) continue;
        const across = (2 * reach * scale) / (flat ? 1 : Math.max(Math.hypot(x - eye.x, y - eye.y, z - eye.z) - reach, 0.05));
        if (across < LEAST && !cluster.lit) continue;
        const detail = across > FULL || cluster.lit ? 0 : across > PLAIN ? 1 : 2;
        const to = counts[detail]++ * 16;
        const array = cluster.sets[detail].places.array as Float32Array;
        for (let k = 0; k < 16; k++) array[to + k] = this.matrices[n * 16 + k];
      }
      cluster.sets.forEach(({ places, drawn }, detail) => {
        const count = counts[detail];
        for (const one of drawn) {
          one.count = count;
          one.visible = count > 0;
        }
        if (!count) return;
        places.clearUpdateRanges();
        places.addUpdateRange(0, count * 16);
        places.needsUpdate = true;
      });
    }
  }

  /** The box round all that is shown. */
  bounds(): THREE.Box3 {
    const box = new THREE.Box3();
    if (!this.drawing) return box;
    const { bounds, copies, shapes } = this.drawing;
    const [low, high] = [new THREE.Vector3(), new THREE.Vector3()];
    for (const { run } of this.shown) box.expandByPoint(low.fromArray(bounds, run * 6)).expandByPoint(high.fromArray(bounds, run * 6 + 3));
    for (const { copy } of this.worn) {
      const { reach } = shapes[copies[copy].shape];
      const middle = low.fromArray(this.middles, copy * 3);
      box.expandByPoint(high.copy(middle).addScalar(reach)).expandByPoint(high.copy(middle).addScalar(-reach));
    }
    return box;
  }

  /** Each visible element's least and greatest place across a flat view, whose way across is (`rx`, `rz`), and up. */
  boxes(rx: number, rz: number): Map<string, [number, number, number, number]> {
    const out = new Map<string, [number, number, number, number]>();
    if (!this.drawing) return out;
    const { items, copies, shapes, positions, places } = this.drawing;
    const round = (box: [number, number, number, number], start: number, count: number, x: number, z: number) => {
      for (let v = start * 3; v < (start + count) * 3; v += 3) {
        const u = positions[v] * x + positions[v + 2] * z;
        if (u < box[0]) box[0] = u;
        if (u > box[2]) box[2] = u;
        if (positions[v + 1] < box[1]) box[1] = positions[v + 1];
        if (positions[v + 1] > box[3]) box[3] = positions[v + 1];
      }
      return box;
    };
    const none = (): [number, number, number, number] => [Infinity, Infinity, -Infinity, -Infinity];
    for (const { run } of this.shown) out.set(items[run].id, round(out.get(items[run].id) ?? none(), items[run].start, items[run].count, rx, rz));
    // Copies turned the same way are as wide as each other.
    const same = new Map<string, [number, number, number, number]>();
    for (const { copy, materials } of this.worn) {
      const { id, shape } = copies[copy];
      const [x, y, z, angle] = [places[copy * 4], places[copy * 4 + 1], places[copy * 4 + 2], places[copy * 4 + 3]];
      const key = `${shape} ${angle} ${materials.map((m) => (m ? 1 : 0)).join('')}`;
      let box = same.get(key);
      if (!box) {
        const [sin, cos] = [Math.sin(angle), Math.cos(angle)];
        box = none();
        shapes[shape].full.forEach((run, at) => materials[at] && round(box!, run.start, run.count, cos * rx + sin * rz, cos * rz - sin * rx));
        same.set(key, box);
      }
      const across = x * rx + z * rz;
      out.set(id, [box[0] + across, box[1] + y, box[2] + across, box[3] + y]);
    }
    return out;
  }

  /** How many triangles all visible pieces have together. */
  get triangles(): number {
    if (!this.drawing) return 0;
    const { items, copies, shapes } = this.drawing;
    const each = shapes.map(({ full }) => full.reduce((sum, run) => sum + run.count, 0) / 3);
    return this.shown.reduce((sum, { run }) => sum + items[run].count / 3, 0) + this.worn.reduce((sum, { copy }) => sum + each[copies[copy].shape], 0);
  }

  /** Goes through every visible piece, those of copies where they stand. With `boxed`, copies are given as the boxes round them. */
  each(visit: (piece: Piece) => void, boxed = false): void {
    if (!this.drawing) return;
    const { items, copies, shapes, positions } = this.drawing;
    for (const { run, material } of this.shown) {
      const { kind, id, levelId, start, count, closed } = items[run];
      visit({ kind, id, levelId, material, closed, positions: positions.subarray(start * 3, (start + count) * 3) });
    }
    for (const { copy, materials } of this.worn) {
      const { id, levelId, shape } = copies[copy];
      if (boxed) {
        const { full } = shapes[shape];
        visit({ kind: full[0].kind, id, levelId, material: materials.find((m) => m)!, closed: true, positions: this.boxOf(shape, copy) });
        continue;
      }
      shapes[shape].full.forEach(({ kind, start, count, closed }, at) => {
        const material = materials[at];
        if (material) visit({ kind, id, levelId, material, closed, positions: this.stood(start, count, copy) });
      });
    }
  }
  /** The box round a shape in its own axes, as triangles. */
  private readonly boxed = new Map<number, Float32Array>();
  private boxOf(shape: number, copy: number): Float32Array {
    let box = this.boxed.get(shape);
    if (!box) {
      const { positions, shapes } = this.drawing!;
      const round = new THREE.Box3();
      const at = new THREE.Vector3();
      for (const { start, count } of shapes[shape].full) for (let v = start; v < start + count; v++) round.expandByPoint(at.fromArray(positions, v * 3));
      const size = round.getSize(new THREE.Vector3());
      const middle = round.getCenter(at);
      const made = new THREE.BoxGeometry(size.x, size.y, size.z).translate(middle.x, middle.y, middle.z).toNonIndexed();
      box = made.getAttribute('position').array as Float32Array;
      made.dispose();
      this.boxed.set(shape, box);
    }
    return this.stood(0, box.length / 3, copy, box);
  }
  private stood(start: number, count: number, copy: number, from = this.drawing!.positions): Float32Array {
    const m = this.matrices.subarray(copy * 16, copy * 16 + 16);
    const out = new Float32Array(count * 3);
    for (let v = 0; v < count; v++) {
      const [x, y, z] = [from[(start + v) * 3], from[(start + v) * 3 + 1], from[(start + v) * 3 + 2]];
      out[v * 3] = m[0] * x + m[8] * z + m[12];
      out[v * 3 + 1] = y + m[13];
      out[v * 3 + 2] = m[2] * x + m[10] * z + m[14];
    }
    return out;
  }

  /** The nearest piece a ray meets where `there` allows it. */
  pick(ray: THREE.Ray, there: (point: THREE.Vector3) => boolean): { kind: string; id: string; levelId: string } | null {
    if (!this.drawing) return null;
    const { items, copies, shapes, positions, bounds } = this.drawing;
    let [best, found]: [number, { kind: string; id: string; levelId: string } | null] = [Infinity, null];
    const [box, near, own, turn] = [new THREE.Box3(), new THREE.Vector3(), new THREE.Ray(), new THREE.Matrix4()];
    const [a, b, c, met, spot] = [new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3(), new THREE.Vector3()];
    const through = (r: THREE.Ray, start: number, count: number, what: { kind: string; id: string; levelId: string }) => {
      for (let v = start * 3; v < (start + count) * 3; v += 9) {
        if (!r.intersectTriangle(a.fromArray(positions, v), b.fromArray(positions, v + 3), c.fromArray(positions, v + 6), false, met)) continue;
        const far = met.distanceTo(r.origin);
        // A turn keeps distances, so the place in the model is as far along the ray itself.
        if (far < best && there(ray.at(far, spot))) [best, found] = [far, { kind: what.kind, id: what.id, levelId: what.levelId }];
      }
    };
    for (const { run } of this.shown) {
      box.min.fromArray(bounds, run * 6);
      box.max.fromArray(bounds, run * 6 + 3);
      if (ray.intersectBox(box, near) && (box.containsPoint(ray.origin) || near.distanceTo(ray.origin) < best)) through(ray, items[run].start, items[run].count, items[run]);
    }
    const ball = new THREE.Sphere();
    for (const { copy, materials } of this.worn) {
      const { id, levelId, shape } = copies[copy];
      ball.center.fromArray(this.middles, copy * 3);
      ball.radius = shapes[shape].reach;
      if (!ray.intersectsSphere(ball) || ball.center.distanceTo(ray.origin) - ball.radius > best) continue;
      own.copy(ray).applyMatrix4(turn.fromArray(this.matrices, copy * 16).invert());
      shapes[shape].full.forEach((run, at) => materials[at] && through(own, run.start, run.count, { kind: run.kind, id, levelId }));
    }
    return found;
  }

  /** The closed solids, for the stencil that fills a cut: all joined, and the copies of each together. */
  solids(material: THREE.Material): THREE.Object3D[] {
    if (!this.drawing) return [];
    const { items, shapes } = this.drawing;
    const runs = this.shown.filter(({ run }) => items[run].closed).map(({ run }) => run);
    const out: THREE.Object3D[] = runs.length ? [new THREE.Mesh(this.joined(runs, material), material)] : [];
    for (const { shape, copies } of this.clusters) {
      shapes[shape].full.filter((run) => run.closed).forEach((run) => {
        const mesh = new THREE.InstancedMesh(this.single(run, material), material, copies.length);
        copies.forEach((n, at) => (mesh.instanceMatrix.array as Float32Array).set(this.matrices.subarray(n * 16, n * 16 + 16), at * 16));
        mesh.frustumCulled = false;
        out.push(mesh);
      });
    }
    return out;
  }
  /** How many closed solids are shown. */
  get closed(): number {
    if (!this.drawing) return 0;
    const { items, copies, shapes } = this.drawing;
    return this.shown.filter(({ run }) => items[run].closed).length + this.worn.reduce((sum, { copy }) => sum + shapes[copies[copy].shape].full.filter((run) => run.closed).length, 0);
  }

  /** Lets go of everything, when the model is drawn in another way. */
  clear(): void {
    this.group.clear();
    for (const geometry of this.kept.values()) geometry.dispose();
    this.kept.clear();
    this.clusters = [];
    this.shown = [];
    this.worn = [];
    this.drawing = null;
  }
}

function solid(at: Float32Array, facing: Float32Array, pictured: boolean): THREE.BufferGeometry {
  const geometry = new THREE.BufferGeometry().setAttribute('position', new THREE.BufferAttribute(at, 3)).setAttribute('normal', new THREE.BufferAttribute(facing, 3));
  if (pictured) geometry.setAttribute('uv', new THREE.BufferAttribute(pictureAt(at, facing), 2));
  return geometry;
}
/** Where a material's picture falls on each face: by the metre, across whichever way the face looks. */
export function pictureAt(at: ArrayLike<number>, facing: ArrayLike<number>): Float32Array {
  const uv = new Float32Array((at.length / 3) * 2);
  for (let v = 0; v < at.length / 3; v++) {
    const [nx, ny, nz] = [Math.abs(facing[v * 3]), Math.abs(facing[v * 3 + 1]), Math.abs(facing[v * 3 + 2])];
    const [x, y, z] = [at[v * 3], at[v * 3 + 1], at[v * 3 + 2]];
    const [u, w] = ny >= nx && ny >= nz ? [x, z] : nx >= nz ? [z, y] : [x, y];
    uv.set([u, w], v * 2);
  }
  return uv;
}
